#!/bin/sh
# Usage: sh engine/install.sh PROJECT [VERSION]
set -eu

fail() { printf 'gdd: %s\n' "$*" >&2; exit 1; }
here=$(CDPATH='' cd -- "$(dirname "$0")" && pwd -P)
[ "$#" -ge 1 ] && [ "$#" -le 2 ] || fail 'run sh engine/install.sh PROJECT [VERSION].'
project=$(CDPATH='' cd -- "$1" && pwd -P) || fail 'give the path to an existing project directory.'
version=${2:-$(awk '
  NR == 1 && $0 == "---" { front = 1; next }
  /^---$/ { exit }
  front && /^[[:space:]]*version:[[:space:]]*/ {
    sub(/^[[:space:]]*version:[[:space:]]*/, "")
    gsub(/["\047]/, "", $1)
    print $1
    exit
  }
' "$here/../skills/gdd/SKILL.md")}
version=${version#v}
printf '%s\n' "$version" | LC_ALL=C grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+([-+][A-Za-z0-9.+-]+)?$' ||
  fail 'give a release version such as 0.24.0 or use the installer next to the GDD skills.'

platform=$(uname -s)/$(uname -m)
case "$platform" in
  Darwin/arm64|Darwin/aarch64) asset=gdd-darwin-arm64 ;;
  Darwin/x86_64) asset=gdd-darwin-x86_64 ;;
  Linux/aarch64|Linux/arm64) asset=gdd-linux-arm64 ;;
  Linux/x86_64) asset=gdd-linux-x86_64 ;;
  *) asset= ;;
esac
url=${GDD_RELEASE_URL:-https://github.com/MarsGotta/gdd/releases/download/v$version}
url=${url%/}

fetch() {
  if command -v curl >/dev/null 2>&1; then
    curl -fgLsS --connect-timeout 10 --max-time 120 -o "$2" -- "$1"
  else
    case "$1" in
      file:///*) cp "${1#file://}" "$2" ;;
      *) wget -q --timeout=20 --tries=1 -O "$2" -- "$1" ;;
    esac
  fi
}

check_version() {
  reported=$("$1" --version 2>/dev/null) && [ "$reported" = "gdd $version" ]
}

fetch_layer() {
  reason="no release binary for $platform"
  [ -n "$asset" ] || return 1
  case "$url" in
    file:///*) ;;
    *)
      reason='install curl or wget to download the release'
      command -v curl >/dev/null 2>&1 || command -v wget >/dev/null 2>&1 || return 1 ;;
  esac
  reason='install sha256sum or shasum to check the release'
  command -v sha256sum >/dev/null 2>&1 || command -v shasum >/dev/null 2>&1 || return 1
  reason="could not download $asset and SHA256SUMS for v$version"
  fetch "$url/$asset" "$stage/gdd" && fetch "$url/SHA256SUMS" "$stage/SHA256SUMS" || return 1

  reason="checksum missing or mismatched for $asset in v$version"
  expected=$(LC_ALL=C awk -v asset="$asset" '$2 == asset || $2 == "*" asset { print tolower($1) }' "$stage/SHA256SUMS")
  if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum < "$stage/gdd") || return 1
  else
    actual=$(shasum -a 256 < "$stage/gdd") || return 1
  fi
  [ "$expected" = "${actual%% *}" ] || return 1

  reason="the release binary did not identify itself as gdd $version"
  chmod 755 "$stage/gdd" && check_version "$stage/gdd"
}

[ ! -L "$project/.gdd" ] && [ ! -d "$project/.gdd/gdd" ] && [ ! -L "$project/.gitignore" ] ||
  fail 'use a project-local .gdd directory, gdd file and .gitignore.'
mkdir -p "$project/.gdd"
stage=$(mktemp -d "$project/.gdd/install.XXXXXXXX")
trap 'rm -rf "$stage"' 0
trap 'exit 1' HUP INT TERM

if ! fetch_layer 2>/dev/null; then
  if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
    fail "$reason. Install Rust 1.89 or later with Cargo to build from source."
  fi
  printf 'gdd: %s. Building from source with Rust.\n' "$reason" >&2
  build_output=$(GDD_TARGET_DIR="$stage/target" sh "$here/build.sh" 2>/dev/null) || fail 'the build failed. Run engine/build.sh with Rust 1.89 or later and access to its dependencies.'
  built=$(printf '%s\n' "$build_output" | tail -n 1)
  cp "$built" "$stage/gdd"
  chmod 755 "$stage/gdd"
  check_version "$stage/gdd" || fail "the source does not build gdd $version. Use the plugin for v$version."
fi

ignore=$project/.gitignore
if ! grep -Fxq '.gdd/' "$ignore" 2>/dev/null; then
  if [ -s "$ignore" ] && [ -n "$(tail -c 1 "$ignore")" ]; then
    printf '\n' >> "$ignore"
  fi
  printf '.gdd/\n' >> "$ignore"
fi
mv -f "$stage/gdd" "$project/.gdd/gdd"
check_version "$project/.gdd/gdd" || fail "the installed binary did not identify itself as gdd $version."
printf '%s\n' "$project/.gdd/gdd"
