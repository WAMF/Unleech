# Preview verification

The preview's ./scripts/test.sh completed successfully in Linux arm64 Docker. The gate passed formatting, strict Clippy, three Rust unit tests, one macOS layout and mocked discovery test, optimized compilation, Intel and ARM Darwin compile checks and a Python end-to-end suite. The suite exercised a pseudo-terminal, age filtering, plan validation, changed files, symlink substitution, partial results and repeat cleanup. The packaged demo shell independently returned 181.0 MiB. Its interactive shell emitted a job-control notice under non-TTY automation.

The original 18-test record in VALIDATION.md does not apply to this reconstructed preview. The current build has no native Darwin or x86_64 runtime result. The preview workflows are dormant while nested under the original repository. Review and reconcile the offline originals before merging.
