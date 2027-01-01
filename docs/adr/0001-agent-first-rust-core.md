# ADR 0001: Agent-first Rust core with terminal interaction

Status: Accepted

Use a Rust library with a thin Clap CLI and independent `Cleaner` providers. Core data is serialized with Serde. Stable provider IDs and a versioned JSON envelope make behavior discoverable and scriptable. JSON stdout contains one document, including errors; human prompts never contaminate JSON. No arguments enters an interactive menu only on a TTY. Noninteractive cleanup needs `--yes`; JSON cleanup also needs `--yes`. Nonzero exit status indicates incomplete or failed operations.

Platform layout is injected into the core and detected at the executable boundary. macOS and Linux are first-class layouts. Windows is rejected until its safety primitives exist. Prefer standard library and small dependencies over shell scripts or a heavyweight TUI. Tool invocation is behind a runner abstraction; initial diagnostics only discover executables and do not invoke cleanup commands.

Consequence: agent and human interfaces share planning and cleanup logic. A full-screen disk explorer and MCP server can follow later without duplicating safety policy.
