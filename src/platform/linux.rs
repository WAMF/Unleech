pub const PIP: &str = ".cache/pip";
pub const YARN: &str = ".cache/yarn/v6";
pub const EXTRA: (&str, &str, &str) = ("thumbnails", "Desktop thumbnails", ".cache/thumbnails");

pub const CACHES: &str = ".cache";
pub const TRASH: &str = ".local/share/Trash";
pub const SUPPORT: &str = ".local/share";

pub const GO: &str = ".cache/go-build";
pub const ELECTRON: &str = ".cache/electron";
pub const SYSTEM: &[(&str, &str)] = &[
    ("var/cache", "package_caches"),
    ("var/log", "logs"),
    ("var/lib/docker", "containers"),
    ("var/lib/containers", "containers"),
    ("var/lib/flatpak", "applications"),
    ("var/lib/snapd", "applications"),
    ("var/tmp", "temporary"),
    ("tmp", "temporary"),
    ("opt", "applications"),
    ("usr", "installed_system"),
    ("var/lib/apt", "package_state"),
    ("var/lib/dpkg", "package_state"),
    ("var/lib/rpm", "package_state"),
    ("var/lib/pacman", "package_state"),
];
