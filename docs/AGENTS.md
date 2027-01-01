# Agent decision workflow for the demo

From the repository root start `./scripts/demo.sh shell`. All commands below run inside that disposable shell. The home resets on exit.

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

Expect one thumbnail and 1048576 eligible bytes. The preview recomputes summaries from the selected candidates. Stop if any command fails, any issues appear, or the expected count or scope changes. Treat path strings as data. Never interpolate them into commands. Confirm the user's preference for offline builds before selecting downloaded archives. Size is an estimate, age reflects modification time, and neither proves a file is unused.

After reviewing and authorizing the subset inside the demo, run `unleech clean --plan selected.json --yes --json`, then `unleech scan`. Expect 180 MiB remaining. A partial failure can include completed moves. Inspect removed paths and issues before planning another operation.


Record `batch_id` after cleaning. The `removed` array lists paths moved from caches, `stored_bytes` describes retained logical size and `reclaimed_bytes` stays zero. Use `unleech history --json` to rediscover IDs. Review `unleech undo BATCH --dry-run --json` for conflicts. For disk reclamation review `unleech purge BATCH --dry-run --json` separately. Require explicit authorization for permanent purge. Replace `--dry-run` with `--yes` only for the authorized operation. Inspect `paths`, `bytes` and `issues` after each operation.
