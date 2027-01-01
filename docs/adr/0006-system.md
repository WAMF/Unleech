# ADR 0006 — System inventory and cache impact

Accepted. Opt-in system discovery inventories fixed, platform-specific storage locations outside HOME. Keep this separate from cleanup and recovery. No arbitrary roots, privileged helpers or tool execution. Read directory metadata with no-follow descriptors, deduplicate regular files, skip nested device changes and bound traversal per root. Report absent and partial locations explicitly. Treat installed applications, containers, logs and package-manager state as owner-managed. Only providers with constrained user cache layouts can enter a plan.

Report operational costs for every cache provider. Risk describes expected disruption under normal use. Purge permanently loses recovery copies. A user who needs offline installs or reproducible builds should keep the archives.
