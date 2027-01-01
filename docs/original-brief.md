# Unleech

Rust-based Linux CLI for finding and removing unnecessary files, caches, packages, logs, and other system “leeches” that consume disk space or resources.

## Goal

Build a small, fast, safe Linux-first cleanup tool inspired by Mole, with a portable architecture so macOS and Windows support can be added later.

Primary executable:

```bash
unleech
```

## Requirements

### Language

* Rust stable
* Single binary
* Minimal runtime dependencies
* Fast startup
* Low memory usage

### Initial Commands

```bash
unleech scan
unleech clean
unleech clean --dry-run
unleech doctor
unleech --version
```

`scan`

* Detect reclaimable disk space
* Group results by category
* Do not modify the system

`clean`

* Remove safe detected items
* Show what will be removed before deletion
* Require confirmation unless `--yes`
* Support `--dry-run`

`doctor`

* Show supported cleanup integrations
* Show which tools/package managers are detected
* Report permission problems or unsupported environment features

## Linux v1 Cleanup Sources

Support detection and cleanup of:

* `/tmp`
* user cache directories
* system logs / old journal entries
* APT cache
* DNF cache
* Pacman cache
* orphaned packages where safely supported
* Flatpak unused data
* Snap old revisions where safe
* Docker unused images/build cache
* Podman unused images/build cache
* npm cache
* pnpm cache
* Yarn cache
* Cargo build/cache data
* pip cache
* Gradle cache
* Maven cache
* Flutter/Dart build artifacts

Each cleanup source should be implemented independently.

## Architecture

Use a cleanup provider abstraction.

Example conceptual interface:

```rust
trait Cleaner {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;

    fn available(&self) -> bool;
    fn scan(&self) -> Result<ScanResult>;
    fn clean(&self, options: &CleanOptions) -> Result<CleanResult>;
}
```

Each provider should:

* detect whether it applies
* calculate reclaimable bytes
* return the files/resources it intends to remove
* explain why they are safe to remove
* perform cleanup only when explicitly requested

Example modules:

```text
src/
  main.rs
  cli.rs
  cleaner.rs
  scan.rs
  clean.rs

  cleaners/
    apt.rs
    dnf.rs
    pacman.rs
    systemd.rs
    temp.rs
    docker.rs
    podman.rs
    npm.rs
    cargo.rs
    flutter.rs
```

Platform-specific code should sit behind:

```text
src/platform/linux/
```

Avoid putting Linux-specific behaviour directly into the core command layer.

## Safety

Cleanup must be conservative.

Rules:

* never delete unknown files
* never recursively delete arbitrary user-supplied paths
* resolve and validate paths before deletion
* protect `/`, `/home`, `$HOME`, `/etc`, `/usr`, `/var` and other major system roots
* do not follow unsafe symlink chains
* dry-run must use exactly the same detection logic as real cleanup
* privileged operations must be clearly identified
* do not automatically invoke `sudo`
* failed cleanup of one provider must not abort all others

Every deletion should originate from a known cleaner/provider.

## Output

Default output should be compact.

Example:

```text
Unleech scan

APT cache          1.8 GB
Docker             7.4 GB
Cargo builds       3.2 GB
npm cache          840 MB
Logs               620 MB

Reclaimable       13.9 GB
```

Cleanup:

```text
Cleaning...

✓ APT cache         1.8 GB
✓ Cargo builds      3.2 GB
✓ npm cache       840 MB

Reclaimed           5.8 GB
```

Support:

```bash
--json
```

for automation and agent usage.

## Error Handling

Use structured Rust errors.

CLI errors should:

* be concise
* identify the provider
* include an actionable reason
* continue processing other independent providers where possible

## Tests

Include:

### Unit tests

* byte-size formatting
* path safety checks
* provider detection
* scan result aggregation
* command parsing

### Integration tests

Use temporary directories and mocked command execution.

Cleanup tests must never modify the host machine.

Provide an abstraction around external process execution so tools such as:

```text
apt
docker
journalctl
flatpak
```

can be mocked.

## Repository

```text
unleech/
  Cargo.toml
  Cargo.lock
  README.md
  LICENSE
  Dockerfile

  src/
  tests/

  .github/
    workflows/
      ci.yml
      release.yml
```

## CI

GitHub Actions must run on every push and pull request.

CI should run:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo build --release
```

Test at minimum on:

* Ubuntu latest
* current stable Rust

Optionally include MSRV once an MSRV is formally chosen.

## Release Build

Produce optimized release binaries using:

```bash
cargo build --release
```

Configure release profile:

```toml
[profile.release]
opt-level = 3
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

Initial Linux release targets:

```text
x86_64-unknown-linux-gnu
aarch64-unknown-linux-gnu
```

Prefer adding musl builds where dependencies permit:

```text
x86_64-unknown-linux-musl
aarch64-unknown-linux-musl
```

## Release CI

On tags matching:

```text
v*
```

GitHub Actions should:

1. run the full test suite
2. build release binaries
3. create `.tar.gz` archives
4. generate SHA-256 checksums
5. create a GitHub Release
6. upload binaries and checksums

Artifact naming:

```text
unleech-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
unleech-v0.1.0-aarch64-unknown-linux-gnu.tar.gz
SHA256SUMS
```

The archive should contain:

```text
unleech
README.md
LICENSE
```

## Docker

Include a Dockerfile primarily for reproducible CI/integration testing.

It should:

* use a Rust build stage
* build the release binary
* allow integration tests to run in a controlled Linux environment

Do not require Docker for normal Unleech usage.

## README

Include:

* what Unleech does
* safety philosophy
* installation
* example scan
* example cleanup
* supported cleaners
* development instructions
* release build instructions

Example installation after releases exist:

```bash
curl ...
```

Do not add an install script until release artifacts and checksum verification are implemented.

## Definition of Done

The initial version is complete when:

* `unleech scan` works on Linux
* `unleech clean --dry-run` works
* at least 5 useful cleanup providers are implemented
* cleanup is protected by path safety checks
* JSON output works
* unit and integration tests pass
* GitHub CI is green
* tagged releases automatically produce Linux binaries
* release artifacts include checksums
* README documents installation and usage
