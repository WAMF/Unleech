use crate::{
    Candidate, Context, Error, Issue, Plan, Result, SCHEMA_VERSION, issue, now,
    safety::{self, Fingerprint, SafeHome},
};
use rustix::fs::{AtFlags, Mode, OFlags, mkdirat, openat, statat, unlinkat};
use serde::Serialize;
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};
const ROOT: &str = ".unleech-recovery";
const MANIFEST: &str = "plan.json";
const MAX: u64 = 64 * 1024 * 1024;
fn invalid(s: &str) -> io::Error {
    io::Error::other(s)
}
fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.split('-').count() == 3
        && id
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}
fn private(home: &SafeHome, path: &Path) -> io::Result<File> {
    let dir = home.directory(path)?;
    if dir.metadata()?.mode() & 0o077 != 0 {
        return Err(invalid("recovery directory must be private (0700)"));
    }
    Ok(dir)
}
fn locked(home: &SafeHome, id: &str) -> io::Result<File> {
    if !valid_id(id) {
        return Err(invalid("invalid recovery ID"));
    }
    private(home, Path::new(ROOT))?;
    let dir = private(home, &Path::new(ROOT).join(id))?;
    dir.try_lock()
        .map_err(|_| invalid("batch busy or locking unavailable"))?;
    Ok(dir)
}
#[cfg(target_os = "linux")]
fn move_new(from: &File, name: &OsStr, to: &File, dest: &OsStr) -> io::Result<()> {
    use rustix::fs::{RenameFlags, renameat_with};
    Ok(renameat_with(from, name, to, dest, RenameFlags::NOREPLACE)?)
}
#[cfg(target_os = "macos")]
fn move_new(from: &File, name: &OsStr, to: &File, dest: &OsStr) -> io::Result<()> {
    use std::{
        ffi::CString,
        os::{fd::AsRawFd, unix::ffi::OsStrExt},
    };
    let a = CString::new(name.as_bytes())?;
    let b = CString::new(dest.as_bytes())?;
    // SAFETY: both descriptors and single-component C strings live through the call.
    if unsafe {
        libc::renameatx_np(
            from.as_raw_fd(),
            a.as_ptr(),
            to.as_raw_fd(),
            b.as_ptr(),
            libc::RENAME_EXCL,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub(crate) struct Batch {
    pub id: String,
    dir: File,
}
impl Batch {
    pub fn create(home: &SafeHome, plan: &Plan) -> Result<Self> {
        let bytes = serde_json::to_vec(plan)?;
        if bytes.len() as u64 > MAX {
            return Err(Error::Invalid(
                "recovery plan too large, use --limit".into(),
            ));
        }
        match mkdirat(&home.0, ROOT, Mode::RWXU) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => (),
            Err(e) => return Err(io::Error::from(e).into()),
        }
        let root = private(home, Path::new(ROOT))?;
        let id = format!(
            "{}-{}-{}",
            now(),
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        mkdirat(&root, &id, Mode::RWXU).map_err(io::Error::from)?;
        let dir = locked(home, &id)?;
        let mut file: File = openat(
            &dir,
            MANIFEST,
            OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(io::Error::from)?
        .into();
        file.write_all(&bytes)?;
        file.sync_all()?;
        dir.sync_all()?;
        root.sync_all()?;
        home.0.sync_all()?;
        Ok(Self { id, dir })
    }
    pub fn store(
        &self,
        home: &SafeHome,
        index: usize,
        c: &mut Candidate,
        cutoff: i64,
    ) -> io::Result<()> {
        let (parent, name) = home.parent(Path::new(&c.path))?;
        let m = statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if !safety::eligible(&m, cutoff) || Fingerprint::of(&m) != c.fingerprint {
            return Err(invalid("file changed or no longer eligible"));
        }
        c.allocated_bytes = (m.st_blocks as u64).saturating_mul(512);
        move_new(&parent, name, &self.dir, OsStr::new(&index.to_string()))
    }
    pub fn finish(&self, home: &SafeHome) -> io::Result<()> {
        let root = private(home, Path::new(ROOT))?;
        unlinkat(&self.dir, MANIFEST, AtFlags::empty())?;
        unlinkat(root, &self.id, AtFlags::REMOVEDIR)?;
        Ok(())
    }
    fn load(ctx: &Context, home: &SafeHome, id: &str) -> Result<(Self, Plan)> {
        let dir = locked(home, id)?;
        let meta = statat(&dir, MANIFEST, AtFlags::SYMLINK_NOFOLLOW).map_err(io::Error::from)?;
        if !safety::eligible(&meta, i64::MAX) || meta.st_size as u64 > MAX {
            return Err(invalid("unsafe recovery manifest").into());
        }
        let file: File = openat(
            &dir,
            MANIFEST,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(io::Error::from)?
        .into();
        let mut plan: Plan = serde_json::from_reader(file.take(MAX + 1))?;
        if plan.schema_version != SCHEMA_VERSION
            || plan.operation != "scan"
            || plan.platform != ctx.platform
            || Path::new(&plan.home) != ctx.home
        {
            return Err(invalid("foreign recovery plan").into());
        }
        crate::validate_contents(ctx, &mut plan)?;
        Ok((Self { id: id.into(), dir }, plan))
    }
}
#[derive(Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub operation: &'static str,
    pub batch_id: String,
    pub dry_run: bool,
    pub paths: Vec<String>,
    pub bytes: u64,
    pub issues: Vec<Issue>,
}
pub fn history(ctx: &Context) -> Result<Vec<String>> {
    let home = SafeHome::open(&ctx.home)?;
    let root = match private(&home, Path::new(ROOT)) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut ids: Vec<_> = safety::entries(root)?
        .into_iter()
        .filter_map(|s| s.into_string().ok())
        .filter(|s| valid_id(s))
        .collect();
    ids.sort_by_key(|s| {
        std::cmp::Reverse(
            s.rsplit('-')
                .next()
                .and_then(|n| n.parse::<u128>().ok())
                .unwrap_or_default(),
        )
    });
    Ok(ids)
}
pub fn recover(ctx: &Context, id: &str, purge: bool, dry_run: bool) -> Result<Report> {
    let home = SafeHome::open(&ctx.home)?;
    let (batch, plan) = Batch::load(ctx, &home, id)?;
    let mut report = Report {
        schema_version: SCHEMA_VERSION,
        operation: if purge { "purge" } else { "undo" },
        batch_id: id.into(),
        dry_run,
        paths: vec![],
        bytes: 0,
        issues: vec![],
    };
    let batch_device = batch.dir.metadata()?.dev();
    for (i, c) in plan.candidates.iter().enumerate() {
        let key = i.to_string();
        let result = (|| -> io::Result<bool> {
            let m = match statat(&batch.dir, &key, AtFlags::SYMLINK_NOFOLLOW) {
                Err(rustix::io::Errno::NOENT) => return Ok(false),
                result => result?,
            };
            let fp = Fingerprint::of(&m);
            // Devices can be renumbered across mounts. Rename changes ctime.
            let mut expected = c.fingerprint.clone();
            expected.device = batch_device;
            expected.changed_seconds = fp.changed_seconds;
            expected.changed_nanos = fp.changed_nanos;
            if !safety::eligible(&m, i64::MAX) || fp != expected {
                return Err(invalid("recovery file changed"));
            }
            if purge {
                if !dry_run {
                    unlinkat(&batch.dir, &key, AtFlags::empty())?
                }
            } else {
                let (parent, name) = home.parent(Path::new(&c.path))?;
                match statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW) {
                    Err(rustix::io::Errno::NOENT) => (),
                    Ok(_) => return Err(invalid("destination exists, retained in recovery")),
                    Err(e) => return Err(e.into()),
                }
                if !dry_run {
                    move_new(&batch.dir, OsStr::new(&key), &parent, name)?
                }
            }
            Ok(true)
        })();
        match result {
            Ok(true) => {
                report.paths.push(c.path.clone());
                report.bytes += c.fingerprint.bytes
            }
            Ok(false) => (),
            Err(e) => report
                .issues
                .push(issue(&c.provider, Some(c.path.clone()), e)),
        }
    }
    if !dry_run && report.issues.is_empty() {
        let entries = safety::entries(batch.dir.try_clone()?)?;
        if entries.len() == 1 && entries[0] == MANIFEST {
            batch.finish(&home)?
        } else {
            report.issues.push(issue(
                "recovery",
                None,
                "unexpected batch contents retained",
            ))
        }
    }
    Ok(report)
}
