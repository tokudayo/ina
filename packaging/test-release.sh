#!/bin/bash
# Exercise the real Git workflow against a disposable local remote. No signing or publishing.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/repo/packaging" "$tmp/repo/site" "$tmp/bin"
cp packaging/release.sh packaging/sparkle-public-key "$tmp/repo/packaging/"
cp Cargo.toml Cargo.lock .gitignore "$tmp/repo/"
cp site/index.html "$tmp/repo/site/"
cd "$tmp/repo"
export PATH="$tmp/bin:$PATH" GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
git init -q -b main
git config user.name 'Release test'
git config user.email 'test@example.org'
git init -q --bare "$tmp/origin"
git remote add origin "$tmp/origin"
echo 'echo "$PWD/.."' > packaging/sparkle.sh
cat > packaging/bundle.sh <<'EOF'
#!/bin/bash
set -eu
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p "$INA_DIST_DIR"
echo "$version" > "$INA_DIST_DIR/Ina-$version-arm64.dmg"
EOF
cat > "$tmp/bin/gh" <<'EOF'
#!/bin/bash
set -eu
case "$1 $2" in
  "auth status") ;;
  "release view") exit 1 ;;
  "release create") grep -q 'Fix navigation' dist/release-notes.md ;;
  "release download") cp dist/Ina-"${3#v}"-arm64.dmg dist/appcast.xml dist/SHA256SUMS "${!#}/" ;;
  *) exit 2 ;;
esac
EOF
printf '#!/bin/bash\nexit "${TEST_FAILURE:-0}"\n' > "$tmp/bin/cargo"
printf '#!/bin/bash\necho arm64\n' > "$tmp/bin/uname"
printf '#!/bin/bash\necho 4\n' > "$tmp/bin/sysctl"
printf '#!/bin/bash\ncat packaging/sparkle-public-key\n' > "$tmp/bin/generate_keys"
printf '#!/bin/bash\necho feed > "${!#}/appcast.xml"\n' > "$tmp/bin/generate_appcast"
printf '#!/bin/bash\ntest -s "${!#}"\n' > "$tmp/bin/sign_update"
chmod +x "$tmp/bin/"* packaging/bundle.sh
git add .
git commit -qm Initial
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
git tag "v$version"
git push -q origin main --tags
release=./packaging/release.sh
"$release" preview
test -f "dist/preview/Ina-$version-arm64.dmg"
"$release" | grep 'No unreleased commits'
IFS=. read -r major minor patch <<< "$version"
for action in patch minor major; do
  case "$action" in
    patch) patch=$((patch + 1)) ;;
    minor) minor=$((minor + 1)); patch=0 ;;
    major) major=$((major + 1)); minor=0; patch=0 ;;
  esac
  version="$major.$minor.$patch"
  echo "$version" >> source
  git add source
  git commit -qm 'Fix navigation'
  if "$release" "$action"; then echo 'Released unpushed work' >&2; exit 1; fi
  git push -q origin main
  if TEST_FAILURE=1 "$release" "$action"; then echo 'Released after failed tests' >&2; exit 1; fi
  test -z "$(git status --porcelain)"
  "$release" "$action"
  git show "v$version:Cargo.lock" | grep -A1 '^name = "ina"$' | grep -Fx "version = \"$version\""
  grep -F "download/v$version/Ina-$version-arm64.dmg" site/index.html > /dev/null
  test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)"
  test "$(git --git-dir="$tmp/origin" rev-parse "v$version^{}")" = "$(git rev-parse HEAD~1)"
  "$release" status | grep 'No unreleased commits'
done
