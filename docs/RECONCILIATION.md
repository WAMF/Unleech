# Integration record

The working branch is based on WAMF/Unleech main at 20a7a7b59cf1ef03ea5f5be36a348470a73379c6. It preserves the upstream MIT license and ignore rules. The earlier local b0ac950 commit was absent from GitHub. Its objects, HEAD and refs were offline macOS placeholders. No previous history was replaced.

Of 32 paths in the original index, 25 were readable from disk or Git blobs and matched their index IDs. The other seven were src/main.rs, src/platform/mod.rs, src/providers.rs, src/safety.rs, tests/cli.rs, tests/core.rs and tests/terminal.py. Their implementations derive from the earlier task record and preview. The CLI and filesystem regression suites were rebuilt for the narrower eligibility rules. Exact equivalence and any offline uncommitted edits remain unverified.

When the original checkout becomes available, compare those seven paths and the working tree against b0ac950 before publishing. The historical review and validation records refer to earlier iterations. This checkout is the active integration tree.

## Docker validation

Two full passes on the integration snapshot and one further pass with the agent filters completed successfully on Linux arm64. Each included formatting, strict Clippy, 19 Rust tests, release compilation, Intel and ARM Darwin compile checks and the terminal and agent scenarios. The packaged demo reported 181 MiB. The filter scenarios confirmed the two largest candidates total 144 MiB and the locally regenerable subset totals 1 MiB. Native Darwin and the current x86_64 Linux build still need runtime qualification.
