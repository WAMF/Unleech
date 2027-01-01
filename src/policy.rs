use crate::{
    Candidate, Error, Plan, Result, now,
    platform::Platform,
    providers::{Cleaner, registry},
};
use serde::{Deserialize, Serialize};
use std::{io::Read, os::unix::fs::OpenOptionsExt, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub schema_version: u32,
    pub providers: Vec<String>,
    pub min_age_days: u32,
    pub allow_downloads: bool,
    pub max_files: usize,
    pub max_bytes: u64,
}

impl Policy {
    pub fn read(path: &Path) -> Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > 65536 {
            return Err(Error::Invalid(
                "policy must be a regular file up to 64 KiB".into(),
            ));
        }
        let mut bytes = Vec::new();
        file.take(65537).read_to_end(&mut bytes)?;
        if bytes.len() > 65536 {
            return Err(Error::Invalid("policy too large".into()));
        }
        let policy: Self = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Invalid(format!("invalid policy: {e}")))?;
        policy.check()?;
        Ok(policy)
    }
    pub fn check(&self) -> Result<()> {
        if self.schema_version != 1
            || !(1..=36500).contains(&self.min_age_days)
            || self.max_files > crate::MAX_FILES
        {
            return Err(Error::Invalid(
                "invalid policy version, minimum age or file limit".into(),
            ));
        }
        let known = [Platform::Linux, Platform::Macos]
            .into_iter()
            .flat_map(registry)
            .collect::<Vec<_>>();
        for id in &self.providers {
            if !known.iter().any(|p| p.id() == id) {
                return Err(Error::Invalid(format!("unknown policy provider {id:?}")));
            }
        }
        Ok(())
    }
    pub fn exclusion(&self, c: &Candidate, at: i64) -> Option<&'static str> {
        if !self.providers.contains(&c.provider) {
            Some("Provider excluded by policy")
        } else if !self.allow_downloads && crate::recovery(&c.provider) != "local_regeneration" {
            Some("Policy excludes downloads")
        } else if c.fingerprint.modified_seconds > at - i64::from(self.min_age_days) * 86400 {
            Some("Younger than the policy minimum age")
        } else {
            None
        }
    }
    pub fn verify(&self, plan: &Plan) -> Result<()> {
        self.check()?;
        if plan.candidates.len() > self.max_files || plan.total_bytes > self.max_bytes {
            return Err(Error::Invalid("plan exceeds policy budget".into()));
        }
        let at = now();
        for c in &plan.candidates {
            if let Some(reason) = self.exclusion(c, at) {
                return Err(Error::Invalid(format!("{}: {reason}", c.provider)));
            }
        }
        Ok(())
    }
}
