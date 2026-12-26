#!/bin/sh
# Builds the npm package into pkg/: the release wasm, its wasm-bindgen glue, types, package.json, the README and the licences.
# Needs the toolchain in rust-toolchain.toml and wasm-bindgen-cli matching Cargo.lock on PATH.
# Before the first release an app uses it with `cd pkg && bun link`.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"

# The npm package and the crates are released together: one version.
cargo_version=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"$/\1/p;}' Cargo.toml)
dep_version=$(sed -n 's/^ledgermill = {.*version = "\([^"]*\)".*}$/\1/p' crates/ledgermill-wasm/Cargo.toml)
npm_version=$(sed -n 's/^ *"version": "\([^"]*\)".*$/\1/p' crates/ledgermill-wasm/package.json)
if [ -z "$cargo_version" ] || [ "$cargo_version" != "$npm_version" ]; then
  echo "build.sh: Cargo workspace version '$cargo_version' differs from package.json version '$npm_version'" >&2
  exit 1
fi
if [ "$cargo_version" != "$dep_version" ]; then
  echo "build.sh: Cargo workspace version '$cargo_version' differs from ledgermill-wasm dependency version '$dep_version'" >&2
  exit 1
fi

lock_wbg=$(awk '/^name = "wasm-bindgen"$/{getline; if (sub(/^version = "/, "") && sub(/"$/, "")) { print; exit }}' Cargo.lock)
cli_wbg=$(wasm-bindgen --version | awk '{print $2}')
if [ -n "$lock_wbg" ] && [ "$lock_wbg" != "$cli_wbg" ]; then
  echo "build.sh: wasm-bindgen CLI '$cli_wbg' differs from Cargo.lock '$lock_wbg'" >&2
  exit 1
fi

rm -rf pkg
# trim-paths keeps local paths out of the wasm. It is set for this command only, not in Cargo.toml or for a
# whole CI workflow: Cargo 1.88, our rust-version, refuses it in both forms.
CARGO_PROFILE_RELEASE_TRIM_PATHS=object \
cargo build --release --target wasm32-unknown-unknown -p ledgermill-wasm --locked
wasm-bindgen --target web --out-dir pkg target/wasm32-unknown-unknown/release/ledgermill_wasm.wasm

# The package is published from a local build, so no path of this machine may be in the wasm. The check runs
# before package.json is copied, so that an interrupted one leaves a pkg/ that npm refuses to publish.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
# Its folders of sources, not all of it: with trim-paths the wasm names /cargo/registry/<hash>/.
for path in /Users/ /home/ "$(pwd -P)/" "${cargo_home%/}/registry/src/" "${cargo_home%/}/git/checkouts/"; do
  # grep exits 1 only when it read the file and found nothing: a missing grep or wasm fails too.
  status=0
  LC_ALL=C grep -qF -e "$path" pkg/ledgermill_wasm_bg.wasm || status=$?
  if [ "$status" -ne 1 ]; then
    rm -rf pkg
    if [ "$status" -eq 0 ]; then
      echo "build.sh: the wasm holds a path of this machine ('$path')" >&2
    else
      echo "build.sh: could not search the wasm for '$path' (grep exit $status)" >&2
    fi
    exit 1
  fi
done

cp crates/ledgermill-wasm/package.json pkg/package.json
cp crates/ledgermill-wasm/types.d.ts pkg/types.d.ts
cp README.md LICENSE-APACHE LICENSE-MIT pkg/
