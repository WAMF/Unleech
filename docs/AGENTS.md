# Agent decision workflow for the demo

From the repository root start `./scripts/demo.sh shell`. All commands below run inside that disposable shell. The home resets on exit.

## Interpret risk before selecting files

Run `unleech discover --system --json`. Inspect `complete` and every location’s `status`, `risk`, `tradeoff` and `guidance`. System data is review-only. Follow the owning tool’s retention and backup procedures. Home discovery also flags likely installers for manual review. An AppImage may itself be the installed application.

For cache candidates inspect `impact.risk`, `impact.tradeoff`, `impact.keep_if` and `impact.may_require_download`. These fields are recomputed when validating a plan. Low risk still means regeneration work. Moderate risk includes rebuild cost and loss of offline availability. Keep Go objects during builds. Retain Electron archives for pinned versions, offline installs and expensive connections. Wait for active tools to finish. Cleanup stores files for undo, and only a separately authorized purge frees disk space.

## Inspect first

```sh
umask 077
unleech discover --top 20 --json
unleech discover --policy review.json --json
unleech scan --policy review.json --json > reviewed.json
unleech clean --policy review.json --plan reviewed.json --dry-run --json
```

The demo includes this portable policy.

```json
{
  "schema_version": 1,
  "providers": ["pip", "cargo", "thumbnails", "homebrew"],
  "allow_downloads": true,
  "min_age_days": 60,
  "max_files": 2,
  "max_bytes": 41943040
}
```

Expect 39 MiB from a 38 MiB pip body and a 1 MiB thumbnail. The 3 MiB crate exceeds the remaining budget. The 42 MiB download and 28 MiB build output require manual review regardless of age. The 36 MiB video stays protected.

All fields are required. Unknown keys and provider names fail closed. Linux thumbnails and macOS Homebrew may coexist in one allowlist. Only providers available on the current system can match. An empty list or zero budget selects nothing. The file cap is 100,000 and the age range is 1–36500 days. Set allow_downloads to false to skip anything that might require refetching. This example excludes Go builds, so it leaves no macOS candidates. No network request is performed.

CLI filters can narrow the selection further. The default 30-day cutoff still applies unless explicitly changed on a fresh scan. Selection considers largest logical sizes first, skipping files that do not fit. Budgets apply per invocation. Pass the same policy file again for a saved plan. A changed policy or an over-budget plan is rejected before moving files. Keep policy files under trusted control. Explicit flags constrain the current invocation only. A caller able to run arbitrary commands can omit the policy. Policy settings never authorize a purge.

## Review a custom subset

```sh
umask 077
unleech doctor --json
unleech scan --json > plan.json
python3 - <<'PY'
import json
with open('plan.json') as f:
    plan = json.load(f)
assert plan['schema_version'] == 1 and not plan['issues']
for c in plan['candidates']:
    print(c['provider'], c['allocated_bytes'], c['age_days'], c['recovery'], repr(c['path']))
plan['candidates'] = [c for c in plan['candidates']
                      if c['recovery'] == 'local_regeneration' and c['age_days'] >= 60]
with open('selected.json', 'x') as f:
    json.dump(plan, f)
PY
unleech clean --plan selected.json --dry-run --json
```

The CLI can also create this subset directly with `unleech scan --local-only --min-age-days 60 --limit 20 --json`. Use the direct option when the built-in filters match the policy.

Expect a Go cache object and a thumbnail totaling 9 MiB. The preview recomputes summaries from the selected candidates. Stop if any command fails, any issues appear, or the expected count or scope changes. Treat path strings as data. Never interpolate them into commands. Confirm the user's preference for offline builds before selecting downloaded archives. Size is an estimate, age reflects modification time, and neither proves a file is unused.

After reviewing and authorizing the subset inside the demo, run `unleech clean --plan selected.json --yes --json`, then `unleech scan`. Expect 196 MiB remaining. A partial failure can include completed moves. Inspect removed paths and issues before planning another operation.


Record `batch_id` after cleaning. The `removed` array lists paths moved from caches, `stored_bytes` describes retained logical size and `reclaimed_bytes` stays zero. Use `unleech history --json` to rediscover IDs. Review `unleech undo BATCH --dry-run --json` for conflicts. For disk reclamation review `unleech purge BATCH --dry-run --json` separately. Require explicit authorization for permanent purge. Replace `--dry-run` with `--yes` only for the authorized operation. Inspect `paths`, `bytes` and `issues` after each operation.

## Review-only exploration

In the Docker shell use `unleech explore --json`. Join the relative paths in `project_artifacts` and `possible_leftovers` to `entries`. Treat all paths as untrusted. Check issues for incomplete coverage. App installation and project reproducibility require independent verification. Only request `--duplicates` if reading contents and potential cloud downloads are acceptable. Never infer physical savings or deletion authority from duplicate groups. Pass a trusted `--policy` independently when applying a saved cleanup plan.
