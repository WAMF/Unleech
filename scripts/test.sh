#!/bin/sh
# All application/test execution is confined to disposable containers.
set -eu
cd "$(dirname "$0")/.."
passes=${1:-1}
case "$passes" in ''|*[!0-9]*|0) echo 'Usage: ./scripts/test.sh [positive-pass-count]' >&2; exit 2;; esac
docker build --target test -t unleech-test .
i=1
while [ "$i" -le "$passes" ]; do
  echo "=== Docker test pass $i/$passes ==="
  docker run --rm --network none --read-only --cap-drop ALL \
    --security-opt no-new-privileges --pids-limit 256 --memory 4g \
    --tmpfs /tmp:rw,nosuid,nodev,exec,size=3g --user 10001:10001 unleech-test
  i=$((i + 1))
done
docker build --target demo -t unleech-demo .
output=$(docker run --rm -i --network none --read-only --cap-drop ALL \
    --security-opt no-new-privileges --pids-limit 64 --memory 768m \
    --tmpfs /tmp:rw,noexec,nosuid,nodev,size=384m --tmpfs /var/tmp:rw,noexec,nosuid,nodev,size=16m,uid=10001,gid=10001 --user 10001:10001 unleech-demo shell <<'COMMANDS'
unleech scan
unleech discover --system
exit 0
COMMANDS
)
echo "$output" | grep -F '205.0 MiB'
echo "$output" | grep -F "12.0 MiB  /var/tmp"
