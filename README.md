# Unleech

A small Rust CLI for reviewing and removing old, known cache files on Linux and macOS. Agent-first JSON, saved cleanup plans and a simple interactive terminal menu share the same safety policy. Inspired by [Mole](https://github.com/tw93/mole); this is an independent implementation and contains no copied Mole code.

**Early development:** Linux execution is tested in Docker. macOS layouts have fixture coverage and both Darwin architectures are compile-checked; native macOS runtime qualification is pending. No release has been published yet.

## Disposable demo

From the repository root run `./scripts/demo.sh`. Choose 6 to compare disk usage across caches, media, downloads, application data, trash and build artifacts. Choose 7 to review system storage including a 12 MiB synthetic runtime in a separate disposable volume. Choose 1 to see 205 MiB, 2 to select `gradle`, then type `yes`. Scan again to see 99 MiB eligible. Choose 4 and select batch 1 to restore Gradle, or 5 to permanently purge it. Press q to discard the session. Enter at provider selection cancels. Type `all` for every eligible provider. The demo builds a Linux image using Docker and creates synthetic files in memory. Docker stores image layers locally. The running demo has no network or access to host folders.

Use `./scripts/demo.sh shell` for the [agent walkthrough](docs/AGENTS.md). See the [release review](docs/REVIEW.md) before considering real data. Validation from the original checkout is historical.

## Usage

```sh
unleech                              # terminal menu
unleech scan                         # read-only, default age 30 days
unleech scan --provider npm,pip
unleech clean --dry-run               # preview individual files
unleech clean                        # preview and type yes to confirm
unleech clean --provider cargo --yes
unleech doctor --json
```

Cleanup scans use fixed paths within `HOME`. `--min-age-days` accepts 1–36500. Custom cache locations (including XDG overrides) are not followed in this release. Sizes are logical file sizes, not guaranteed physical disk savings on compressed, sparse or snapshot-backed filesystems.

An illustrative scan:

```text
npm content cache            840.0 MiB  1250 files
pip downloads                120.0 MiB  42 files

Eligible (logical size)   960.0 MiB
```

## Discover disk usage

In the disposable demo shell, try `unleech discover --top 10`, then `unleech discover --policy review.json --json`. Discovery reads file metadata under HOME. It ranks the largest regular files by allocated blocks, groups totals by category and decision, and explains each finding. Output includes private filenames. Keep reports local and treat paths as untrusted data.

| Decision | Interpretation |
| --- | --- |
| eligible | Recognized cache file passing the default 30-day scan and any supplied policy. Review the recovery cost before cleaning. |
| excluded | A cache candidate outside the policy or its budget. |
| review | Inspect manually, for example a download, trash item or possible build artifact. Unleech cannot clean these paths. |
| protected | Keep the file. Examples include personal data, unrecognized formats, recent caches and retained recovery data. |

`--top` controls the displayed count from 1 to 1000. Totals include all visited files. Hard links count once under the first path visited. Symlinks and special files are skipped. Allocated space is an estimate on compressed, cloned, sparse and snapshot-backed volumes. Eligible bytes describe logical size. The inventory excludes space outside HOME. Unreadable or unsafe directories, other devices, non-UTF-8 paths, depth beyond 64 and the 100,000-entry traversal limit can produce partial results with exit code 1. Inventory output cannot be used as a cleanup plan.

## System storage

Run `unleech discover --system --json` inside the demo shell or choose 7. The system inventory measures fixed locations independently of the home report. It reports directory totals and maintenance guidance without listing individual system filenames. It never prompts for privileges or supplies cleanup candidates.

| Platform | Locations covered |
| --- | --- |
| Linux | Package caches and state, logs, Docker and Podman storage, Flatpak and Snap, temporary directories, /usr and /opt |
| macOS | Applications, system applications, shared caches, developer tools, logs, application support, temporary directories and common Homebrew prefixes |

The totals cover these locations only. Do not add them to home totals because roots can overlap. Each location has a 100,000-entry and 64-level budget. Symlinks and nested device changes are skipped. A partial measurement returns exit 1 and includes the first issue and skipped count. Missing locations are marked absent. Treat partial totals as lower bounds. Installed software, container volumes and logs require owner review. Never infer permission to delete from size.

## Agent workflow

For a small first review in the disposable demo shell, use the following commands.

```sh
umask 077
unleech scan --local-only --min-age-days 60 --limit 20 --json > selected.json
unleech clean --plan selected.json --dry-run --json
```

`--local-only` selects files recoverable without a network download. Go build cache entries qualify on both platforms, plus thumbnails on Linux. `--limit N` keeps the largest N eligible files by logical size after filtering. Both flags apply to fresh scans and fresh cleanup. They constrain the resulting plan, while traversal still visits the selected providers. A saved plan already fixes the selection and cannot be combined with these flags. Check exit status, issues, paths and eligible bytes before approval. A fresh cleanup may select different files.

For a separate review of package downloads, use the following workflow.

```sh
unleech scan --provider npm,pip --json > plan.json
unleech clean --plan plan.json --dry-run --json
unleech clean --plan plan.json --yes --json
```

JSON stdout is one document with `schema_version: 1`, operation and structured results/errors. `scan` includes home, platform, minimum age, provider summaries, per-file fingerprints/reasons and issues. `clean` includes the revalidated plan, paths moved out of caches, recovery batch ID, stored bytes and issues. Paths are relative to the recorded home. `doctor` lists provider IDs, availability and discovery-only integrations. Help/version retain normal CLI text. Never use prose output as a parser contract.

Exit codes: **0** complete, **1** partial/provider failure, **2** invalid request or fatal error. JSON never prompts. Real JSON cleanup requires `--yes`. Plans expire after 24 hours, cannot be combined with scan filters and are treated as untrusted input. Changes since scanning are skipped and reported. A plan is a review mechanism, not a cryptographically signed authorization token.

## Recover files or release disk space

**Clean moves files into private storage under `~/.unleech-recovery`. Disk space stays in use until you purge the batch.** Each successful cleanup prints a batch ID. Use `history` to find it again. In the demo shell, replace BATCH with that ID and choose one outcome.

```sh
unleech history
unleech undo BATCH --dry-run
unleech undo BATCH
```

To permanently free the stored space instead, review `unleech purge BATCH --dry-run` and confirm `unleech purge BATCH`. JSON callers must supply `--yes` for either mutation. There is no automatic expiration or permanent fallback. Logical file sizes can differ from actual free space.

Undo skips existing destinations and unavailable parent directories. Resolve the conflict and retry the same ID. Successfully restored files leave the batch. The 24-hour scan limit does not expire recovery. Recovery requires same-filesystem exclusive rename and locking support. See [ADR 0004](docs/adr/0004-recovery.md) for interruption and trust limits.

## Providers

| ID | Linux path | macOS path | Eligible files |
| --- | --- | --- | --- |
| npm | `.npm/_cacache` | same | SHA-512 content blobs |
| pip | `.cache/pip` | `Library/Caches/pip` | HTTP v2 hashed response bodies |
| yarn | `.cache/yarn/v6` | `Library/Caches/Yarn/v6` | Yarn classic tarballs |
| gradle | `.gradle/wrapper/dists` | same | Matching distribution ZIPs |
| cargo | `.cargo/registry/cache` | same | crates.io index archives |
| go-build | `.cache/go-build` | `Library/Caches/go-build` | Matching hex shard and 64-digit Go action or data key |
| electron | `.cache/electron` | `Library/Caches/electron` | Versioned Linux or Darwin runtime ZIP in a 64-digit hash directory |
| thumbnails | `.cache/thumbnails` | — | Hashed PNG thumbnails |
| homebrew | — | `Library/Caches/Homebrew/downloads` | Hash-prefixed tar.gz downloads |

System temp/logs, package-manager cleanup, orphaned packages, Flatpak, Snap, Docker/Podman pruning, pnpm, Maven and Flutter/Dart are deferred. `doctor` detects relevant executables without running them; detection does not imply cleanup support. No broad Maven repository, Cargo target or user-cache directory deletion is implemented.

## Safety

- Read-only scan and dry-run; real cleanup requires confirmation or explicit `--yes`.
- Only regular, current-user-owned, single-link files older than the requested cutoff within known provider paths.
- Never recursively delete directories or follow symlinks. Unknown locations, protected roots, special files and hard links are excluded.
- Descriptor-relative directory traversal and deletion resist ancestor symlink substitution. File identity, size and timestamps are checked immediately before moving into recovery.
- Failures are isolated and reported, including incomplete scans; empty directories remain. No sudo, external cleanup commands or automatic package/container pruning.
- Only purge is permanent. Stop active package installs/builds before cleanup. Age uses modification time, which does not prove a file is unused. Re-downloads may be necessary.
- Same-user hostile concurrent replacement between the final check and unlink is outside the safety guarantee; Unix offers no portable atomic conditional unlink. See [ADR 0002](docs/adr/0002-conservative-file-plans.md).

## Development and tests — Docker only

```sh
./scripts/test.sh       # build image, format check, lint, tests, release build, Darwin checks, PTY tests
./scripts/test.sh 3     # repeat full verification in fresh containers
```

**Never run `cargo test`, Unleech smoke tests or cleanup tests on a developer machine.** The host harness invokes Docker only. Source is copied into the image; test containers have no host mounts or Docker socket, no network, no capabilities, a read-only root and an ephemeral `/tmp`, running as UID 10001. Tests fail closed without the container marker. Dependency downloads and compilation happen in a build stage; test execution happens only in the hardened run stage. Rust 1.94.0 is pinned for repeatability; `Cargo.lock` is committed.

Use `./scripts/format.sh` to format copied source inside Docker and export the formatted files back to the repository. It does not mount host paths or execute tests.

## Build and installation

Docker is unnecessary for normal binary usage. For a local Linux release build without executing the application on the host:

```sh
docker build --target artifact --output type=local,dest=dist .
```

The artifact uses the Docker engine's architecture. Linux binaries will not execute on macOS. Advanced users can compile a native binary from source with `cargo build --locked --release` (compilation only; all tests must still use Docker), then install the binary into a directory on their PATH. macOS is source-build only pending native runtime qualification.

After a release exists, download the matching archive and `SHA256SUMS`, verify using `sha256sum --check --ignore-missing SHA256SUMS` (or the corresponding macOS `shasum -a 256` check), extract and install `unleech` into your PATH. No curl-to-shell installer is provided.

Push/PR CI runs the Docker harness. Tags `v*` run the same gate on Linux x86_64 and arm64, build optimized GNU binaries, package `unleech`, this README and LICENSE into `unleech-vX.Y.Z-TARGET.tar.gz`, and publish a release with SHA-256 checksums. Native macOS and musl release artifacts are deferred. Repository hosting and remote CI results must be verified after the initial push.

See [the plan](docs/PLAN.md) and [ADRs](docs/adr/) for scope and decisions.

## Explore home storage

In `./scripts/demo.sh` choose **8**. Open a numbered folder or file, use **u** for up and **n/b** for pages. **p** shows the Atlas build, **a** the old Studio settings, and **d** asks before comparing brochure copies. **q** returns to the menu.

In the disposable demo shell use `unleech explore --json` for metadata or `unleech explore --duplicates --min-bytes 1048576 --json` to opt in to content reads. Keep paths private. Index `entries` by each finding's relative path for allocated and logical size. Directory totals include descendants. Never add overlapping views or submit this report to clean. Check issues and exit status 1 for partial results.

- Project hints require a matching sibling manifest. Verify the build is reproducible and local edits are preserved.
- Possible leftovers require an app-like ID and 90 days since the newest observed file. Only exact user desktop entries on Linux or matching user app bundle names on macOS suppress hints. System installs and alternate names are unknown. Treat all application data as valuable.
- Duplicate matching defaults to 1 MiB and compares visible files below home subdirectories, excluding Library, Applications, hidden paths and shared inodes. Reading may download cloud files. The comparison budget is 10,000 pairs and 1 GiB of potential reads. Logical overlap is no guarantee of free space. No copy is designated for removal.

A physical, owned home without symlink components or group or world write access is required. Homes through symlinks or under /var are unsupported. Group-writable subdirectories (common with umask 0002) permit metadata inventory only. Cleanup skips these providers with a diagnostic. Check sharing requirements before changing any permissions. World-writable directories are skipped entirely.
