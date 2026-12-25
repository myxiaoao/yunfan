#!/bin/zsh
# Makes Yunfan.app with the `yunfan` command and the browser extension in it, signed for this Mac.
# Usage: scripts/package.sh [FOLDER]   (target/package without one)
set -e
root=${0:A:h:h}
out=${1:-$root/target/package}
rm -rf "$out/Yunfan.app"
cargo build --release --manifest-path "$root/cli/Cargo.toml"
(cd "$root/app" && nsh package . --target macos --sign - --out "$out")
app="$out/Yunfan.app"
mkdir -p "$app/Contents/Helpers"
cp "$root/target/release/yunfan" "$app/Contents/Helpers/yunfan"
rsync -a --exclude "*.test.js" --exclude package.json "$root/extension/" "$app/Contents/Resources/extension/"
# What is inside is signed before the app, whose own signature the copy broke.
codesign --force --sign - "$app/Contents/Helpers/yunfan"
codesign --force --sign - --preserve-metadata=entitlements,flags,identifier "$app"
codesign --verify --deep --strict "$app"
echo "$app"
