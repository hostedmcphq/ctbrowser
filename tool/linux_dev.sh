#!/usr/bin/env bash
# Runs a command in the Linux build box (tool/docker/linux-dev.Dockerfile) with this repo at /repo.
#   tool/linux_dev.sh bash -c 'cd rust && cargo test --test content_rules'
# Cargo's registry and the build output live in Docker volumes (ct-cargo, ct-target), so the
# container never writes Linux build files into the Mac's rust/target.
# It gets CT_DOCKER_CPUS cores (2 by default) and as many cargo jobs, so the Mac stays usable.
set -euo pipefail
cd "$(dirname "$0")/.."
cpus="${CT_DOCKER_CPUS:-2}"
docker build -q -t ct-linux-dev -f tool/docker/linux-dev.Dockerfile tool/docker >/dev/null
exec docker run --rm --cpus "$cpus" -v "$PWD:/repo" -v ct-cargo:/root/.cargo/registry \
  -v ct-target:/target -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS="$cpus" -w /repo \
  ct-linux-dev "$@"
