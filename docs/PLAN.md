# Unleech implementation plan

Status: accepted, 2026-09-10. User's macOS + Linux and Docker-only testing requirements supersede the original Linux-first brief.

## Product contract

One Rust binary for humans and agents. `scan` is read-only; `clean --dry-run` uses the same plan builder as cleanup; `clean` previews and requires confirmation or `--yes`; `doctor` reports capabilities. No arguments opens a terminal menu. Versioned JSON includes individual candidates, reasons, provider failures and byte totals. A JSON scan can be saved and supplied to cleanup for revalidation.

## Ordered delivery

1. Commit this plan and accepted ADRs before implementation.
2. Scaffold Rust library/CLI, platform layouts and a Docker-only development harness.
3. Implement independent known-cache providers: npm, pip, Yarn classic, Gradle wrapper distributions, Cargo downloaded archives, Linux thumbnails, macOS Homebrew downloads. Never classify an arbitrary cache directory as safe. Broader sources in the original brief remain explicitly deferred.
4. Implement age-based file scanning, no-follow traversal, bounded traversal, structured failures, plan validation and file-at-a-time deletion. Never recursively delete directories, invoke sudo, prune containers or run package-manager mutations.
5. Add agent JSON, saved-plan cleanup, interactive selection, compact text and integration diagnostics.
6. Run a Docker harness loop: format/lint, unit tests, CLI integration tests, adversarial filesystem tests, release build; fix and rerun until successful. Tests operate on synthetic homes, without host mounts or Docker sockets. Add repeated test runs to expose state leakage.
7. Add Docker CI and tagged Linux release packaging with checksums; compile-check macOS targets in Docker. Document native macOS runtime validation as pending because Linux containers cannot run Darwin binaries.
8. Record actual validation evidence and commit implementation. GitHub CI/release execution is only verifiable after a configured remote and push.

## Acceptance evidence

- At least five working providers; Linux and macOS layouts covered by fixture tests.
- `scan`, `clean --dry-run`, confirmed cleanup, stale-plan rejection, JSON, terminal confirmation and `doctor` covered.
- No cleanup tests or application executions on developer host; harness runs networkless, unprivileged, with read-only root and container tmpfs.
- Regression cases: symlink roots/intermediates/leaves, changed files, forged plans, protected paths, recent files, unsupported files, hard links, provider errors and partial results.
- `cargo fmt --check`, strict Clippy, tests, optimized build pass in Docker.

## Deferred scope

System temp/logs/journal, APT/DNF/Pacman caches and orphaned packages, Flatpak, Snap, Docker/Podman pruning, pnpm store, Maven local repository, Cargo project targets and Flutter builds require provider-specific ownership/liveness contracts. They must not be approximated by deleting broad directories. Native macOS release/runtime qualification and Windows support are follow-up work.

## Implementation status

The planning/ADR commit is `b232119`. The initial implementation, Docker harness and CI/release definitions are complete. See [VALIDATION.md](VALIDATION.md) for executed checks and explicit remaining qualification gaps. Remote CI/release verification awaits a configured Git remote; native macOS runtime testing awaits an isolated macOS environment consistent with the user's testing policy.
