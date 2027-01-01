# ADR 0005 — Separate inventory from cleanup authority

Accepted. Discovery counts regular files under HOME without opening their contents, following symlinks or crossing known device boundaries. It uses a bounded metadata walk and a separate snapshot of the existing provider scan. Report partial coverage and distinguish logical sizes from allocated blocks. Only exact matches with that snapshot can be recommended. Discovery output is never a cleanup plan.

An explicit JSON policy can narrow cache eligibility. It cannot register paths, override safety checks, authorize mutation or purge recovery data. Reapply the supplied policy to saved candidates before mutation and reject violations. CLI filters intersect the policy. Policy settings travel in a plan for review and must be supplied again when using that plan. They are advisory for callers who can omit the policy and start another scan. This is not an operating system access control mechanism.
