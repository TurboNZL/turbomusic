#!/bin/bash
# debs.sh some.deb ... : each package is known to the software centre, and taking it away (as KDE Discover does, and with purge) leaves the settings and the library.
# A CI machine: it uses sudo and writes into the home folder.
set -euo pipefail
cd "$(dirname "$0")/../../.."
node scripts/appstream.mjs check "$@"
# not the two files SQLite has beside a database that is open: a server that stops writes them into it and takes them away
files() { sudo find "$HOME/.config" "$HOME/.local/share" /var/lib/turbomusic -type f ! -name "*.db-shm" ! -name "*.db-wal" | sort; }
# what an earlier test left
for deb in "$@"; do sudo dpkg -P "$(dpkg-deb -f "$deb" Package)" > /dev/null 2>&1 || true; done
kept=("$HOME/.config/TurboMusic/desktop.json" "$HOME/.config/TurboMusic/library/turbomusic.db" "$HOME/.config/turbomusic/settings.json" "$HOME/.local/share/turbomusic/library.db" /var/lib/turbomusic/kept.db)
for how in -r -P; do for deb in "$@"; do
  name=$(dpkg-deb -f "$deb" Package)
  for f in "${kept[@]}"; do sudo mkdir -p "$(dirname "$f")"; echo mine | sudo tee "$f" > /dev/null; done
  sudo dpkg -i "$deb" > /dev/null || sudo apt-get install -f -y -qq > /dev/null
  dpkg -s "$name" | grep -q '^Status: install ok installed' || { echo "FAIL $deb was not installed"; exit 1; }
  before=$(files)
  sudo dpkg $how "$name" > /dev/null
  for f in "${kept[@]}"; do [ "$(sudo cat "$f")" = mine ] || { echo "FAIL dpkg $how $name took $f"; exit 1; }; done
  gone=$(comm -23 <(echo "$before") <(files))
  [ -z "$gone" ] || { echo "FAIL dpkg $how $name took $gone"; exit 1; }
  left=$(find /opt -maxdepth 1 -iname '*turbomusic*'; ls /usr/bin | grep -i turbomusic || true; find /usr/share/metainfo /usr/share/applications -iname '*turbomusic*')
  [ -z "$left" ] || { echo "FAIL dpkg $how $name left $left"; exit 1; }
  echo "ok   dpkg $how $(basename "$deb"): settings and library stayed, the program is gone"
done; done
