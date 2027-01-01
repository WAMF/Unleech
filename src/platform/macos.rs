pub const PIP: &str = "Library/Caches/pip";
pub const YARN: &str = "Library/Caches/Yarn/v6";
pub const EXTRA: (&str, &str, &str) = (
    "homebrew",
    "Homebrew downloads",
    "Library/Caches/Homebrew/downloads",
);

pub const CACHES: &str = "Library/Caches";
pub const TRASH: &str = ".Trash";
pub const SUPPORT: &str = "Library/Application Support";

pub const GO: &str = "Library/Caches/go-build";
pub const ELECTRON: &str = "Library/Caches/electron";
pub const SYSTEM: &[(&str, &str)] = &[
    ("Applications", "applications"),
    ("Library/Caches", "package_caches"),
    ("Library/Logs", "logs"),
    ("Library/Developer", "developer"),
    ("Library/Application Support", "application_data"),
    ("private/var/log", "logs"),
    ("private/var/tmp", "temporary"),
    ("private/tmp", "temporary"),
    ("opt/homebrew", "package_state"),
    ("usr/local", "installed_system"),
    ("System/Applications", "installed_system"),
];
