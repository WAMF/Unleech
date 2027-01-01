//! Separate read-only inventory of fixed system locations. No cleanup paths are produced.
use crate::{
    MAX_FILES, Result, SCHEMA_VERSION,
    platform::{Platform, linux, macos},
    safety::{self, Fingerprint},
};
use rustix::fs::{AtFlags, FileType, Mode, OFlags, openat, statat};
use serde::Serialize;
use std::{collections::HashSet, ffi::OsStr, fs::File, io, os::unix::fs::MetadataExt, path::Path};

#[derive(Serialize)]
pub struct Location {
    pub path: String,
    pub category: &'static str,
    pub status: &'static str,
    pub files: usize,
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
    pub skipped_links: usize,
    pub risk: &'static str,
    pub tradeoff: &'static str,
    pub guidance: &'static str,
    pub skipped: usize,
    pub first_issue: Option<String>,
}
#[derive(Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub operation: &'static str,
    pub scope: &'static str,
    pub platform: Platform,
    pub cleanup_supported: bool,
    pub complete: bool,
    pub locations: Vec<Location>,
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
}
fn advice(category: &str) -> (&'static str, &'static str, &'static str) {
    match category {
        "logs" => (
            "high",
            "Loss of diagnostics, audit evidence and active log files",
            "Review retention with the service owner before rotating logs.",
        ),
        "package_caches" => (
            "moderate",
            "Cache misses, downloads or failed offline installs",
            "Use the owning package manager after checking offline requirements.",
        ),
        "temporary" => (
            "high",
            "Active installers, sockets and unsaved work may depend on temporary files",
            "Use OS retention controls after checking active sessions.",
        ),
        "developer" => (
            "high",
            "SDKs and simulators may be required by existing builds",
            "Review installed components in Xcode.",
        ),
        "containers" => (
            "high",
            "Volumes can contain the only copy of application data",
            "Inspect image references and volume backups with the container owner.",
        ),
        "applications" => (
            "high",
            "Removal can break applications and shared dependencies",
            "Use the application's uninstaller or package manager.",
        ),
        "package_state" => (
            "critical",
            "Removing package databases or installed dependencies can break upgrades",
            "Keep package state intact. Inspect with the owning package manager.",
        ),
        "application_data" => (
            "critical",
            "Shared application state can include unique user data",
            "Confirm ownership and backups before any maintenance.",
        ),
        _ => (
            "critical",
            "Installed binaries and libraries may be essential to the operating system",
            "Keep intact. Use OS maintenance tools.",
        ),
    }
}
fn child(dir: &File, name: &OsStr) -> io::Result<File> {
    Ok(openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::DIRECTORY,
        Mode::empty(),
    )?
    .into())
}
impl Location {
    fn skip(&mut self, reason: impl ToString) {
        self.status = "partial";
        self.skipped += 1;
        self.first_issue.get_or_insert_with(|| reason.to_string());
    }
    fn walk(
        &mut self,
        dir: File,
        depth: usize,
        left: &mut usize,
        seen: &mut HashSet<(u64, u64)>,
    ) -> io::Result<()> {
        if depth > 64 {
            return Err(io::Error::other("depth limit reached"));
        }
        let device = dir.metadata()?.dev();
        for name in safety::entries(dir.try_clone()?)? {
            if *left == 0 {
                self.skip("entry budget reached");
                break;
            }
            *left -= 1;
            let m = match statat(&dir, &name, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(m) => m,
                Err(e) => {
                    self.skip(e);
                    continue;
                }
            };
            let fp = Fingerprint::of(&m);
            if fp.device != device {
                self.skip("different device");
                continue;
            }
            match FileType::from_raw_mode(m.st_mode) {
                FileType::Directory => {
                    let result = child(&dir, &name).and_then(|next| {
                        if next.metadata()?.dev() != device {
                            return Err(io::Error::other("mount changed"));
                        }
                        self.walk(next, depth + 1, left, seen)
                    });
                    if let Err(e) = result {
                        self.skip(e)
                    }
                }
                FileType::RegularFile if m.st_nlink == 1 || seen.insert((fp.device, fp.inode)) => {
                    self.files += 1;
                    self.logical_bytes = self.logical_bytes.saturating_add(fp.bytes);
                    self.allocated_bytes = self
                        .allocated_bytes
                        .saturating_add((m.st_blocks as u64).saturating_mul(512));
                }
                FileType::Symlink | FileType::RegularFile => self.skipped_links += 1,
                _ => (),
            }
        }
        Ok(())
    }
}
pub fn discover(platform: Platform) -> Result<Report> {
    inventory(platform, File::open("/")?)
}
fn inventory(platform: Platform, root: File) -> Result<Report> {
    let roots = match platform {
        Platform::Linux => linux::SYSTEM,
        Platform::Macos => macos::SYSTEM,
    };
    let mut seen = HashSet::new();
    let mut report = Report {
        schema_version: SCHEMA_VERSION,
        operation: "discover",
        scope: "system",
        platform,
        cleanup_supported: false,
        complete: true,
        locations: vec![],
        allocated_bytes: 0,
        logical_bytes: 0,
    };
    for &(path, category) in roots {
        let (risk, tradeoff, guidance) = advice(category);
        let mut loc = Location {
            path: format!("/{path}"),
            category,
            status: "measured",
            files: 0,
            allocated_bytes: 0,
            logical_bytes: 0,
            skipped_links: 0,
            risk,
            tradeoff,
            guidance,
            skipped: 0,
            first_issue: None,
        };
        let dir = Path::new(path)
            .iter()
            .try_fold(root.try_clone()?, |d, n| child(&d, n));
        let mut left = MAX_FILES;
        match dir {
            Ok(dir) => {
                if let Err(e) = loc.walk(dir, 0, &mut left, &mut seen) {
                    loc.skip(e)
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => loc.status = "absent",
            Err(e) => loc.skip(e),
        }
        report.complete &= loc.status != "partial";
        report.allocated_bytes = report.allocated_bytes.saturating_add(loc.allocated_bytes);
        report.logical_bytes = report.logical_bytes.saturating_add(loc.logical_bytes);
        report.locations.push(loc);
    }
    report
        .locations
        .sort_by_key(|l| std::cmp::Reverse(l.allocated_bytes));
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};
    #[test]
    fn system_layouts_exclude_links_and_keep_partial_results() {
        crate::assert_test_sandbox();
        for (platform, cache, log, apps) in [
            (Platform::Linux, "var/cache", "var/log", "opt"),
            (
                Platform::Macos,
                "Library/Caches",
                "Library/Logs",
                "Applications",
            ),
        ] {
            let root = tempfile::tempdir().unwrap();
            let p = root.path();
            fs::create_dir_all(p.join(cache)).unwrap();
            fs::create_dir_all(p.join(log)).unwrap();
            let file = p.join(cache).join("archive");
            fs::write(&file, b"data").unwrap();
            fs::hard_link(&file, p.join(log).join("second")).unwrap();
            fs::write(p.join("outside"), b"private").unwrap();
            symlink(p.join("outside"), p.join(cache).join("link")).unwrap();
            symlink(p, p.join(apps)).unwrap();
            let r = inventory(platform, File::open(p).unwrap()).unwrap();
            assert!(!r.complete && !r.cleanup_supported);
            assert_eq!(r.logical_bytes, 4);
            assert!(
                r.locations
                    .iter()
                    .any(|l| l.status == "partial" && l.category == "applications")
            );
            assert!(
                r.locations
                    .iter()
                    .all(|l| !l.guidance.is_empty() && !l.risk.is_empty())
            );
        }
    }
}
