#!/bin/bash
# Local previews and stable releases from the maintainer’s Mac.
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { echo "release: $*" >&2; exit 1; }

action=${1:-status}
usage="usage: $0 [status|preview|patch|minor|major]"
[ "$#" -le 1 ] || fail "$usage"
case "$action" in
  preview) export CARGO_BUILD_JOBS=4 INA_DIST_DIR=dist/preview; exec ./packaging/bundle.sh ;;
  status|patch|minor|major) ;;
  -h|--help) echo "$usage"; exit 0 ;;
  *) fail "$usage" ;;
esac

manifest=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
last_release() {
  git describe --first-parent --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' --exclude '*-*' --exclude '*+*'
}
latest=$(last_release) || fail "fetch release tags first"
[[ "$latest" =~ ^v([0-9]+)\.([0-9]+)\.([0-9]+)$ ]] || fail "expected a stable release tag, found $latest"
major=${BASH_REMATCH[1]}
minor=${BASH_REMATCH[2]}
patch=${BASH_REMATCH[3]}
next_patch="$major.$minor.$((patch + 1))"
next_minor="$major.$((minor + 1)).0"
next_major="$((major + 1)).0.0"

# The website link commit follows each release. Omit it from the next one's notes.
changes=$(git log --reverse --no-merges --format='%s' "$latest..HEAD" -- . ':(exclude)site/**')
if [ "$action" = status ]; then
  echo "Last local release  $latest"
  echo "Manifest            $manifest"
  echo "Next versions       patch v$next_patch   minor v$next_minor   major v$next_major"
  if [ -n "$changes" ]; then
    echo "Unreleased commits"
    printf '%s\n' "$changes" | sed 's/^/  - /'
    suggested=$next_patch
    if printf '%s\n' "$changes" | grep -Ei '^(feat(\([^)]*\))?:|add |introduce |support |implement )' >/dev/null; then
      suggested=$next_minor
    fi
    echo "Suggested from commit titles  v$suggested"
  else
    echo "No unreleased commits outside the website."
  fi
  git status --short --branch
  exit 0
fi

case "$action" in
  patch) version=$next_patch ;;
  minor) version=$next_minor ;;
  major) version=$next_major ;;
esac
tag="v$version"
name="Ina-$version-arm64.dmg"
release_url="https://github.com/tokudayo/ina/releases"
[ "$(uname -m)" = arm64 ] || fail "build on an Apple silicon Mac"
[ -z "$(git status --porcelain)" ] || fail "commit or stash your changes first"
[ "$(git branch --show-current)" = main ] || fail "release from main"
[ "v$manifest" = "$latest" ] || fail "Cargo.toml must match $latest before an automatic bump"
[ -n "$changes" ] || fail "no unreleased commits outside the website"
command -v gh >/dev/null || fail "install the GitHub CLI (gh) and sign in"
gh auth status --active --hostname github.com
git fetch --quiet origin main --tags
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || fail "main must match origin/main: push or pull first"
[ "$(last_release)" = "$latest" ] || fail "release tags changed; check status again"
if git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then fail "$tag already exists"; fi
if gh release view "$tag" >/dev/null 2>&1; then fail "a release named $tag already exists"; fi

sparkle=$(bash packaging/sparkle.sh)
account=dev.ina.Ina
public_key=$("$sparkle/bin/generate_keys" --account "$account" -p) \
  || fail "import the Ina Sparkle signing key into this Mac's login Keychain"
[ "$public_key" = "$(cat packaging/sparkle-public-key)" ] \
  || fail "the Keychain signing key does not match Ina's published public key"

base=$(git rev-parse HEAD)
work=$(mktemp -d)
cleanup() {
  # Roll back only our own temporary edits if tests or packaging failed.
  for file in Cargo.toml Cargo.lock; do
    if [ -f "$work/$file" ] && cmp -s "$work/$file" "$file" && git diff --cached --quiet -- "$file"; then
      git restore --worktree -- "$file"
    fi
  done
  rm -rf -- "$work"
}
trap cleanup EXIT

# Prepare the static fallback links now, but publish them only after verification.
site=site/index.html
sed -E "s|$release_url/download/v[0-9.]+/Ina-[0-9.]+-arm64.dmg|$release_url/download/$tag/$name|g" "$site" > "$work/index.html"
grep -q 'data-dmg href=' "$work/index.html" || fail "missing website download links"
if grep 'data-dmg href=' "$work/index.html" | grep -Fv "href=\"$release_url/download/$tag/$name\"" >/dev/null; then
  fail "unexpected website download link"
fi

mkdir -p dist
{
  echo "## Changes since $latest"
  echo
  printf '%s\n' "$changes" | sed 's/^/- /'
  echo
  echo "On first launch, open Ina once, then choose Open Anyway in System Settings → Privacy & Security."
} > dist/release-notes.md

echo "Preparing $latest → $tag"
for file in Cargo.toml Cargo.lock; do
  awk -v old="$manifest" -v new="$version" '
    /^\[/ { ina = 0 }
    /^name = "ina"$/ { ina = 1 }
    ina && $0 == "version = \"" old "\"" { $0 = "version = \"" new "\""; n++ }
    { print }
    END { if (n != 1) exit 1 }
  ' "$file" > "$work/$file" || fail "expected one Ina version in $file"
  cp "$work/$file" "$file"
done

# A release is deliberate, so it uses every core, unlike the four-job limit for everyday builds.
jobs=$(sysctl -n hw.ncpu)
cargo test --locked --workspace -j "$jobs"
CARGO_BUILD_JOBS=$jobs INA_DIST_DIR=dist ./packaging/bundle.sh
[ -f "dist/$name" ] || fail "the build did not make dist/$name"

mkdir "$work/feed" "$work/check"
cp "dist/$name" "$work/feed/$name"
"$sparkle/bin/generate_appcast" --account "$account" --maximum-deltas 0 \
  --download-url-prefix "$release_url/download/$tag/" --link "$release_url/tag/$tag" \
  -o "$work/feed/appcast.xml" "$work/feed"
"$sparkle/bin/sign_update" --account "$account" --verify "$work/feed/appcast.xml"
cp "$work/feed/appcast.xml" dist/appcast.xml

(cd dist && shasum -a 256 "$name" appcast.xml > SHA256SUMS)
sum=$(awk 'NR == 1 { print $1; exit }' dist/SHA256SUMS)

for file in Cargo.toml Cargo.lock; do
  cmp -s "$work/$file" "$file" || fail "$file changed during the build"
done
[ "$(git rev-parse HEAD)" = "$base" ] && [ "$(git branch --show-current)" = main ] || fail "HEAD changed during the build"
[ -z "$(git status --porcelain -- . ':(exclude)Cargo.toml' ':(exclude)Cargo.lock')" ] || fail "working tree changed during the build"
git commit -m "Release Ina $version" -- Cargo.toml Cargo.lock
rm "$work/Cargo.toml" "$work/Cargo.lock"

# The tag names the commit and the image built from it. It is signed if git is set to sign tags.
git tag -a "$tag" -m "Ina $version" -m "SHA-256 $sum  $name"
git push --atomic origin main "refs/tags/$tag" \
  || fail "local release commit and tag retained; retry git push --atomic origin main refs/tags/$tag before publishing the files in dist/"

gh release create "$tag" "dist/$name" dist/appcast.xml dist/SHA256SUMS --verify-tag --latest --title "Ina $version" --notes-file dist/release-notes.md \
  || fail "$tag is pushed but the release was not made; finish with: gh release create $tag dist/$name dist/appcast.xml dist/SHA256SUMS --verify-tag --latest --title 'Ina $version' --notes-file dist/release-notes.md"

# What anyone downloads must match what was built here.
gh release download "$tag" --pattern "$name" --pattern appcast.xml --pattern SHA256SUMS --dir "$work/check"
(cd "$work/check" && shasum -a 256 -c SHA256SUMS) || fail "the published files do not match their checksums"
cmp -s "$work/check/SHA256SUMS" dist/SHA256SUMS || fail "the published checksums are not the ones built here"
echo "Released $tag: $name, SHA-256 $sum"

git diff --quiet HEAD -- "$site" || fail "website changed during release; update links manually"
cp "$work/index.html" "$site"
git commit -m "Link macOS download buttons to the $version DMG" -- "$site"
git push origin main
