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
# The folder can live in a shared temporary directory: build there only in a real folder of ours
# that nobody else can write to, made only for us when it is new.
while [ "$dir" != / ] && [ "${dir%/}" != "$dir" ]; do dir=${dir%/}; done
mine() {
  [ ! -L "$dir" ] && [ -d "$dir" ] && [ -O "$dir" ] || return 1
  command -v find >/dev/null 2>&1 || return 0
  [ -z "$(find "$dir" -prune \( -perm -020 -o -perm -002 \) -print)" ]
}
if [ -L "$dir" ]; then echo "gdd: $dir is a link; set GDD_TARGET_DIR to a folder of your own" >&2; exit 1; fi
(umask 077 && mkdir -p "$dir")
if ! mine; then
  echo "gdd: $dir is not a folder of yours alone; set GDD_TARGET_DIR to a folder of your own" >&2
  exit 1
fi
cd "$here"
if [ "${1:-}" = "test" ]; then
  exec cargo test --manifest-path "$here/Cargo.toml" --target-dir "$dir"
fi
cargo build --locked --release --manifest-path "$here/Cargo.toml" --target-dir "$dir"
echo "$dir/release/gdd"
