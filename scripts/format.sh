#!/bin/sh
# Formats a copied source tree inside Docker, then exports only source/test files.
set -eu
cd "$(dirname "$0")/.."
output=$(mktemp -d)
trap 'rm -rf "$output"' EXIT
docker build --target formatted --output "type=local,dest=$output" .
cp -R "$output/src/." src/
cp -R "$output/tests/." tests/
