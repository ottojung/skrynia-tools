#!/usr/bin/env bash
# Build and qualify the grant service on the pinned generic kernel, without
# relying on hosted CI. Usage:
#   qualify-grant-service.sh KERNEL_CHECKOUT [--build-only] [SUITE...]
# Suites: units http workers cli replication concurrency admin images. Default: all.
# `admin` needs Chromium (CHROMIUM_BIN); `images` needs a container engine.
set -euo pipefail
tools="$(cd "$(dirname "$0")/.." && pwd)"
kernel="$(realpath "${1:?kernel checkout}")"
shift
build_only=
if [ "${1:-}" = --build-only ]; then build_only=1; shift; fi
[ $# -gt 0 ] || set -- units http workers cli replication concurrency admin images
cd "$tools"
kernel_ref=a701a6250b9791e6cf2fa0b9df72551b09fe1426
test "$(git -C "$kernel" rev-parse HEAD)" = "$kernel_ref"
grep -F "rev = \"$kernel_ref\"" grant-service/database-guest/Cargo.toml >/dev/null
export CARGO_INCREMENTAL=0
# Separate manifests own their lockfiles. Keep the output paths explicit.
unset CARGO_TARGET_DIR
grant=grant-service
wasm=target/wasm32-unknown-unknown/release
export SKRYNIA_KERNEL_BIN="$kernel/target/release/skrynia-server"
export SKRYNIA_P0_WASM="$tools/$wasm/skrynia_program0.wasm"
export SKRYNIA_GRANT_GUEST_WASM="$tools/$grant/database-guest/$wasm/skrynia_grant_database_guest.wasm"
export SKRYNIA_DATABASE_GUEST_WASM="$SKRYNIA_GRANT_GUEST_WASM"
export SKRYNIA_GRANT_PROVIDER_BIN="$tools/$grant/database-host/target/release/skrynia-grant-database-host"
export SKRYNIA_GRANT_CLI="$tools/target/release/skrynia-grant-cli"
engine="${CONTAINER_ENGINE:-docker}"
kernel_image="skrynia-kernel-qualification:$kernel_ref"
provider_image="skrynia-grant-qualification:$(git rev-parse HEAD)"
crates=(model wire push database database-sender database-host)
args=(--host "$SKRYNIA_GRANT_PROVIDER_BIN" --kernel "$SKRYNIA_KERNEL_BIN" --p0 "$SKRYNIA_P0_WASM" --guest "$SKRYNIA_GRANT_GUEST_WASM")

build() {
  cargo build --locked --release --manifest-path "$kernel/Cargo.toml" -p libskrynia --bin skrynia-server
  cargo build --locked --release --target wasm32-unknown-unknown -p skrynia-program0
  cargo build --locked --release -p grant-cli
  cargo build --locked --release --manifest-path $grant/database-host/Cargo.toml
  cargo build --locked --release --target wasm32-unknown-unknown --manifest-path $grant/database-guest/Cargo.toml
  local suite crate
  for suite in "$@"; do
    case "$suite" in
      units)
        for crate in "${crates[@]}"; do
          cargo test --locked --all-targets --no-run --manifest-path "$grant/$crate/Cargo.toml"
        done
        ;;
      replication) cargo test --locked --all-targets --no-run --manifest-path $grant/replication/Cargo.toml ;;
      concurrency) cargo test --locked --no-run --manifest-path $grant/database-guest/Cargo.toml --test concurrency ;;
      images)
        "$engine" build --build-arg SKRYNIA_COMMIT="$kernel_ref" -t "$kernel_image" "$kernel"
        "$engine" build -f $grant/database-host/Dockerfile -t "$provider_image" "$tools"
        ;;
      http | workers | cli | admin) ;;
      *)
        echo "unknown suite $suite" >&2
        exit 2
        ;;
    esac
  done
}

qualify() {
  local name="$1"
  shift
  python3 "$grant/database-host/tests/qualify_$name.py" "${args[@]}" "$@"
}

units() {
  local crate
  for crate in "${crates[@]}"; do
    (cd "$grant/$crate" && cargo fmt --all -- --check && cargo test --locked --all-targets)
  done
  node --test $grant/client/client.test.mjs
  node scripts/test-grant-client-dts-parity.mjs
  node scripts/test-grant-client-protocol-ops.mjs
  node scripts/test-frame-codec-properties.mjs
}

http() { qualify http; qualify staging_retry; qualify streaming; qualify backup; }
workers() { qualify workers; }
cli() { qualify cli --cli "$SKRYNIA_GRANT_CLI"; }

replication() {
  (cd $grant/replication && cargo fmt --all -- --check && cargo test --locked --all-targets)
  qualify replication
}

concurrency() { cargo test --locked --manifest-path $grant/database-guest/Cargo.toml --test concurrency; }

admin() {
  export CHROME_BIN="${CHROMIUM_BIN:?set Chromium binary}"
  test -x "$CHROME_BIN"
  node tests/web-admin-v3/management/grant_real_chromium.mjs
}

images() {
  local image
  for image in "$kernel_image" "$provider_image"; do
    test "$("$engine" image inspect --format '{{.Config.User}}' "$image")" = "1000:1000"
  done
  # The image and the actual processes must use the production numeric
  # identity. Namespace root owns/chowns only the disposable fixture trees,
  # never the repository, host artifacts, or production storage.
  local fixture=(python3 $grant/database-host/tests/qualify_containers.py "${args[@]}"
    --engine "$engine" --kernel-image "$kernel_image" --provider-image "$provider_image"
    --user 1000:1000)
  if [ "$(id -u):$(id -g)" = "1000:1000" ]; then
    "${fixture[@]}"
  elif [ "$engine" = podman ]; then
    podman unshare "${fixture[@]}" --map-fixture-owner
  elif [ "$(id -u)" = 0 ]; then
    "${fixture[@]}" --map-fixture-owner
  else
    sudo -n "${fixture[@]}" --map-fixture-owner
  fi
}

build "$@"
[ -z "$build_only" ] || exit 0
for suite in "$@"; do
  SECONDS=0
  "$suite"
  echo "PASS suite $suite in ${SECONDS}s"
done
