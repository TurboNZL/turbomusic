<div align="center">

<img src="apps/web/public/icon.svg" width="96" alt="TurboMusic logo">

# TurboMusic

**Your music library, ranked by you.**

Own your files. Keep your library. Find out which songs you actually love by answering one question over and over: *which of these two is better?*

[Get started](docs/guides/GETTING_STARTED.md) &nbsp;·&nbsp; [Guides](#guides) &nbsp;·&nbsp; [Releases](https://github.com/TurboNZL/turbomusic/releases)

<br>

<img src="docs/screenshots/home.png" alt="TurboMusic home page in the dark theme" width="860">

</div>

<br>

TurboMusic is a personal music library manager for one person who owns their music files and cares about **ranking and curating** them. It keeps your library (artists, albums, releases, tracks, playlists, eras, notes) and turns your answers into an Elo score for every track, shown as a 0 to 10 rating. Playback follows rules you define ("always play B right after A"), and everything keeps working offline.

It runs as a **web app** (desktop and phone browsers, installable as a PWA), a **desktop app** (Electron, with the server built in) and an **Android app** (with Android Auto), all talking to one small **server** that can live on a Raspberry Pi with an external drive. Every client is local first: it holds the whole library itself and syncs when a server is reachable.

> **Status: feature complete.** Everything planned is built and in daily use; what remains is fixing what real use turns up.

## At a glance

<table>
<tr>
<td width="50%"><img src="docs/screenshots/rank.png" alt="Head-to-head ranking"><br><b>Rank.</b> Two songs, one winner. Every answer is a vote; ratings are derived from the whole vote log.</td>
<td width="50%"><img src="docs/screenshots/album.png" alt="An album page"><br><b>Library.</b> Era, album, release and track, with credits as the only notion of "artist".</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/stats.png" alt="Listening statistics"><br><b>Stats.</b> Every play, yours and imported from Spotify, with weekly and monthly recaps and a yearly Wrapped.</td>
<td width="50%"><img src="docs/screenshots/albums.png" alt="The Liquid Glass look"><br><b>Looks.</b> Six looks and ten colour swatches (more in packs), here Liquid Glass with real refraction.</td>
</tr>
</table>

## Run the server (one folder, no root)

```bash
curl -fsSL https://raw.githubusercontent.com/TurboNZL/turbomusic/main/scripts/install-server.sh | bash -s -- --root /mnt/data/turbomusic
```

A short wizard asks where to put things, then installs everything (the program, its own Node, ffmpeg, yt-dlp and the library) into that one folder and starts it at boot. Updates come from **Settings → Update server**. Moving an existing server: [docs/guides/MIGRATE_SERVER.md](docs/guides/MIGRATE_SERVER.md).

## Start here

**[docs/guides/GETTING_STARTED.md](docs/guides/GETTING_STARTED.md)** is the plain-language way in: install the desktop app (nothing else needed), or set up a home server with one command. Every guide in `docs/` is also readable inside the app (Settings → Guides).

## What it does

**Ranking**
- **Head-to-head votes.** "Which is better?" shows two tracks: tap (or press ← / →) to listen, swipe (or press the same key twice) to pick one, or skip. Every other way to rank works the same. By default only tracks that have audio are used (a checkbox turns that off; changing it keeps the pair on screen unless it holds a track without audio). Each card buffers a 15-second mid-track preview as soon as the pair appears and says "Loading preview…" until it can start at once. Keyboard: ← or → previews that side and the same arrow again picks it, ↑ skips, ↓ is equal. On a touch screen swipe a card right to pick it.
- **Questions on the home page** (*Sharpen your ranking*): head-to-head duels between near-equal tracks, “best of three”, “does this clear your top 10%?” and a love-it/not-really gut check, each chosen to move the ranking as much as possible and recorded as ordinary votes.
- **Thumbs up/down** in the player is a half-weight vote for the playing track. Votes are an append-only log; Elo, comparison counts and the 0–10 rating are *derived* by replaying it, so voting from several devices merges cleanly.

**Library**
- **Hierarchy:** Era (a collection of albums and singles, e.g. a phase of an artist) › Album › Release (a specific edition, with its own cover, date and tracklist) › Track. Singles are tracks on no album, with their own cover. Each album has a cover pool and a default release.
- **Credits are the artist.** There is no "artist" field: the *Lead artist* credit is the artist; producer, writer, featured and any role you invent are credits too. An album's credits, genres and cover flow down to its tracks until you change them.
- **One toolbar on every list** (Artists, Albums, Eras, Tracks, Singles): search with Discord-style chips (`artist:`, `album:`, `era:`, `genre:`, `tag:`, `before:`, `after:`, `rating:`, `has:`; each page offers the ones that make sense for it), a sort column with direction, and a covers/list switch, remembered per page. Playlists show a Spotify-style 2×2 mosaic of their first covers, and can hold whole albums.
- **Library health** finds missing covers, links, dates and lead credits and fixes them in bulk: *Find dates automatically* (from another release of the album, Spotify, iTunes, MusicBrainz), *Find YouTube Music albums* (the server runs YouTube Music's own album search for “artist album”, one album at a time, and you import the match as a release), **dead YouTube links** (videos YouTube says are gone are listed and not retried), and **Merge duplicate tracks** (the single and the album version of one song become one track that keeps every Spotify link, vote and play; “Not duplicates” hides a group for good). Releases are named from a reusable list of names (pick one or create it, like an artist; blank means the album's name), one release can be merged into another, and an album with a single release can be moved into another album as a release of it.
- **Notes:** write-ups tied to any number of artists, albums, tracks, releases, eras or playlists, with categories you make yourself, shown on each entity's page. A journal on the home page records what you did.

**Playback**
- A real queue (play next, add, reorder, shuffle that keeps rule pairs together), playback rules (a rule can also set its own crossfade for one pair of songs), a crossfade slider, play history per track, a ten-band equaliser, media keys and lock-screen controls. The next track is fetched while the current one plays, so changes are instant even through a tunnel, and the play button shows a spinner while a track loads. A full-screen **now-playing view** shows the cover over a blurred copy of itself with synced lyrics (from the free LRCLIB database, fetched by your server) and a screensaver mode with a drifting cover.
- **Play on a device:** every device using your server appears in the player, together with your **Spotify devices**; move playback to another one or use this one as its remote ([docs/guides/CONNECT.md](docs/guides/CONNECT.md)). Spotify tracks without a file play through Spotify, and the server can install and run Spotify's **Soloist** itself so no other Spotify app has to be open ([docs/development/SPOTIFY_NOTES.md](docs/development/SPOTIFY_NOTES.md)).
- **Offline:** keep any album or playlist's audio on the device, within a storage limit you set.

**Getting music in**
- Import a whole album from a YouTube / YouTube Music link (a release made this way starts with the album's date when one is known, and can be merged into a release you already have) (yt-dlp on the server, with cover art), add audio files from your device, or add tracks by hand. The server can download missing audio for tracks that have a YouTube link, with a progress bar for each song downloading. Imports fill in what they can (the artist, its usual genres, a cleaned title, the release date and cover).
- **Listening history** from Spotify (the extended streaming history, a zip or json) can be imported, and exported again in Spotify's own format, split per year into files under 11.8 MiB, with every play shown in a track's history.
- Backup and restore of the database and files from Settings, and a one-time migration from a legacy database.

**Running the server**
- **Server health** in Settings (free space on every disk, CPU temperature and load, memory, power, disk speed), **storage locations** (move the library files, temp folder and yt-dlp cache off the SD card while it runs), a button to copy the access token, and **Pair a device** (a code or link that sets up another device with the server address, access token and Cloudflare Access service token).

## The apps

| App | What it is | Guide |
|---|---|---|
| **Web** (`apps/web`) | Vite + React 19 + Tailwind 3 + zustand + IndexedDB. Served by the server at `/`, or from the dev server. Installable as a PWA on https or localhost. | below |
| **Windows server** (`apps/electron/src/serverEdition`) | The library server as a tray program for Windows: a setup wizard picks the folders for the database, music, downloads and cache, explains the Spotify options and sets up an optional Cloudflare tunnel. Low memory, no window while it runs. | [docs/guides/WINDOWS_SERVER.md](docs/guides/WINDOWS_SERVER.md) |
| **Desktop** (`apps/electron`) | The web client in its own window with the server inside it (`127.0.0.1:47814`), the library in a folder you choose. Media keys, Discord "listening to", self-update, and it says in Settings whether the GPU is painting the window. Windows and Linux installers. | [docs/development/ELECTRON.md](docs/development/ELECTRON.md) |
| **Android** (`apps/android`) | The web client in a WebView plus a native Media3 service so **Android Auto** can browse and play the library; updates itself from GitHub releases. Built by CI on every release. | [docs/development/ANDROID.md](docs/development/ANDROID.md) |
| **Server** (`packages/server`) | Hono + `node:sqlite` (no native build), meant for a Raspberry Pi. Sync API, content-addressed audio and image storage with HTTP range, yt-dlp import and download, backup, Play-on-a-device relay. Token auth. | [docs/guides/DEPLOY_PI.md](docs/guides/DEPLOY_PI.md) |
| **Core** (`packages/core`) | Pure TypeScript shared by all of them: ids (UUIDv7), Elo and vote replay, queue and playback rules, the sync record and its merge rule, entity shapes. | |
| **Blood** (`blood`) | A trial: the rating rules written in [Blood](https://github.com/anomalyco/blood), checked against the app's own answers. No app uses it. | [blood/README.md](blood/README.md) |

**Sync model.** Every row is a record `{table, id, updatedAt, deviceId, deleted, data}`. The server hands out an increasing sequence number; clients pull from their last cursor and push their outbox. The newest `updatedAt` wins (a tie goes to the higher `deviceId`); deletes are tombstones; votes, play logs and journal entries are append-only. Files are immutable and addressed by SHA-256, and records refer to files by hash, never by path.

## Appearance

Settings → Appearance is one panel: a live preview beside the choices (hover an option to preview it, click to keep it), and three rows.

- **Look** (shape, type and motion of everything). Six looks ship with the app: **Liquid Glass** (the default; real refraction in Chromium and Electron, with two glass settings: **Clear**, and **Real**, a close copy of the [Liquid Glass docs](https://liquidglass.onemorethink.dev/docs): quiet bodies with a thin rim, a white pill slider handle that becomes a lens), **Play**, **Jam**, **Groove**, **Wired** and **Expressive** (Material 3 Expressive: oversized rounded shapes that square off on press, spring motion, a wavy seek bar that stops waving when paused, tonal colour; its **Reference** version follows the Material 3 Expressive music player: pill mini player, tonal cards, connected button groups). The preview is drawn in its own frame, so the look you hover is never mixed with the one you have chosen.
- **Colours.** A Dark / Light switch and ten round swatches, shown without names (TurboMusic, Play red, Jam green, Groove orange, AMOLED black, Genius night, TurboPantry, Pip-Boy green, Material You, Mocha). Any colour works with any look. Dark is the default; nothing follows the device unless you choose "Follow my device's light or dark".
- **Layout.** Where the pages are listed, separate from the look: Standard v2 (side bar), Standard v1 (library in the side bar, the rest as text links in a toolbar), Icon rail, Top tabs, Bottom dock (the default for a new install, and how the app is meant to be used day to day: the pages in a floating dock under the page, with the player bar above it). All of them are the same bottom tab bar on a phone.
- An optional **wallpaper** (generated per look or your own picture, with a darkness slider), a **UI scale** slider, and, under "Updates and extra looks", theme updates and **theme packs**. The trusted pack "More looks" adds the other 50-odd looks (Windows, macOS, GNOME, KDE, One UI, Fortnite, Minecraft, video-editor looks and more); any public GitHub repository can be added as a pack too. Everything is per device.

Dates are picked in a calendar drawn by the look, not the device's own date picker.

How it works: none of this is in this repository. The looks, colours, wallpaper and effects live in the **themes** package in [turboengine](https://github.com/TurboNZL/turboengine/tree/main/themes) (named `turbothemes`), shared by all of the owner's apps, and the app only starts its engine (`apps/web/src/lib/appearance.ts`). New and changed themes are downloaded in the background (Settings → Appearance → Updates and extra looks) without an app update. To change a look, edit its folder in that repository; the rules and the Liquid Glass write-up are in its `docs/`. See [docs/development/APPEARANCE.md](docs/development/APPEARANCE.md).

### More looks

<table>
<tr>
<td width="62%"><img src="docs/screenshots/spotify-style.png" alt="The Spotify-inspired style"></td>
<td width="38%" align="center"><img src="docs/screenshots/phone.png" alt="The phone layout" width="220"></td>
</tr>
<tr>
<td align="center"><sub>A UI style and colours modelled on a well-known streaming app</sub></td>
<td align="center"><sub>Every layout on a phone: bottom tabs, Settings under More</sub></td>
</tr>
</table>

The picker itself (Settings → Appearance) previews each option live:

<img src="docs/screenshots/settings.png" alt="Settings, Appearance tab" width="860">

## Running it

**On a Raspberry Pi** (one command, then open the address it prints): `curl -fsSL https://raw.githubusercontent.com/TurboNZL/turbomusic/main/scripts/install-pi.sh | sudo bash -s -- --data-dir /mnt/yourdrive/turbomusic`. Details and what it does: [docs/guides/GETTING_STARTED.md](docs/guides/GETTING_STARTED.md), [docs/guides/DEPLOY_PI.md](docs/guides/DEPLOY_PI.md).

**From the source**, for development or any other machine: you need **Node 22.13+** and **pnpm** ([docs/development/TESTING.md](docs/development/TESTING.md) has nvm instructions). From the repo root:

```bash
# once, and after each update (--ignore-scripts skips dependency install scripts; none are needed to run the server or build the web client)
pnpm install --ignore-scripts --filter @turbomusic/core --filter @turbomusic/server --filter @turbomusic/web
pnpm --filter @turbomusic/web build

# start the server; it serves the built web client at /
cd packages/server
TURBOMUSIC_DATA_DIR=/path/to/data pnpm start
```

The server prints its address and a token (also in `<data dir>/token`). Open the address in a browser and paste the token in Settings → Server (leave the URL empty when the page is served by the server itself). Default port **47813**. For development run `pnpm --filter @turbomusic/web dev`; it proxies `/api` to `TURBOMUSIC_SERVER` (default `http://localhost:47813`).

**Desktop app:** `pnpm install --ignore-scripts --filter @turbomusic/electron …`, `node apps/electron/node_modules/electron/install.js` once, then `pnpm --filter @turbomusic/electron start` (details and installers in [docs/development/ELECTRON.md](docs/development/ELECTRON.md)). **Android:** download the APK from the newest [release](https://github.com/TurboNZL/turbomusic/releases), or build with Gradle ([docs/development/ANDROID.md](docs/development/ANDROID.md)).

**Server settings** (environment variables):

| Variable | Default | Meaning |
|---|---|---|
| `TURBOMUSIC_DATA_DIR` | `./data` | Where the database, files and token live (the external drive on a Pi). |
| `TURBOMUSIC_PORT` / `TURBOMUSIC_HOST` | `47813` / `0.0.0.0` | Listen address. |
| `TURBOMUSIC_TOKEN` | generated into `<data>/token` | The access token. |
| `TURBOMUSIC_MAX_UPLOAD_MB` | `1024` | Largest single file accepted. |
| `TURBOMUSIC_YTDLP`, `TURBOMUSIC_FFMPEG_DIR` | found on `PATH` | Tools for YouTube import and downloads. |
| `TURBOMUSIC_YTDLP_COOKIES`, `TURBOMUSIC_YTDLP_ARGS` | none | A cookies file and extra arguments for yt-dlp ([docs/guides/YTDLP_COOKIES.md](docs/guides/YTDLP_COOKIES.md)). |
| `TURBOMUSIC_WEB_DIR` | `apps/web/dist` | The client build to serve. |
| `TURBOMUSIC_UPDATE` | auto | `0` hides the Update server button, `1` shows it outside systemd. |

Desktop app only: `TURBOMUSIC_DESKTOP_PORT` (default 47814) and `TURBOMUSIC_SOFTWARE_RENDERING=1` (turn the GPU off, for diagnosing a driver).

To bring an old library across: `TURBOMUSIC_DATA_DIR=… node --experimental-strip-types --disable-warning=ExperimentalWarning packages/server/src/cli-migrate.ts --db <old>/data/turbomusic.db [--public <old>/public]` (idempotent).

## Updating and releases

- **Server:** Settings → Server → **Update server**, or one command ([docs/guides/UPDATING.md](docs/guides/UPDATING.md)).
- **Desktop and Android apps** update themselves from GitHub releases.
- **Release flow.** Work is pushed straight to `main`. Each push to `main` runs `build.yml` once (a burst of pushes builds the running one and the newest waiting one), which picks the next version (`v2026.12.N`), builds everything and publishes the release only after every file is attached, so an updater never finds a half-made one. `check.yml` runs the tests, the typechecks and the Android unit tests on the same pushes. Docs-only changes do not release.
- **The Linux desktop app is moving to a native one** (`native/desktop`, `turbomusic-native-<version>.deb`), offered to `.deb` installs that use a server; see the [desktop guide](docs/guides/DESKTOP_APP.md).
- **Release files** are named `turbomusic-<version>.<ext>` (`.apk`, `.deb`, `.AppImage`, `.exe`) and `turbomusic-server-<version>.<ext>` (plus a `.tar.gz` for any machine with Node, and an Android server `.apk`). x86_64 is assumed. The update feeds (`latest.yml`, `server.yml`, blockmaps) live on a rolling release called `updates`, not on the numbered ones.
- The apps use the newest published release. Settings → This app shows the state; a token is only needed if the repository is private.

## Guides

User guides (also inside the app: Settings → Guides): [docs/guides/GETTING_STARTED.md](docs/guides/GETTING_STARTED.md) (start here) · [desktop app](docs/guides/DESKTOP_APP.md) · [Android app](docs/guides/ANDROID_APP.md) · [Spotify](docs/guides/SPOTIFY.md) · [play on a device](docs/guides/CONNECT.md) · [Discord](docs/guides/DISCORD.md) · [server on Windows](docs/guides/WINDOWS_SERVER.md) · [server on Linux / Raspberry Pi](docs/guides/DEPLOY_PI.md) · [updating a server](docs/guides/UPDATING.md) · [YouTube cookies](docs/guides/YTDLP_COOKIES.md).

For developers: [turboengine](docs/development/ENGINE.md) (the shared reference this app is pinned to) · [PROJECT_BRIEF.md](PROJECT_BRIEF.md) (vision, rules, roadmap) · [CLAUDE.md](CLAUDE.md) (current state, decisions and gotchas) · [docs/development/](docs/development/) (Electron, Android, themes, packaging plan, Spotify research notes, trying it with a legacy library).

## License

[PolyForm Noncommercial 1.0.0](LICENSE): free to read, run and change for yourself and other non-commercial uses; selling it or running it as a paid service needs a separate commercial license from the author. Releases before 2026-12-07 were published under MIT and stay MIT for whoever has them. Soloist and yt-dlp are downloaded on demand, not shipped (they have their own terms).

