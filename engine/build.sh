#!/bin/sh
# Builds the layer outside the repository and prints where the binary is; `sh build.sh test` runs
# its tests there too.
# Cargo hard-links what it builds, and a plugin's files can't have two names: with a target/ folder
# in here, the eval harness refuses every case of the plugin.
set -eu
here="$(CDPATH='' cd -- "$(dirname "$0")" && pwd -P)"
dir="${GDD_TARGET_DIR:-${TMPDIR:-/tmp}/gdd-engine-target-$(id -u)}"
case "$dir" in
  /*) ;;
  *) dir="$(pwd -P)/$dir" ;;
esac
# The default folder lives in a shared temporary directory: build there only if it is ours alone.
if [ -z "${GDD_TARGET_DIR:-}" ]; then
  if [ -L "$dir" ]; then echo "gdd: $dir is a link; set GDD_TARGET_DIR to a folder of your own" >&2; exit 1; fi
  (umask 077 && mkdir -p "$dir")
  owner=$(ls -ldn "$dir" | awk '{print $3}')
  writable=$(ls -ld "$dir" | cut -c6,9)
  if [ "$owner" != "$(id -u)" ] || [ "$writable" != "--" ]; then
    echo "gdd: $dir belongs to someone else or others can write to it; set GDD_TARGET_DIR to a folder of your own" >&2
    exit 1
  fi
fi
cd "$here"
if [ "${1:-}" = "test" ]; then
  exec cargo test --manifest-path "$here/Cargo.toml" --target-dir "$dir"
fi
cargo build --locked --release --manifest-path "$here/Cargo.toml" --target-dir "$dir"
echo "$dir/release/gdd"
