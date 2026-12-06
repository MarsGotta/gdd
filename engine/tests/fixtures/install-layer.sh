#!/bin/sh
set -eu
sandbox=$(mktemp -d)
sandbox=$(cd "$sandbox" && pwd -P)

trap 'rm -rf "$sandbox"' EXIT
mkdir "$sandbox/release" "$sandbox/my project" "$sandbox/tools"
release=$sandbox/release
project=$sandbox/my\ project

# Isolate Rust's availability from the machine running the test.
for tool in awk cat chmod cp grep mkdir mktemp mv rm sed sh tail; do
  ln -s "$(command -v "$tool")" "$sandbox/tools/$tool"
done
if command -v curl >/dev/null; then
  ln -s "$(command -v curl)" "$sandbox/tools/curl"
fi
if command -v sha256sum >/dev/null; then
  ln -s "$(command -v sha256sum)" "$sandbox/tools/sha256sum"
  checksum() { sha256sum "$@"; }
else
  ln -s "$(command -v shasum)" "$sandbox/tools/shasum"
  ln -s "$(command -v perl)" "$sandbox/tools/perl"
  ln -s "$(command -v env)" "$sandbox/tools/env"
  checksum() { shasum -a 256 "$@"; }
fi
ln -s "$(command -v dirname)" "$sandbox/tools/dirname"
cat > "$sandbox/tools/uname" <<'UNAME'
#!/bin/sh
case "$1" in
  -s) printf '%s\n' "${TEST_OS:-Linux}" ;;
  -m) printf '%s\n' "${TEST_ARCH:-aarch64}" ;;
esac
UNAME
chmod +x "$sandbox/tools/uname"
export GDD_RELEASE_URL="file://$release"
install() { PATH="$sandbox/tools" sh engine/install.sh "$project" "$@" >"$sandbox/out" 2>"$sandbox/err"; }

version=$(sed -n 's/^  version: "\([^"]*\)"$/\1/p' skills/gdd/SKILL.md)
asset=gdd-linux-arm64
printf '#!/bin/sh\nprintf "gdd %s\\n"\n' "$version" > "$release/$asset"
(cd "$release" && checksum "$asset" > SHA256SUMS)
printf 'existing-rule' > "$project/.gitignore"
install || { cat "$sandbox/err" >&2; exit 1; }
test "$(cat "$sandbox/out")" = "$project/.gdd/gdd"
test "$("$project/.gdd/gdd" --version)" = "gdd $version"
test "$(cat "$project/.gitignore")" = "$(printf 'existing-rule\n.gdd/')"
install "$version"
test "$(grep -cxF '.gdd/' "$project/.gitignore")" -eq 1

# A fixture with executable text must never run when its checksum fails.
printf '#!/bin/sh\ntouch "%s"\n' "$sandbox/ran-unchecked" > "$release/$asset"
if install; then exit 1; fi
grep -q 'checksum' "$sandbox/err"
grep -q 'Rust 1.89' "$sandbox/err"
test ! -e "$sandbox/ran-unchecked"
test "$("$project/.gdd/gdd" --version)" = "gdd $version"

# A valid checksum is insufficient if the candidate's version check fails.
printf '#!/bin/sh\nprintf "gdd %s\\n"\nexit 1\n' "$version" > "$release/$asset"
(cd "$release" && checksum "$asset" > SHA256SUMS)
if install; then exit 1; fi
grep -q 'did not identify itself' "$sandbox/err"
test "$("$project/.gdd/gdd" --version)" = "gdd $version"

# An unsupported machine uses the source build when cargo and rustc are available.
cat > "$sandbox/tools/cargo" <<'CARGO'
#!/bin/sh
while [ "$1" != --target-dir ]; do shift; done
mkdir -p "$2/release"
printf '#!/bin/sh\nprintf "gdd %s\\n"\n' "$TEST_VERSION" > "$2/release/gdd"
CARGO
printf '#!/bin/sh\nexit 0\n' > "$sandbox/tools/rustc"
chmod +x "$sandbox/tools/cargo" "$sandbox/tools/rustc"
TEST_ARCH=unsupported TEST_VERSION="$version" GDD_TARGET_DIR="$sandbox/build" install
printf '%s\n' "$(cat "$sandbox/err")" | grep -q 'no release binary.*Building'
test -f "$sandbox/build/release/gdd"

# A version argument also selects a different release, including a local mirror without curl.
if [ -L "$sandbox/tools/curl" ]; then
  unlink "$sandbox/tools/curl"
fi
asset=gdd-darwin-x86_64
printf '#!/bin/sh\nprintf "gdd 9.8.7\\n"\n' > "$release/$asset"
(cd "$release" && checksum "$asset" > SHA256SUMS)
TEST_OS=Darwin TEST_ARCH=x86_64 install v9.8.7
test "$("$project/.gdd/gdd" --version)" = 'gdd 9.8.7'
