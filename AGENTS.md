# Repository instructions

- Read docs/PLAN.md and accepted ADRs before changing architecture.
- Never run tests or execute Unleech on the host. Use `./scripts/test.sh` only. All fixtures, mocks and cleanup execution stay inside Docker without host bind mounts or socket access.
- Keep scan and dry-run read-only. New cleanup providers need narrowly scoped ownership rules and adversarial fixture coverage.
- Never automatically invoke sudo or shell cleanup commands. Treat saved plans as untrusted input.
- Report native macOS runtime coverage honestly: Linux fixture tests are not native macOS tests.
