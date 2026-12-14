#!/bin/bash
# Builds dist/Ina.app and dist/Ina-<version>-<arch>.dmg, for dragging to Applications.
# Signed ad hoc: no Apple account, so macOS asks before it first opens on another Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m)
sparkle=$(bash packaging/sparkle.sh)
public_key=$(cat packaging/sparkle-public-key)
cargo build --release --locked

dist=${INA_DIST_DIR:-dist}
mkdir -p "$dist"
work=$(mktemp -d "$dist/.build.XXXXXX")
trap 'rm -r -- "$work"' EXIT
app="$work/Ina.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/ina "$app/Contents/MacOS/ina"
cp assets/file-icons/LICENSE "$app/Contents/Resources/Material-Icon-Theme-LICENSE.txt"
cp assets/Ina.icns "$app/Contents/Resources/Ina.icns"
cp crates/ghostty/LICENSE "$app/Contents/Resources/OpenCode-LICENSE.txt"
# The shell command, `ina .`; install.sh or Settings links it onto the PATH.
cp packaging/ina "$app/Contents/Resources/ina"
mkdir "$app/Contents/Frameworks"
framework="$app/Contents/Frameworks/Sparkle.framework"
ditto "$sparkle/Sparkle.framework" "$framework"
cp "$sparkle/LICENSE" "$app/Contents/Resources/Sparkle-LICENSE.txt"
codesign --verify --deep --strict "$framework"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Ina</string>
  <key>CFBundleDisplayName</key><string>Ina</string>
  <key>CFBundleIdentifier</key><string>dev.ina.Ina</string>
  <key>CFBundleExecutable</key><string>ina</string>
  <key>CFBundleIconFile</key><string>Ina</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>SUFeedURL</key><string>https://github.com/tokudayo/ina/releases/latest/download/appcast.xml</string>
  <key>SUPublicEDKey</key><string>$public_key</string>
  <key>SUVerifyUpdateBeforeExtraction</key><true/>
  <key>SURequireSignedFeed</key><true/>
  <key>SUEnableAutomaticChecks</key><false/>
  <key>SUAllowsAutomaticUpdates</key><false/>
  <key>CFBundleDocumentTypes</key><array><dict>
    <key>CFBundleTypeName</key><string>Folder</string>
    <key>CFBundleTypeRole</key><string>Viewer</string>
    <key>LSHandlerRank</key><string>Alternate</string>
    <key>LSItemContentTypes</key><array><string>public.folder</string></array>
  </dict><dict>
    <key>CFBundleTypeName</key><string>Text</string>
    <key>CFBundleTypeRole</key><string>Editor</string>
    <key>LSHandlerRank</key><string>Alternate</string>
    <key>LSItemContentTypes</key><array><string>public.text</string></array>
  </dict></array>
</dict></plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"
codesign --force --sign - --identifier dev.ina.Ina "$app"
codesign --verify --deep --strict "$app"

# Ina beside Applications, large, and nothing else in the window. Finder keeps that layout in
# .DS_Store, made once by laying out a mounted image in Finder and copying its file here.
mkdir "$work/dmg"
ditto "$app" "$work/dmg/Ina.app"
ln -s /Applications "$work/dmg/Applications"
cp packaging/dmg.DS_Store "$work/dmg/.DS_Store"
dmg="$dist/Ina-$version-$arch.dmg"
hdiutil create -quiet -volname Ina -srcfolder "$work/dmg" -fs HFS+ -format UDZO -ov "$dmg"
hdiutil verify -quiet "$dmg"

# The app beside the image, replaced whole.
if [ -e "$dist/Ina.app" ]; then mv "$dist/Ina.app" "$work/old.app"; fi
mv "$app" "$dist/Ina.app"
du -sh "$dist/Ina.app" "$dmg"
