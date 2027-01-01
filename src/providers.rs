use crate::platform::{Platform, linux, macos};
use std::path::Path;
pub trait Cleaner {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn root(&self) -> &str;
    fn accepts(&self, path: &Path) -> bool;
    fn reason(&self) -> &str;
}
pub struct Cache(pub &'static str, pub &'static str, pub &'static str);
fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit())
}
impl Cleaner for Cache {
    fn id(&self) -> &str {
        self.0
    }
    fn name(&self) -> &str {
        self.1
    }
    fn root(&self) -> &str {
        self.2
    }
    fn reason(&self) -> &str {
        match self.0 {
            "thumbnails" => "Desktop preview. Regenerates locally when browsing images.",
            "gradle" => "Gradle distribution ZIP. A fresh setup may need a large network download.",
            "cargo" => "Registry archive. Offline Rust builds may need this crate.",
            "npm" => {
                "Content-addressed npm download. Offline installation may fail until refetched."
            }
            "pip" => "HTTP response body. pip may need network access for the next install.",
            "homebrew" => {
                "Homebrew download. Future installs may need to download the package again."
            }
            _ => "Yarn classic package tarball. Offline installs may need this archive.",
        }
    }
    fn accepts(&self, path: &Path) -> bool {
        let Some(s) = path.strip_prefix(self.root()).ok().and_then(Path::to_str) else {
            return false;
        };
        let parts: Vec<_> = s.split('/').collect();
        match (self.0, parts.as_slice()) {
            ("npm", ["content-v2", "sha512", a, b, c]) => hex(a, 2) && hex(b, 2) && hex(c, 124),
            ("pip", ["http-v2", a, b, c, d, e, file]) => {
                file.strip_suffix(".body").is_some_and(|h| {
                    hex(h, 56)
                        && [a, b, c, d, e].iter().all(|v| hex(v, 1))
                        && h.starts_with(&format!("{a}{b}{c}{d}{e}"))
                })
            }
            (
                "yarn",
                [pkg, "node_modules", _, ".yarn-tarball.tgz"]
                | [pkg, "node_modules", _, _, ".yarn-tarball.tgz"],
            ) => pkg.starts_with("npm-"),
            ("gradle", [dist, _, file]) => {
                dist.starts_with("gradle-")
                    && (dist.ends_with("-bin") || dist.ends_with("-all"))
                    && file.strip_suffix(".zip") == Some(*dist)
            }
            ("cargo", [index, file]) => {
                index.starts_with("index.crates.io-")
                    && file.ends_with(".crate")
                    && file.contains('-')
            }
            ("thumbnails", ["normal" | "large" | "x-large" | "xx-large", file]) => {
                file.strip_suffix(".png").is_some_and(|h| hex(h, 32))
            }
            ("homebrew", [file]) => file
                .split_once("--")
                .is_some_and(|(hash, name)| hex(hash, 64) && name.ends_with(".tar.gz")),
            _ => false,
        }
    }
}
pub fn registry(platform: Platform) -> Vec<Cache> {
    let (pip, yarn, (id, name, path)) = match platform {
        Platform::Linux => (linux::PIP, linux::YARN, linux::EXTRA),
        Platform::Macos => (macos::PIP, macos::YARN, macos::EXTRA),
    };
    vec![
        Cache("npm", "npm content cache", ".npm/_cacache"),
        Cache("pip", "pip downloads", pip),
        Cache("yarn", "Yarn classic archives", yarn),
        Cache("gradle", "Gradle wrapper archives", ".gradle/wrapper/dists"),
        Cache("cargo", "Cargo registry archives", ".cargo/registry/cache"),
        Cache(id, name, path),
    ]
}
