# ADR 0002: Conservative, revalidated file plans

Status: Accepted

Only regular files under fixed provider-owned paths inside the current user's home are candidates. Default minimum age is 30 days. Known cache locations are regenerable, but cleanup can require re-downloading and must be reviewed. Never scan arbitrary supplied roots or recursively remove directories. Skip symlinks, multi-link files, special files, recent files and other-owned files. Cargo archives additionally require `.crate` suffix. Bounded traversal reports incompleteness rather than silently claiming a full scan.

Store provider, relative path, size, device/inode and nanosecond modification/change times in the plan. Validate saved plans as untrusted input: schema, home/platform, known providers, relative normal components, provider containment, age, duplicate candidates, file type and metadata. Recheck before every deletion. Walk from `/` using directory descriptors and `openat(O_NOFOLLOW)`; use parent-relative `unlinkat` so a swapped ancestor cannot redirect deletion outside the opened directory. Use no shell and never sudo. Errors are isolated to providers/files and reported with partial totals.

Consequence: this intentionally leaves empty directories and may skip legitimate caches. It does not claim protection against a malicious process of the same UID racing the final name between metadata check and unlink, or against concurrently active applications. Review/age filters and exact metadata reduce ordinary stale-plan risk; atomic conditional unlink is unavailable on these platforms. Stronger isolation from same-user adversaries would need a different execution model. The tool is not a security boundary against that threat.
