#!/bin/zsh
# Makes what a release needs: the zip of the app, its checksum, and the cask that names both.
# It publishes nothing. Usage: scripts/release.sh
set -e
root=${0:A:h:h}
version=$(plutil -extract version raw "$root/app/nsh.json")
out=$root/target/release-$version
zip=$out/Yunfan-$version-arm64.zip
cask=$root/Casks/yunfan.rb

# The app tells its version by the crates, and the system by nsh.json.
grep -q "^version = \"$version\"" "$root/Cargo.toml" || { echo "Cargo.toml has another version than $version"; exit 1; }
grep -q "^## \[$version\]" "$root/CHANGELOG.md" || { echo "CHANGELOG.md says nothing about $version"; exit 1; }
"$root/scripts/package.sh"
mkdir -p "$out"
rm -f "$zip"
# Keeps the signature, which other tools may lose.
ditto -c -k --keepParent "$root/target/package/Yunfan.app" "$zip"
sha=$(shasum -a 256 "$zip" | cut -d' ' -f1)
echo "$sha  ${zip:t}" > "$zip.sha256"
sed -i '' -e "s/^  version \".*\"/  version \"$version\"/" -e "s/^  sha256 \".*\"/  sha256 \"$sha\"/" "$cask"
echo "$zip"
echo "sha256 $sha, written to Casks/yunfan.rb"
echo "Next: docs/release.md"
