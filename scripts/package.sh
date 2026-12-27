#!/bin/zsh
# Makes Yunfan.app with the `yunfan` command and the browser extension in it, signed for this Mac.
# Usage: scripts/package.sh [FOLDER]   (target/package without one)
set -e
root=${0:A:h:h}
out=${1:-$root/target/package}
rm -rf "$out/Yunfan.app"
# Rust and C name their source files in what they build: not by the folders of who builds it.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
export CFLAGS="-ffile-prefix-map=$HOME=/build" CXXFLAGS="-ffile-prefix-map=$HOME=/build"
cargo build --release --manifest-path "$root/cli/Cargo.toml"
# nsh would take the newest of all crates the first time. Those that were tested are kept beside the app, and
# what a new version of nsh needs is put back there.
made=$root/app/.nsh/rust-describe
mkdir -p "$made"
cp "$root/app/nsh-rust.lock" "$made/Cargo.lock"
(cd "$root/app" && nsh package . --target macos --sign - --out "$out")
cp "$made/Cargo.lock" "$root/app/nsh-rust.lock"
# Its archive for updates lacks what comes into the app below. `release.sh` makes the one to publish.
rm -f "$out"/Yunfan-*.tar.gz(N)
app="$out/Yunfan.app"
mkdir -p "$app/Contents/Helpers"
cp "$root/target/release/yunfan" "$app/Contents/Helpers/yunfan"
rsync -a --exclude "*.test.js" --exclude package.json "$root/extension/" "$app/Contents/Resources/extension/"
cp "$root/LICENSE" "$app/Contents/Resources/LICENSE"
"$root/scripts/notices.py" "$app/Contents/Resources/THIRD-PARTY-LICENSES.txt"
# What is inside is signed before the app, whose own signature the copy broke.
codesign --force --sign - "$app/Contents/Helpers/yunfan"
codesign --force --sign - --preserve-metadata=entitlements,flags,identifier "$app"
codesign --verify --deep --strict "$app"
echo "$app"
