#![cfg(unix)]
pub mod cli;
pub mod discovery;
pub mod doctor;
pub mod explore;
pub mod platform;
pub mod policy;
pub mod providers;
pub mod recovery;
mod safety;
pub mod system;

use platform::Platform;
use providers::{Cleaner, registry};
use safety::{Fingerprint, SafeHome};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use thiserror::Error;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_FILES: usize = 100_000;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("filesystem: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON plan: {0}")]
    Json(#[from] serde_json::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    pub provider: String,
    pub path: Option<String>,
    pub reason: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub provider: String,
    /// Relative to the recorded home, never interpreted as an arbitrary root.
    pub path: String,
    pub fingerprint: Fingerprint,
    pub reason: String,
    #[serde(default)]
    pub age_days: i64,
    #[serde(default)]
    pub allocated_bytes: u64,
    #[serde(default)]
    pub recovery: String,
    #[serde(default)]
    pub impact: Option<providers::Impact>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderSummary {
    pub id: String,
    pub name: String,
    pub available: bool,
    pub files: usize,
    pub bytes: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<policy::Policy>,
    pub schema_version: u32,
    pub operation: String,
    pub platform: Platform,
    pub home: String,
    pub generated_at: i64,
    pub min_age_days: u32,
    pub providers: Vec<ProviderSummary>,
    pub candidates: Vec<Candidate>,
    pub total_bytes: u64,
    pub issues: Vec<Issue>,
}
#[derive(Debug, Serialize)]
pub struct CleanReport {
    pub schema_version: u32,
    pub operation: &'static str,
    pub dry_run: bool,
    pub plan: Plan,
    pub removed: Vec<String>,
    /// Logical sizes, not physical disk blocks (compression/snapshots can differ).
    pub eligible_bytes: u64,
    pub eligible_files: usize,
    pub reclaimed_bytes: u64,
    pub stored_bytes: u64,
    pub batch_id: Option<String>,
    pub issues: Vec<Issue>,
}

pub struct Context {
    pub home: PathBuf,
    pub platform: Platform,
}
impl Context {
    pub fn current() -> Result<Self> {
        let home =
            std::env::var_os("HOME").ok_or_else(|| Error::Invalid("HOME is unset".into()))?;
        let ctx = Self {
            home: home.into(),
            platform: Platform::current().map_err(Error::Invalid)?,
        };
        SafeHome::open(&ctx.home)?;
        Ok(ctx)
    }
}
fn recovery(id: &str) -> &'static str {
    if matches!(id, "thumbnails" | "go-build") {
        "local_regeneration"
    } else {
        "may_require_download"
    }
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn cutoff(days: u32) -> Result<i64> {
    if !(1..=36500).contains(&days) {
        return Err(Error::Invalid(
            "min-age-days must be between 1 and 36500".into(),
        ));
    }
    Ok(now() - i64::from(days) * 86400)
}
fn issue(provider: &str, path: Option<String>, reason: impl ToString) -> Issue {
    Issue {
        provider: provider.into(),
        path,
        reason: reason.to_string(),
    }
}
pub fn scan(ctx: &Context, selected: &[String], days: u32) -> Result<Plan> {
    let cutoff = cutoff(days)?;
    let home = SafeHome::open(&ctx.home)?;
    let providers = registry(ctx.platform);
    for id in selected {
        if !providers.iter().any(|p| p.id() == id) {
            return Err(Error::Invalid(format!(
                "unknown provider '{id}'; use doctor"
            )));
        }
    }
    let mut visited = 0;
    let mut plan = Plan {
        policy: None,
        schema_version: SCHEMA_VERSION,
        operation: "scan".into(),
        platform: ctx.platform,
        home: ctx.home.to_str().unwrap().into(),
        generated_at: now(),
        min_age_days: days,
        providers: vec![],
        candidates: vec![],
        total_bytes: 0,
        issues: vec![],
    };
    for provider in providers
        .iter()
        .filter(|p| selected.is_empty() || selected.iter().any(|s| s == p.id()))
    {
        let mut summary = ProviderSummary {
            id: provider.id().into(),
            name: provider.name().into(),
            available: false,
            files: 0,
            bytes: 0,
        };
        match home.directory(Path::new(provider.root())) {
            Ok(_) => {
                summary.available = true;
                let before = plan.candidates.len();

                walk(
                    &home,
                    provider,
                    Path::new(provider.root()),
                    cutoff,
                    &mut visited,
                    &mut plan,
                );
                summary.files = plan.candidates.len() - before;
                summary.bytes = plan.candidates[before..]
                    .iter()
                    .try_fold(0u64, |sum, c| sum.checked_add(c.fingerprint.bytes))
                    .ok_or_else(|| Error::Invalid("size overflow".into()))?;
                plan.total_bytes = plan
                    .total_bytes
                    .checked_add(summary.bytes)
                    .ok_or_else(|| Error::Invalid("size overflow".into()))?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => plan
                .issues
                .push(issue(provider.id(), Some(provider.root().into()), e)),
        }
        plan.providers.push(summary);
    }
    plan.candidates
        .sort_by_key(|c| std::cmp::Reverse(c.fingerprint.bytes));
    plan.providers.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    Ok(plan)
}

/// Apply review filters before emitting a plan. Recount only retained files.
pub fn scan_selected(ctx: &Context, args: &cli::ScanArgs) -> Result<Plan> {
    let policy = args
        .policy
        .as_deref()
        .map(policy::Policy::read)
        .transpose()?;
    let mut plan = scan(ctx, &args.provider, args.min_age_days)?;
    plan.policy = policy;
    filter_plan(&mut plan, args.local_only, args.limit);
    Ok(plan)
}
pub(crate) fn filter_plan(plan: &mut Plan, local_only: bool, limit: Option<u32>) {
    if local_only {
        plan.candidates
            .retain(|c| c.recovery == "local_regeneration");
    }
    if let Some(policy) = &plan.policy {
        let mut bytes = policy.max_bytes;
        let mut files = policy.max_files;
        plan.candidates.retain(|c| {
            if policy.exclusion(c, plan.generated_at).is_some()
                || files == 0
                || c.fingerprint.bytes > bytes
            {
                return false;
            }
            bytes -= c.fingerprint.bytes;
            files -= 1;
            true
        });
    }
    if let Some(n) = limit {
        plan.candidates.truncate(n as usize);
    }
    if plan.policy.is_some() || local_only || limit.is_some() {
        plan.total_bytes = 0;
        for provider in &mut plan.providers {
            provider.files = 0;
            provider.bytes = 0;
            for c in plan.candidates.iter().filter(|c| c.provider == provider.id) {
                provider.files += 1;
                provider.bytes += c.fingerprint.bytes;
            }
            plan.total_bytes += provider.bytes;
        }
        plan.providers.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    }
}

fn walk(
    home: &SafeHome,
    provider: &dyn Cleaner,
    path: &Path,
    cutoff: i64,
    visited: &mut usize,
    plan: &mut Plan,
) {
    if path.components().count() > Path::new(provider.root()).components().count() + 64
        || *visited >= MAX_FILES
    {
        plan.issues.push(issue(
            provider.id(),
            Some(path.display().to_string()),
            "scan limit reached; results incomplete",
        ));
        return;
    }
    let entries = match home.directory(path).and_then(safety::entries) {
        Ok(entries) => entries,
        Err(e) => {
            plan.issues
                .push(issue(provider.id(), Some(path.display().to_string()), e));
            return;
        }
    };
    for entry in entries {
        if *visited >= MAX_FILES {
            plan.issues.push(issue(
                provider.id(),
                Some(path.display().to_string()),
                "scan limit reached; results incomplete",
            ));
            break;
        }
        *visited += 1;
        let child = path.join(entry);
        let Some(relative) = child.to_str() else {
            plan.issues
                .push(issue(provider.id(), None, "non-UTF-8 path skipped"));
            continue;
        };
        match home.metadata(&child) {
            Ok(meta)
                if rustix::fs::FileType::from_raw_mode(meta.st_mode)
                    == rustix::fs::FileType::Directory =>
            {
                walk(home, provider, &child, cutoff, visited, plan)
            }
            Ok(meta) if safety::eligible(&meta, cutoff) && provider.accepts(&child) => {
                plan.candidates.push(Candidate {
                    provider: provider.id().into(),
                    path: relative.into(),
                    fingerprint: Fingerprint::of(&meta),
                    reason: provider.reason().into(),
                    age_days: plan.generated_at.saturating_sub(meta.st_mtime) / 86400,
                    allocated_bytes: (meta.st_blocks as u64).saturating_mul(512),
                    recovery: recovery(provider.id()).into(),
                    impact: Some(providers::impact(provider.id())),
                });
            }
            Ok(_) => {}
            Err(e) if e.raw_os_error() == Some(libc::ELOOP) => {}
            Err(e) => plan
                .issues
                .push(issue(provider.id(), Some(relative.into()), e)),
        }
    }
}

/// Validate all structural data before making any mutation. Never trust summaries or reasons from disk.
pub fn validate_plan(ctx: &Context, plan: &mut Plan) -> Result<()> {
    if plan.schema_version != SCHEMA_VERSION || plan.operation != "scan" {
        return Err(Error::Invalid(
            "unsupported plan schema or operation".into(),
        ));
    }
    if Path::new(&plan.home) != ctx.home || plan.platform != ctx.platform {
        return Err(Error::Invalid(
            "plan belongs to another home or platform".into(),
        ));
    }
    cutoff(plan.min_age_days)?;
    if plan.generated_at > now() + 60 || plan.generated_at < now() - 86400 {
        return Err(Error::Invalid(
            "plan expired or timestamp invalid; scan again (24-hour validity)".into(),
        ));
    }
    validate_contents(ctx, plan)?;
    if let Some(p) = &plan.policy {
        p.verify(plan)?
    }
    Ok(())
}
fn validate_contents(ctx: &Context, plan: &mut Plan) -> Result<()> {
    if plan.candidates.len() > MAX_FILES {
        return Err(Error::Invalid("plan exceeds file limit".into()));
    }
    let providers = registry(ctx.platform);
    let mut seen = HashSet::new();
    for c in &mut plan.candidates {
        let p = providers
            .iter()
            .find(|p| p.id() == c.provider)
            .ok_or_else(|| Error::Invalid(format!("unknown provider '{}'", c.provider)))?;
        let path = Path::new(&c.path);
        if !safety::normal_relative(path)
            || !path.starts_with(p.root())
            || path == Path::new(p.root())
            || !p.accepts(path)
            || !seen.insert(c.path.clone())
        {
            return Err(Error::Invalid(format!(
                "invalid or duplicate candidate for {}: {:?}",
                c.provider, c.path
            )));
        }
        c.reason = p.reason().into();
        c.age_days = now().saturating_sub(c.fingerprint.modified_seconds) / 86400;
        c.recovery = recovery(p.id()).into();
        c.impact = Some(providers::impact(p.id()));
        c.allocated_bytes = 0;
    }
    let mut summaries = Vec::new();
    for p in &providers {
        let items: Vec<_> = plan
            .candidates
            .iter()
            .filter(|c| c.provider == p.id())
            .collect();
        if !items.is_empty() {
            let bytes = items
                .iter()
                .try_fold(0u64, |n, c| n.checked_add(c.fingerprint.bytes))
                .ok_or_else(|| Error::Invalid("plan byte count overflow".into()))?;
            summaries.push(ProviderSummary {
                id: p.id().into(),
                name: p.name().into(),
                available: true,
                files: items.len(),
                bytes,
            });
        }
    }
    plan.total_bytes = summaries
        .iter()
        .try_fold(0u64, |n, s| n.checked_add(s.bytes))
        .ok_or_else(|| Error::Invalid("plan byte count overflow".into()))?;
    plan.providers = summaries;
    Ok(())
}

pub fn clean(ctx: &Context, mut plan: Plan, dry_run: bool) -> Result<CleanReport> {
    validate_plan(ctx, &mut plan)?;
    let home = SafeHome::open(&ctx.home)?;
    let cutoff = cutoff(plan.min_age_days)?;
    let batch = if dry_run || plan.candidates.is_empty() {
        None
    } else {
        Some(recovery::Batch::create(&home, &plan)?)
    };
    let mut report = CleanReport {
        schema_version: SCHEMA_VERSION,
        operation: "clean",
        dry_run,
        issues: plan.issues.clone(),
        plan,
        removed: vec![],
        eligible_bytes: 0,
        eligible_files: 0,
        reclaimed_bytes: 0,
        stored_bytes: 0,
        batch_id: batch.as_ref().map(|b| b.id.clone()),
    };
    for (index, candidate) in report.plan.candidates.iter_mut().enumerate() {
        let path = Path::new(&candidate.path);
        let result = if dry_run {
            home.metadata(path).and_then(|meta| {
                candidate.allocated_bytes = (meta.st_blocks as u64).saturating_mul(512);
                if safety::eligible(&meta, cutoff)
                    && Fingerprint::of(&meta) == candidate.fingerprint
                {
                    Ok(())
                } else {
                    Err(std::io::Error::other(
                        "file changed or is no longer eligible; scan again",
                    ))
                }
            })
        } else {
            batch
                .as_ref()
                .expect("nonempty cleanup")
                .store(&home, index, candidate, cutoff)
        };
        if result.is_ok() {
            report.eligible_files += 1;
            report.eligible_bytes += candidate.fingerprint.bytes;
        }
        match result {
            Ok(()) if !dry_run => {
                report.stored_bytes += candidate.fingerprint.bytes;
                report.removed.push(candidate.path.clone());
            }
            Ok(()) => {}
            Err(e) => {
                report
                    .issues
                    .push(issue(&candidate.provider, Some(candidate.path.clone()), e))
            }
        }
    }
    if report.removed.is_empty()
        && let Some(b) = batch
    {
        b.finish(&home)?;
        report.batch_id = None;
    }
    Ok(report)
}

pub fn format_bytes(bytes: u64) -> String {
    let mut value = bytes as f64;
    let units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let mut index = 0;
    while value >= 1024.0 && index < units.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", units[index])
    }
}

/// Tests call this before creating fixtures or executing cleanup. The harness alone sets the marker.
pub fn assert_test_sandbox() {
    assert!(
        Path::new("/.dockerenv").exists()
            && Path::new("/opt/unleech-test-sandbox").exists()
            && std::env::var("UNLEECH_TEST_SANDBOX").as_deref() == Ok("1"),
        "Tests must run via ./scripts/test.sh inside Docker"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    #[test]
    fn byte_format_boundaries() {
        assert_test_sandbox();
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MiB");
    }
    #[test]
    fn path_component_validation() {
        assert_test_sandbox();
        for invalid in ["", "/", "../x", "x/../y", "x/./y", "x//y", "x/"] {
            assert!(!safety::normal_relative(Path::new(invalid)));
        }
        assert!(safety::normal_relative(Path::new(".npm/_cacache/content")));
    }
    #[test]
    fn cli_selection_and_confirmation_flags() {
        assert_test_sandbox();
        let cli = cli::Cli::try_parse_from([
            "unleech",
            "clean",
            "--provider",
            "npm,pip",
            "--yes",
            "--json",
        ])
        .unwrap();
        assert!(cli.json);
        let Some(cli::Command::Clean(args)) = cli.command else {
            panic!("expected clean");
        };
        assert!(args.yes);
        assert_eq!(args.scan.provider, vec!["npm", "pip"]);
        assert_eq!(args.scan.min_age_days, 30);
    }
}
