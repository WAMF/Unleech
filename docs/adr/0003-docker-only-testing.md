# ADR 0003: Docker is the only test execution environment

Status: Accepted

All unit, integration, CLI and destructive regression tests execute in Docker. The host script only builds images and starts containers. Copy source into images; never bind-mount a developer home, project, host root or Docker socket into a test container. Run tests as an unprivileged UID with no capabilities, no network, no-new-privileges, a read-only root filesystem and an ephemeral writable tmpfs. Build dependencies in an earlier network-enabled image stage, without executing tests there.

The harness supports a repeat count and stops on any failed pass. CI uses this same harness. Test entry points fail closed outside the harness container. macOS path/provider behavior runs against synthetic fixtures on Linux; Darwin compilation is checked in Docker. Linux Docker cannot validate macOS kernel/runtime semantics, so native runtime validation remains an explicit release qualification gap. Never work around this by running tests on a developer Mac or a native CI runner.

Consequence: Docker is a development dependency, not a runtime requirement. Linux release artifacts are produced after the container test gate. Native macOS release packaging is deferred until isolated macOS runtime validation is arranged.
