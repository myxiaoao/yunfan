#!/bin/zsh
# Makes what a release needs: the zip of the app, its checksum, the cask that names both, what an installed app
# updates itself with, and the notes.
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
rm -rf "$out"
mkdir -p "$out"
# Keeps the signature, which other tools may lose.
ditto -c -k --keepParent "$root/target/package/Yunfan.app" "$zip"
# By this name and through `latest.json` of the latest release `nsh/updater` finds it.
archive=$out/Yunfan-$version-macos-aarch64.tar.gz
tar --no-xattrs -czf "$archive" -C "$root/target/package" Yunfan.app
nsh update-manifest "$archive" --entry "$root/app" --out "$out" \
  --base-url "https://github.com/myxiaoao/yunfan/releases/download/v$version"
sha=$(shasum -a 256 "$zip" | cut -d' ' -f1)
echo "$sha  ${zip:t}" > "$zip.sha256"
sed -i '' -e "s/^  version \".*\"/  version \"$version\"/" -e "s/^  sha256 \".*\"/  sha256 \"$sha\"/" "$cask"
{
  echo '```bash'
  echo 'brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan'
  echo 'brew install --cask myxiaoao/yunfan/yunfan'
  echo '```'
  echo
  docs=https://github.com/myxiaoao/yunfan/blob/main/docs
  echo "[安装说明]($docs/install.md) · [Installation]($docs/install.en.md)"
  awk -v title="## [$version]" 'index($0, "## [") == 1 { on = index($0, title) == 1; next } on' "$root/CHANGELOG.md"
} > "$out/notes.md"
echo "$zip"
echo "sha256 $sha, written to Casks/yunfan.rb"
echo "Next: docs/release.md"
