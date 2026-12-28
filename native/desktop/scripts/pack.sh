#!/bin/bash
# pack.sh VERSION [deb|appimage|feed URL ...] : packs target/desktop/turbomusic into out/. NAME and TITLE as the program was built with (TM_NAME, TM_TITLE).
# TM_FILE is what the files are called, when that is not NAME.
#
# As `turbomusic` the package takes the Electron app's place: the same package name and the same path (/opt/TurboMusic/turbomusic), because the old app starts that path
# again after it has installed an update. The old package's postrm takes /usr/bin/turbomusic away while dpkg changes over, so our postinst puts it (back).
set -euo pipefail
cd "$(dirname "$0")/../.."
v=$1; what=$2; shift 2
n=${TM_NAME:-turbomusic-next}; as=${TM_FILE:-$n}; title=${TM_TITLE:-TurboMusic Next}; home=/opt/${title// /}
out=desktop/out; mkdir -p $out
entry() { cat <<X
[Desktop Entry]
Type=Application
Name=$title
Comment=Your music, from your own server
Exec=$1
Icon=$n
StartupWMClass=$n
Categories=AudioVideo;Audio;Player;
X
}
case $what in
deb)
  d=$(mktemp -d); trap 'rm -r "$d"' EXIT
  install -Dm755 target/desktop/turbomusic "$d$home/turbomusic"
  install -Dm644 desktop/assets/icon.svg "$d/usr/share/icons/hicolor/scalable/apps/$n.svg"
  install -Dm644 ../LICENSE "$d/usr/share/doc/$n/copyright"
  entry "$home/turbomusic" | install -Dm644 /dev/stdin "$d/usr/share/applications/$n.desktop"
  # KDE Discover and GNOME Software list the app with this
  to=$d$(node ../scripts/appstream.mjs name --package "$n"); mkdir -p "$(dirname "$to")"
  node ../scripts/appstream.mjs write --package "$n" --entry "$d/usr/share/applications/$n.desktop" --homepage https://github.com/TurboNZL/turbomusic --licence PolyForm-Noncommercial-1.0.0 --version "$v" > "$to"
  chmod 644 "$to"
  mkdir "$d/DEBIAN"
  cat > "$d/DEBIAN/control" <<X
Package: $n
Version: $v
Architecture: amd64
Maintainer: TurboNZL <noreply@github.com>
Installed-Size: $(du -sk "$d$home" "$d/usr" | awk '{s+=$1} END {print s}')
Depends: libc6 (>= 2.35), libasound2 | libasound2t64, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libvulkan1, xdg-utils
Section: sound
Priority: optional
Homepage: https://github.com/TurboNZL/turbomusic
Description: Your music, from your own server
 TurboMusic for the desktop.
X
  cat > "$d/DEBIAN/postinst" <<X
#!/bin/sh
set -e
if command -v update-alternatives >/dev/null 2>&1; then
  if [ -L /usr/bin/$n ] && [ "\$(readlink /usr/bin/$n)" != /etc/alternatives/$n ]; then rm -f /usr/bin/$n; fi
  update-alternatives --install /usr/bin/$n $n $home/turbomusic 100 || ln -sf $home/turbomusic /usr/bin/$n
else
  ln -sf $home/turbomusic /usr/bin/$n
fi
exit 0
X
  cat > "$d/DEBIAN/prerm" <<X
#!/bin/sh
if [ "\$1" = remove ]; then
  if command -v update-alternatives >/dev/null 2>&1; then update-alternatives --remove $n $home/turbomusic || true; else rm -f /usr/bin/$n; fi
fi
exit 0
X
  chmod 755 "$d" "$d/DEBIAN" "$d/DEBIAN/postinst" "$d/DEBIAN/prerm"
  dpkg-deb -Zxz --root-owner-group --build "$d" "$out/$as-$v.deb";;
appimage)
  # needs appimagetool on the path
  d=$(mktemp -d); trap 'rm -r "$d"' EXIT; chmod 755 "$d"
  install -Dm755 target/desktop/turbomusic "$d/turbomusic"
  install -Dm644 desktop/assets/icon.svg "$d/$n.svg"
  install -Dm644 ../apps/web/public/icon-512.png "$d/.DirIcon"
  install -Dm644 ../LICENSE "$d/LICENSE"
  entry turbomusic > "$d/$n.desktop"
  ln -s turbomusic "$d/AppRun"
  ARCH=x86_64 appimagetool "$d" "$out/$as-$v.AppImage";;
feed)
  # feed URL FILE : the list of updates, in the form electron-updater reads. URL is the folder the files are in; the AppImage comes first, as there.
  url=$1; file=$2
  line() { f=$out/$as-$v.$1; [ -f "$f" ] || return 0; printf '  - url: %s/%s\n    sha512: %s\n    size: %s\n' "$url" "$(basename "$f")" "$(openssl dgst -sha512 -binary "$f" | base64 -w0)" "$(stat -c%s "$f")"; }
  { echo "version: $v"; echo "files:"; line AppImage; line deb; } > "$file.new"
  f=$(awk '/- url:/ {print $3; exit}' "$file.new"); s=$(awk '/sha512:/ {print $2; exit}' "$file.new")
  { cat "$file.new"; echo "path: $f"; echo "sha512: $s"; echo "releaseDate: '$(date -u +%Y-%m-%dT%H:%M:%S.000Z)'"; } > "$file"; rm "$file.new"
  [ "$(grep -c 'url:' "$file")" -ge 1 ];;
*) echo "deb, appimage or feed" >&2; exit 2;;
esac
