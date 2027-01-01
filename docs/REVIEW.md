# Release readiness review

The historical preview used the available Git index objects for the library, CLI definitions, diagnostics, platform constants and Dockerfile. The entry point, Unix filesystem layer, platform selector, provider rules and integration tests were rebuilt from the prior task record because their source and Git objects were offline. The original checkout remains untouched. See [the integration record](RECONCILIATION.md) for what could be verified against the original index. Prior validation results describe the original build only.

| Priority | Finding | Action or release condition |
|---|---|---|
| High | Old arbitrary files and partial Yarn package trees were eligible. | Restrict paths to recognizable archives, hashes and thumbnail formats. Preserve unknown files. Classification relies on names and ownership, so stop active installs and confirm offline requirements. |
| High | Opening every leaf during traversal could open special devices. Public deletion primitives bypassed provider checks. | Use descriptor-relative rustix stat without following symlinks. Keep deletion internal, reject root, foreign owners, shared writable directories and device changes below home. |
| High | A process can replace a name between verification and rename or purge. | Residual race. Use only on trusted, quiescent user caches. Same-device bind mounts and ACLs need additional review. |
| High | Saved summaries and reasons are untrusted. Stale candidates inflated dry-run totals. | Recompute summaries and recovery advice, report eligible counts separately. A modified plan can still choose other eligible files. Keep reviewed plans private and authorize only the selected subset. |
| Medium | Large plans can exceed the parser limit. | Global 100,000 entry budget, checked sums and 64 MiB input cap. Narrow large scans by provider and age. Benchmark deep trees before shipping. |
| Medium | An agent could round 64-bit file identifiers when rewriting JSON. | Use a lossless parser. Python integers work. Revalidate the subset and stop on issues. |
| Medium | Reported file length can exceed disk savings. | Scan includes allocated bytes and modification age. Snapshots, clones and compression still affect actual free space. |
| Medium | The old menu exited after one action and accepted empty provider selection for all. | Loop, explicitly select all, preview individual paths, require typed confirmation. Large previews still need pagination. |
| Medium | Docker copied the entire repository into builds. | Allowlist source and build inputs. Demo uses tmpfs, no network at runtime, no capabilities, no mounts from host and a non-root UID. Docker image layers persist locally. |
| Release | CI and tagged workflows target Linux. | Verify remote jobs, runner availability, archived binaries and checksums from a restored Git checkout. Embed version changes before tagging. Native Darwin I/O remains unqualified. |

## Feature scope

Six cleaners per platform. The current version prioritizes downloadable artifacts and regenerated previews. Doctor checks readable paths and executable presence. It cannot certify deletability, cache health, unused packages or daemon state. No system cleanup, uninstall, general disk explorer, Docker prune, log rotation or automatic policies. Custom roots are unsupported. Block unattended rollout until the release conditions above are addressed.
