use crate::{
    Context, SCHEMA_VERSION,
    providers::{Cleaner, registry},
    safety::SafeHome,
};
use serde::Serialize;
use std::{env, os::unix::fs::PermissionsExt, path::PathBuf};

/// External tool boundary. No tools are executed during discovery or file cleanup.
pub trait CommandRunner {
    fn available(&self, command: &str) -> bool;
}
pub struct SystemRunner;
impl CommandRunner for SystemRunner {
    fn available(&self, command: &str) -> bool {
        env::var_os("PATH").is_some_and(|paths| {
            env::split_paths(&paths)
                .filter(|p| p.is_absolute())
                .any(|p| {
                    let path: PathBuf = p.join(command);
                    path.metadata()
                        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                })
        })
    }
}
#[derive(Serialize)]
pub struct Capability {
    pub impact: crate::providers::Impact,
    pub id: String,
    pub path: String,
    pub status: String,
    pub detail: String,
}
#[derive(Serialize)]
pub struct Integration {
    pub id: &'static str,
    pub detected: bool,
    pub cleanup_supported: bool,
    pub reason: &'static str,
}
#[derive(Serialize)]
pub struct Doctor {
    pub schema_version: u32,
    pub operation: &'static str,
    pub platform: crate::platform::Platform,
    pub providers: Vec<Capability>,
    pub integrations: Vec<Integration>,
    pub notes: Vec<&'static str>,
}
pub fn doctor(ctx: &Context, runner: &dyn CommandRunner) -> Doctor {
    let home = SafeHome::open(&ctx.home);
    let providers = registry(ctx.platform)
        .iter()
        .map(|p| {
            let (status, detail) = match &home {
                Ok(home) => match home.directory(std::path::Path::new(p.root())) {
                    Ok(_) => (
                        "available",
                        "Known cache path is readable; cleanup rechecks each file".into(),
                    ),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        ("absent", "Cache path does not exist".into())
                    }
                    Err(e) => ("blocked", e.to_string()),
                },
                Err(e) => ("blocked", e.to_string()),
            };
            Capability {
                id: p.id().into(),
                impact: crate::providers::impact(p.id()),
                path: p.root().into(),
                status: status.into(),
                detail,
            }
        })
        .collect();
    let integrations = [
        "apt-get",
        "dnf",
        "pacman",
        "journalctl",
        "flatpak",
        "snap",
        "docker",
        "podman",
        "pnpm",
        "mvn",
        "flutter",
        "dart",
    ]
    .iter()
    .map(|&id| Integration {
        id,
        detected: runner.available(id),
        cleanup_supported: false,
        reason: "Discovery only: resource ownership and safe cleanup policy not implemented",
    })
    .collect();
    Doctor {
        schema_version: SCHEMA_VERSION,
        operation: "doctor",
        platform: ctx.platform,
        providers,
        integrations,
        notes: vec![
            "No privilege escalation; only files owned by the current user are eligible",
            "Custom XDG/cache environment paths are not scanned in this release",
            "Native macOS runtime qualification is pending; platform layouts are fixture-tested in Docker",
        ],
    }
}
