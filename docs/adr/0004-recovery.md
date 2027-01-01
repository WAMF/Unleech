# ADR 0004 — Recoverable cleanup

Accepted. Supersedes permanent clean in ADR 0002. Move reviewed files into a private, same-filesystem directory under HOME. Persist the plan before the first move. Exclusive rename prevents overwriting a destination. Unsupported filesystems fail closed. Keep recovery until explicit undo or permanent purge by batch ID. Retained data consumes space.

Use directory descriptors, an exclusive per-batch lock, validated paths and numeric payload names. Revalidate provider policy, identity, size and mtime before restore or purge. Rename changes ctime. Missing payloads are skipped to allow retries after partial execution. Restoration requires existing safe parent directories. The plan's 24-hour limit applies when cleaning, never when recovering. An interrupted operation can leave empty metadata or an incomplete batch. This is local recovery, not a backup or protection against a malicious same-user process.

Device numbers may change after a remount. During undo and purge compare the payload device against the current locked batch directory. Continue checking inode, length and modification time. A live clean still checks the entire original fingerprint.
