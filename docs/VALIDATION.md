# Validation record — 2026-09-10

## Completed

`./scripts/test.sh 2` exited 0 using Docker Desktop's Linux arm64 engine. Each pass used a fresh container with UID 10001, no network, no host mounts/socket, no capabilities, no-new-privileges, a read-only root and disposable tmpfs.

`DOCKER_DEFAULT_PLATFORM=linux/amd64 ./scripts/test.sh` also exited 0 under Docker Desktop x86_64 emulation, completing the same full gate including all 18 tests and PTY scenarios. This establishes Linux runtime coverage on both initial release architectures; the x86_64 run was emulated, not native hardware.

Each pass completed:

- Rust format check.
- Clippy across all targets/features with warnings denied.
- 3 unit tests, 3 CLI integration tests and 12 filesystem/provider regression tests (18 total, zero failures).
- Optimized release build.
- `cargo check` for `x86_64-apple-darwin` and `aarch64-apple-darwin`.
- Python PTY tests exercising menu selection, provider selection, cancellation, explicit cleanup confirmation and quitting.

Regression coverage includes both platform layouts and all seven provider IDs, aggregation, repeat cleanup, scan/dry-run preservation, stale files, forged/expired/foreign plans, suffix restrictions, duplicate candidates, protected roots, symlink homes/roots/intermediates/leaves, ancestor substitution after scan, hard links, FIFOs, unreadable providers, mocked tool detection and traversal limits.

The first harness attempt stopped at formatting. Source was formatted inside Docker; the subsequent two complete passes were clean. No Unleech executable or test was run on the developer host.

## Qualification limits

- Darwin targets were compile-checked, not linked or executed. Linux fixture tests validate platform layouts, not macOS kernel behavior. Native macOS runtime qualification remains pending.
- No Git remote is configured. GitHub CI and release workflows are present but have not run remotely; no release has been published.
- Broad system/package/container cleanup is intentionally deferred as described in the plan and README.
- The threat model excludes a malicious same-UID process racing the final file-name check and unlink. This is documented in ADR 0002; the tests do not establish an atomic conditional deletion guarantee.
