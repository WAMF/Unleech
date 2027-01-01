#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in ''|shell) ;; *) echo "Usage: ./scripts/demo.sh [shell]" >&2; exit 2;; esac
docker build --target demo -t unleech-demo .
exec docker run --rm -it --network none --read-only --cap-drop ALL \
  --security-opt no-new-privileges --pids-limit 64 --memory 768m \
  --tmpfs /tmp:rw,noexec,nosuid,nodev,size=384m --user 10001:10001 unleech-demo "$@"
