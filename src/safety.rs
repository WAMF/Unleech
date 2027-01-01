use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, Stat, openat, statat};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs::File,
    io,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Component, Path},
};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fingerprint {
    pub device: u64,
    pub inode: u64,
    pub bytes: u64,
    pub modified_seconds: i64,
    pub modified_nanos: i64,
    pub changed_seconds: i64,
    pub changed_nanos: i64,
}
impl Fingerprint {
    #[allow(clippy::unnecessary_cast)] // Darwin and Linux use different integer widths
    pub fn of(m: &Stat) -> Self {
        Self {
            device: m.st_dev as u64,
            inode: m.st_ino as u64,
            bytes: m.st_size as u64,
            modified_seconds: m.st_mtime as i64,
            modified_nanos: m.st_mtime_nsec as i64,
            changed_seconds: m.st_ctime as i64,
            changed_nanos: m.st_ctime_nsec as i64,
        }
    }
}
fn uid() -> u32 {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() }
}
fn invalid(s: &str) -> io::Error {
    io::Error::other(s)
}
pub fn normal_relative(p: &Path) -> bool {
    p.components().all(|c| matches!(c, Component::Normal(_)))
        && p.as_os_str()
            .as_bytes()
            .split(|b| *b == b'/')
            .all(|c| !c.is_empty() && c != b"." && c != b".." && !c.contains(&0))
}
enum Access {
    HomePath,
    Inventory,
    Private,
}
fn descend(mut dir: File, path: &Path, access: Access) -> io::Result<File> {
    if !normal_relative(path) {
        return Err(invalid("unsafe path"));
    }
    for part in path.components() {
        let child: File = openat(
            &dir,
            part.as_os_str(),
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW,
            Mode::empty(),
        )?
        .into();
        if !matches!(access, Access::HomePath) {
            let m = child.metadata()?;
            if m.uid() != uid() || m.dev() != dir.metadata()?.dev() {
                return Err(invalid("foreign owner or different device"));
            }
            if m.mode() & 0o002 != 0 {
                return Err(invalid(
                    "world-writable directory refused. Review sharing permissions first",
                ));
            }
            if matches!(access, Access::Private) && m.mode() & 0o020 != 0 {
                return Err(invalid(
                    "group-writable directory refused. Remove group write only if this directory should be private",
                ));
            }
        }
        dir = child;
    }
    Ok(dir)
}
pub(crate) struct SafeHome(pub(crate) File);
impl SafeHome {
    pub fn open(path: &Path) -> io::Result<Self> {
        let s = path
            .to_str()
            .and_then(|s| s.strip_prefix('/'))
            .ok_or_else(|| invalid("absolute UTF-8 home required"))?;
        if uid() == 0
            || !s.contains('/')
            || matches!(
                s.split('/').next(),
                Some(
                    "etc"
                        | "usr"
                        | "var"
                        | "bin"
                        | "sbin"
                        | "dev"
                        | "proc"
                        | "sys"
                        | "System"
                        | "Library"
                )
            )
        {
            return Err(invalid("root execution or protected home refused"));
        }
        let dir = descend(File::open("/")?, Path::new(s), Access::HomePath)?;
        let m = dir.metadata()?;
        if m.uid() != uid() || m.mode() & 0o022 != 0 {
            return Err(invalid("home must be private and owned by current user"));
        }
        Ok(Self(dir))
    }
    pub fn directory(&self, path: &Path) -> io::Result<File> {
        descend(self.0.try_clone()?, path, Access::Private)
    }
    pub(crate) fn inventory_directory(&self, path: &Path) -> io::Result<File> {
        descend(self.0.try_clone()?, path, Access::Inventory)
    }
    pub(crate) fn parent<'a>(&self, path: &'a Path) -> io::Result<(File, &'a std::ffi::OsStr)> {
        if !normal_relative(path) {
            return Err(invalid("invalid path"));
        }
        Ok((
            self.directory(path.parent().unwrap())?,
            path.file_name().unwrap(),
        ))
    }
    pub fn metadata(&self, path: &Path) -> io::Result<Stat> {
        let (parent, name) = self.parent(path)?;
        Ok(statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW)?)
    }
}
pub fn eligible(meta: &Stat, cutoff: i64) -> bool {
    FileType::from_raw_mode(meta.st_mode) == FileType::RegularFile
        && meta.st_uid == uid()
        && meta.st_nlink == 1
        && meta.st_size > 0
        && meta.st_mtime <= cutoff
}
pub fn entries(dir: File) -> io::Result<Vec<OsString>> {
    let mut names = vec![];
    for entry in Dir::read_from(dir)? {
        let entry = entry?;
        let bytes = entry.file_name().to_bytes();
        if bytes != b"." && bytes != b".." {
            names.push(OsString::from_vec(bytes.to_vec()))
        }
        if names.len() > 100_000 {
            return Err(invalid("directory entry limit exceeded"));
        }
    }
    names.sort();
    Ok(names)
}
