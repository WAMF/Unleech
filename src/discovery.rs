//! Metadata-only inventory. Inventory paths never become cleanup inputs.
use crate::{
    Context, Issue, MAX_FILES, Result, SCHEMA_VERSION, filter_plan, issue,
    platform::{Platform, linux, macos},
    policy::Policy,
    providers::{Cleaner, registry},
    safety::{self, Fingerprint, SafeHome},
    scan,
};
use rustix::fs::{AtFlags, FileType, statat};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io,
    os::unix::fs::MetadataExt,
    path::Path,
};

#[derive(Default, Serialize)]
pub struct Totals {
    pub files: usize,
    pub logical_bytes: u64,
    pub allocated_bytes: u64,
    pub eligible_bytes: u64,
}
impl Totals {
    fn count(&mut self, f: &Finding) {
        self.files += 1;
        self.logical_bytes = self.logical_bytes.saturating_add(f.logical_bytes);
        self.allocated_bytes = self.allocated_bytes.saturating_add(f.allocated_bytes);
        if f.decision == "eligible" {
            self.eligible_bytes = self.eligible_bytes.saturating_add(f.logical_bytes)
        }
    }
}
#[derive(Serialize)]
pub struct Finding {
    pub impact: Option<crate::providers::Impact>,
    pub path: String,
    pub category: &'static str,
    pub logical_bytes: u64,
    pub allocated_bytes: u64,
    pub age_days: i64,
    pub provider: Option<String>,
    pub decision: &'static str,
    pub reason: String,
}
#[derive(Serialize)]
pub struct Inventory {
    pub schema_version: u32,
    pub operation: &'static str,
    pub platform: Platform,
    pub scope: &'static str,
    pub policy: Option<Policy>,
    pub totals: Totals,
    pub categories: BTreeMap<&'static str, Totals>,
    pub decisions: BTreeMap<&'static str, Totals>,
    pub largest: Vec<Finding>,
    pub skipped_links: usize,
    pub issues: Vec<Issue>,
}

fn category(platform: Platform, path: &Path) -> &'static str {
    let (cache, trash, support) = match platform {
        Platform::Linux => (linux::CACHES, linux::TRASH, linux::SUPPORT),
        Platform::Macos => (macos::CACHES, macos::TRASH, macos::SUPPORT),
    };
    if path.starts_with(".unleech-recovery") {
        "recovery"
    } else if path.starts_with(trash) {
        "trash"
    } else if path.starts_with(cache) {
        "caches"
    } else if path.starts_with(support) {
        "application_data"
    } else if path.starts_with("Downloads") {
        "downloads"
    } else if ["Pictures", "Music", "Movies", "Videos"]
        .iter()
        .any(|p| path.starts_with(p))
    {
        "media"
    } else if path.starts_with("Documents") || path.starts_with("Desktop") {
        "personal"
    } else if (platform == Platform::Macos
        && path.starts_with("Library/Developer/Xcode/DerivedData"))
        || path
            .iter()
            .any(|x| x == "node_modules" || x == "target" || x == ".dart_tool")
    {
        "development"
    } else {
        "other"
    }
}
fn installer(platform: Platform, path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match platform {
        Platform::Linux => matches!(
            ext.as_str(),
            "deb" | "rpm" | "appimage" | "flatpakref" | "snap"
        ),
        Platform::Macos => matches!(ext.as_str(), "dmg" | "pkg" | "mpkg"),
    }
}

fn explanation(group: &str) -> &'static str {
    match group {
        "recovery" => "Retained for undo. Review the batch with history and purge --dry-run.",
        "trash" => "May contain restorable user files. Review with the desktop trash manager.",
        "development" => {
            "Possible dependencies or build artifacts. Check project ownership and rebuild requirements."
        }
        "downloads" => "May be an installer or the only copy of a download. Review manually.",
        "caches" => "Unrecognized cache layout. Location alone does not establish safety.",
        "application_data" => "Application state can include databases and user files. Keep.",
        _ => "No verified regeneration rule. Keep unless the owner reviews it.",
    }
}
struct Walk<'a> {
    home: &'a SafeHome,
    report: &'a mut Inventory,
    seen: HashSet<(u64, u64)>,
    visited: usize,
}
impl Walk<'_> {
    fn visit(
        &mut self,
        dir: File,
        parent: &Path,
        depth: usize,
        record: &mut impl FnMut(&mut Inventory, &Path, &rustix::fs::Stat),
    ) {
        let result = (|| -> io::Result<()> {
            if depth > 64 {
                return Err(io::Error::other("depth limit reached"));
            }
            let device = dir.metadata()?.dev();
            for name in safety::entries(dir.try_clone()?)? {
                if self.visited == MAX_FILES {
                    self.visited += 1;
                    return Err(io::Error::other("inventory limit reached, partial totals"));
                }
                if self.visited > MAX_FILES {
                    break;
                }
                self.visited += 1;
                let path = parent.join(&name);
                if path.to_str().is_none() {
                    self.report
                        .issues
                        .push(issue("discover", None, "non-UTF-8 path skipped"));
                    continue;
                }
                let meta = match statat(&dir, &name, AtFlags::SYMLINK_NOFOLLOW) {
                    Ok(m) => m,
                    Err(e) => {
                        self.report.issues.push(issue(
                            "discover",
                            Some(path.display().to_string()),
                            e,
                        ));
                        continue;
                    }
                };
                let fp = Fingerprint::of(&meta);
                if fp.device != device {
                    self.report.issues.push(issue(
                        "discover",
                        Some(path.display().to_string()),
                        "other filesystem skipped",
                    ));
                    continue;
                }
                match FileType::from_raw_mode(meta.st_mode) {
                    FileType::Directory => match self.home.inventory_directory(&path) {
                        Ok(child) => self.visit(child, &path, depth + 1, record),
                        Err(e) => self.report.issues.push(issue(
                            "discover",
                            Some(path.display().to_string()),
                            e,
                        )),
                    },
                    FileType::RegularFile if self.seen.insert((fp.device, fp.inode)) => {
                        record(self.report, &path, &meta)
                    }
                    FileType::Symlink | FileType::RegularFile => self.report.skipped_links += 1,
                    _ => (),
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.report
                .issues
                .push(issue("discover", Some(parent.display().to_string()), e))
        }
    }
}

pub fn discover(ctx: &Context, top: u32, policy: Option<Policy>) -> Result<Inventory> {
    inventory(ctx, top, policy, |_, _, _| {})
}
pub(crate) fn inventory(
    ctx: &Context,
    top: u32,
    policy: Option<Policy>,
    mut observe: impl FnMut(&Path, &rustix::fs::Stat, &Finding),
) -> Result<Inventory> {
    if let Some(p) = &policy {
        p.check()?
    }
    let home = SafeHome::open(&ctx.home)?;
    let providers = registry(ctx.platform);
    let mut plan = scan(ctx, &[], 30)?;
    let all: HashMap<_, _> = plan
        .candidates
        .iter()
        .map(|c| (c.path.clone(), c.clone()))
        .collect();
    plan.policy = policy;
    filter_plan(&mut plan, false, None);
    let selected: HashSet<_> = plan.candidates.iter().map(|c| c.path.as_str()).collect();
    let mut report = Inventory {
        schema_version: SCHEMA_VERSION,
        operation: "discover",
        platform: ctx.platform,
        scope: "home",
        policy: plan.policy,
        totals: Totals::default(),
        categories: BTreeMap::new(),
        decisions: BTreeMap::new(),
        largest: vec![],
        skipped_links: 0,
        issues: plan.issues,
    };
    let mut walk = Walk {
        home: &home,
        report: &mut report,
        seen: HashSet::new(),
        visited: 0,
    };
    let mut ranked = BTreeMap::new();
    walk.visit(
        home.0.try_clone()?,
        Path::new(""),
        0,
        &mut |out, path, m| {
            let relative = path.to_str().unwrap();
            let fp = Fingerprint::of(m);
            let provider = providers.iter().find(|p| path.starts_with(p.root()));
            let group = if provider.is_some() {
                "caches"
            } else {
                category(ctx.platform, path)
            };
            let (decision, reason) = if m.st_nlink != 1 {
                (
                    "protected",
                    "Shared inode. Removing one name may free no space.",
                )
            } else if let Some(c) = all.get(relative) {
                if fp != c.fingerprint {
                    ("protected", "Changed during inventory. Scan again.")
                } else if selected.contains(relative) {
                    ("eligible", c.reason.as_str())
                } else {
                    (
                        "excluded",
                        out.policy
                            .as_ref()
                            .and_then(|p| p.exclusion(c, plan.generated_at))
                            .unwrap_or("Outside policy file or byte budget"),
                    )
                }
            } else if let Some(p) = provider {
                if !p.accepts(path) {
                    ("protected", explanation("caches"))
                } else if m.st_mtime > plan.generated_at - 30 * 86400 {
                    ("protected", "Modified within the default 30-day window.")
                } else {
                    (
                        "protected",
                        "Failed safety checks or absent from the scan snapshot.",
                    )
                }
            } else if group == "downloads" && installer(ctx.platform, path) {
                ("review", "Possible installer or standalone application. Check offline needs and replacement availability.")
            } else if matches!(group, "downloads" | "development" | "trash") {
                ("review", explanation(group))
            } else {
                ("protected", explanation(group))
            };
            let item = Finding {
                impact: all.get(relative).and_then(|c| c.impact.clone()),
                path: relative.into(),
                category: group,
                logical_bytes: fp.bytes,
                allocated_bytes: (m.st_blocks as u64).saturating_mul(512),
                age_days: plan.generated_at.saturating_sub(m.st_mtime).max(0) / 86400,
                provider: provider.map(|p| p.id().into()),
                decision,
                reason: reason.into(),
            };
            observe(path,m,&item);
            out.totals.count(&item);
            out.categories.entry(group).or_default().count(&item);
            out.decisions.entry(decision).or_default().count(&item);
            ranked.insert(
                (item.allocated_bytes, item.logical_bytes, out.totals.files),
                item,
            );
            if ranked.len() > top as usize {
                ranked.pop_first();
            }
        },
    );
    report.largest = ranked.into_values().rev().collect();
    Ok(report)
}
