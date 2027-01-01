//! Review only. Paths in this report never authorize deletion.
use crate::{
    Context, Issue, Result, SCHEMA_VERSION, discovery, issue,
    platform::Platform,
    safety::{self, Fingerprint, SafeHome},
};
use rustix::fs::{Mode, OFlags, fstat, openat};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub operation: &'static str,
    pub platform: Platform,
    pub scope: &'static str,
    pub cleanup_supported: bool,
    pub entries: BTreeMap<PathBuf, Entry>,
    pub project_artifacts: Vec<Hint>,
    pub possible_leftovers: Vec<Hint>,
    pub duplicate_min_bytes: Option<u64>,
    pub duplicates: Vec<Copies>,
    pub skipped_links: usize,
    pub issues: Vec<Issue>,
}
#[derive(Default, Serialize)]
pub struct Entry {
    pub directory: bool,
    pub logical_bytes: u64,
    pub allocated_bytes: u64,
    pub newest_days: i64,
    pub reason: String,
}
#[derive(Serialize)]
pub struct Hint {
    pub path: PathBuf,
    pub evidence: String,
    pub risk: &'static str,
    pub reason: &'static str,
}
#[derive(Serialize)]
pub struct Copies {
    pub paths: Vec<PathBuf>,
    pub redundant_logical_bytes: u64,
    pub reason: &'static str,
}

fn hints(r: &mut Report) {
    let roots: &[&str] = match r.platform {
        Platform::Linux => &[".cache", ".config", ".local/share", ".var/app"],
        Platform::Macos => &[
            "Library/Caches",
            "Library/Application Support",
            "Library/Containers",
        ],
    };
    for (path, e) in &r.entries {
        if !e.directory {
            continue;
        }
        let Some(parent) = path.parent() else {
            continue;
        };
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !(r.platform == Platform::Macos && name.starts_with("com.apple."))
            && roots.iter().any(|root| parent == Path::new(root))
            && e.newest_days >= 90
            && name.split('.').count() >= 3
            && name.split('.').all(|s| {
                !s.is_empty()
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            })
        {
            let launcher = format!(".local/share/applications/{name}.desktop");
            let bundle = format!("Applications/{}.app", name.rsplit('.').next().unwrap());
            let installed = match r.platform {
                Platform::Linux => r.entries.contains_key(Path::new(&launcher)),
                Platform::Macos => r.entries.contains_key(Path::new(&bundle)),
            };
            if !installed {
                r.possible_leftovers.push(Hint{
path:path.clone(),
evidence:format!("App-like ID, newest observed file {} days old, no exact user launcher or bundle hint",e.newest_days),
risk:"high",
reason:"Installation unknown. Verify system and user installs and back up settings, databases and documents before considering removal.",
});
            }
        }
        if !visible(parent)
            || path.ancestors().skip(1).any(|p| {
                matches!(
                    p.file_name().and_then(|n| n.to_str()),
                    Some("node_modules" | "target")
                )
            })
        {
            continue;
        }
        let markers: &[&str] = match name {
            "target" => &["Cargo.toml"],
            "node_modules" | ".next" | "dist" => &["package.json"],
            "build" => &[
                "pubspec.yaml",
                "build.gradle",
                "build.gradle.kts",
                "pyproject.toml",
            ],
            _ => continue,
        };
        if let Some(marker) = markers
            .iter()
            .map(|m| parent.join(m))
            .find(|m| r.entries.get(m).is_some_and(|e| !e.directory))
        {
            r.project_artifacts.push(Hint{
path:path.clone(),
evidence:format!("Sibling {}",marker.display()),
risk:"medium",
reason:"May contain local changes or release builds. Verify sources, lockfiles, network access and rebuild cost.",
});
        }
    }
}
fn visible(path: &Path) -> bool {
    !path.starts_with("Library")
        && !path.starts_with("Applications")
        && !path
            .iter()
            .any(|part| part.as_encoded_bytes().starts_with(b"."))
}
type Candidate = (PathBuf, Fingerprint);
fn check(f: &File, fp: &Fingerprint) -> io::Result<()> {
    let m = fstat(f)?;
    if !safety::eligible(&m, i64::MAX) || Fingerprint::of(&m) != *fp {
        return Err(io::Error::other("file changed during comparison"));
    }
    Ok(())
}
fn open(home: &SafeHome, (path, fp): &Candidate) -> io::Result<File> {
    let (dir, name) = home.parent(path)?;
    let f: File = openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::NOCTTY,
        Mode::empty(),
    )?
    .into();
    check(&f, fp)?;
    Ok(f)
}
enum Failure {
    Reference(io::Error),
    Incoming(io::Error),
}
fn equal(
    home: &SafeHome,
    a: &Candidate,
    b: &Candidate,
    budget: &mut u64,
) -> std::result::Result<bool, Failure> {
    let mut left = open(home, a).map_err(Failure::Reference)?;
    let mut right = open(home, b).map_err(Failure::Incoming)?;
    *budget -= 2 * a.1.bytes;
    let mut remaining = a.1.bytes;
    let mut x = [0; 16384];
    let mut y = [0; 16384];
    while remaining > 0 {
        let n = remaining.min(x.len() as u64) as usize;
        left.read_exact(&mut x[..n]).map_err(Failure::Reference)?;
        right.read_exact(&mut y[..n]).map_err(Failure::Incoming)?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
        remaining -= n as u64;
    }
    check(&left, &a.1).map_err(Failure::Reference)?;
    check(&right, &b.1).map_err(Failure::Incoming)?;
    Ok(true)
}
fn compare(home: &SafeHome, buckets: BTreeMap<u64, Vec<Candidate>>, r: &mut Report) {
    let mut budget = 1024u64.pow(3);
    let mut attempts = 10000;
    let mut partial = false;
    for (size, files) in buckets.into_iter().rev() {
        if files.len() < 2 {
            continue;
        }
        let mut groups: Vec<Vec<Candidate>> = vec![];
        'next: for file in files {
            let mut index = 0;
            while index < groups.len() {
                let group = &mut groups[index];
                if attempts == 0 || size > budget / 2 {
                    partial = true;
                    break 'next;
                }

                attempts -= 1;
                match equal(home, &group[0], &file, &mut budget) {
                    Ok(true) => {
                        group.push(file);
                        continue 'next;
                    }
                    Ok(false) => index += 1,
                    Err(Failure::Reference(err)) => {
                        // Retry this candidate against a surviving representative.
                        let failed = group.swap_remove(0);
                        r.issues.push(issue(
                            "duplicates",
                            Some(failed.0.display().to_string()),
                            err,
                        ));
                        if group.is_empty() {
                            groups.swap_remove(index);
                        }
                    }
                    Err(Failure::Incoming(err)) => {
                        r.issues
                            .push(issue("duplicates", Some(file.0.display().to_string()), err));
                        continue 'next;
                    }
                }
            }
            match open(home, &file) {
                Ok(_) => groups.push(vec![file]),
                Err(err) => {
                    r.issues
                        .push(issue("duplicates", Some(file.0.display().to_string()), err))
                }
            }
        }
        for group in groups.into_iter().filter(|g| g.len() > 1) {
            r.duplicates.push(Copies{
redundant_logical_bytes:size*(group.len()-1) as u64,
paths:group.into_iter().map(|f|f.0).collect(),
reason:"Byte-identical at comparison. Copies may serve separate purposes or share physical storage. Verify backups and references.",
});
        }
    }
    if partial {
        r.issues.push(issue(
            "duplicates",
            None,
            "comparison budget reached, partial results",
        ))
    }
}
pub fn explore(ctx: &Context, min: Option<u64>) -> Result<Report> {
    let mut entries = BTreeMap::new();
    let mut buckets: BTreeMap<u64, Vec<Candidate>> = BTreeMap::new();
    let inv = discovery::inventory(ctx, 1, None, |path, m, f| {
        let file = Entry {
            directory: false,
            logical_bytes: f.logical_bytes,
            allocated_bytes: f.allocated_bytes,
            newest_days: f.age_days,
            reason: f.reason.clone(),
        };
        entries.insert(path.to_owned(), file);
        for parent in path
            .ancestors()
            .skip(1)
            .take_while(|p| !p.as_os_str().is_empty())
        {
            let e = entries.entry(parent.to_owned()).or_insert_with(|| Entry {
                directory: true,
                newest_days: i64::MAX,
                ..Entry::default()
            });
            e.logical_bytes = e.logical_bytes.saturating_add(f.logical_bytes);
            e.allocated_bytes = e.allocated_bytes.saturating_add(f.allocated_bytes);
            e.newest_days = e.newest_days.min(f.age_days);
        }
        if min.is_some_and(|n| f.logical_bytes >= n)
            && path.components().count() > 1
            && visible(path)
            && safety::eligible(m, i64::MAX)
        {
            buckets
                .entry(f.logical_bytes)
                .or_default()
                .push((path.to_owned(), Fingerprint::of(m)));
        }
    })?;
    let mut r = Report {
        schema_version: SCHEMA_VERSION,
        operation: "explore",
        platform: ctx.platform,
        scope: "home",
        cleanup_supported: false,
        entries,
        project_artifacts: vec![],
        possible_leftovers: vec![],
        duplicate_min_bytes: min,
        duplicates: vec![],
        skipped_links: inv.skipped_links,
        issues: inv.issues,
    };
    hints(&mut r);
    if min.is_some() {
        compare(&SafeHome::open(&ctx.home)?, buckets, &mut r)
    }
    Ok(r)
}
