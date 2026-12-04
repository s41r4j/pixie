#!/bin/sh
# Assemble the website into _site/: the pages in site/, plus the fonts, brand icons and
# CHANGELOG.md they load. Used by .github/workflows/pages.yml and `npm run site`.
set -eu
cd "$(dirname "$0")/.."
rm -rf _site
mkdir -p _site/resources/icons _site/resources/fonts
cp -R site/. _site/
cp CHANGELOG.md _site/
cp -R resources/icons/brand resources/icons/system resources/icons/pattern _site/resources/icons/
cp resources/icons/ext-32.png resources/icons/app-icon-1024.png _site/resources/icons/
cp resources/fonts/*.ttf resources/fonts/OFL-*.txt _site/resources/fonts/

# The press kit (site/press.html): every file under _site/press/, named pixie-*, and all of
# them in one pixie-press-kit.zip. The PNG logos come from `node scripts/press-kit.mjs`.
k=_site/press/kit
mkdir -p "$k/logos" "$k/faces" "$k/app-icon" "$k/animated" "$k/screenshots" "$k/fonts"
for f in mark wordmark lockup; do
  for c in white black; do cp "resources/icons/brand/$f-$c.svg" "$k/logos/pixie-$f-$c.svg"; done
done
for f in resources/press/png/mark-* resources/press/png/wordmark-* resources/press/png/lockup-*; do
  cp "$f" "$k/logos/pixie-$(basename "$f")"
done
for f in eon inos xtrem; do cp "resources/icons/brand/face-$f.svg" "$k/faces/pixie-face-$f.svg"; done
for f in resources/press/png/face-*; do cp "$f" "$k/faces/pixie-$(basename "$f")"; done
cp resources/icons/app-icon-1024.png "$k/app-icon/pixie-app-icon-1024.png"
cp apps/desktop/src-tauri/icons/icon.icns "$k/app-icon/pixie.icns"
cp apps/desktop/src-tauri/icons/icon.ico "$k/app-icon/pixie.ico"
cp docs/assets/pixie-logo-landscape.gif docs/assets/pixie-logo-square.gif "$k/animated/"
for f in site/shots/*.png; do cp "$f" "$k/screenshots/pixie-$(basename "$f")"; done
cp resources/fonts/PressStart2P-Regular.ttf resources/fonts/VT323-Regular.ttf \
  resources/fonts/IBMPlexMono-Regular.ttf resources/fonts/IBMPlexMono-Medium.ttf resources/fonts/IBMPlexMono-SemiBold.ttf \
  resources/fonts/OFL-pressstart2p.txt resources/fonts/OFL-vt323.txt resources/fonts/OFL-ibmplexmono.txt "$k/fonts/"
cp resources/press/README.txt resources/press/about.txt resources/press/colours.txt "$k/"
# The page links to each file as press/<folder>/<file>; the ZIP opens to one pixie-press-kit/ folder.
mv "$k"/* _site/press/ && rmdir "$k"
mkdir -p _site/.zip/pixie-press-kit
cp -R _site/press/. _site/.zip/pixie-press-kit/
(cd _site/.zip && zip -qrX ../press/pixie-press-kit.zip pixie-press-kit)
rm -rf _site/.zip
size=$(wc -c < _site/press/pixie-press-kit.zip | awk '{printf "%.1f MB", $1 / 1048576}')
sed "s/{{ZIP_SIZE}}/$size/" _site/press.html > _site/press.tmp && mv _site/press.tmp _site/press.html

touch _site/.nojekyll
echo "site → _site/ (press kit $size)"
