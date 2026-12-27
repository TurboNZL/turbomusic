# TurboMusic for the desktop

The native desktop app (step 4 of `docs/development/NATIVE_PLAN.md`). It takes the Electron app's place on Linux, under the same name and through the same updates. This crate is the window, the look and the sound; the library, the queue, saving, lyrics and the connection come from `../client` and `../core`, as in the phone app.

- **Look:** the Compose kit's (`turboengine`, `modules/compose-kit`). `assets/kit/looks.json` and `palettes.json` are its own files, read by `src/kit.rs`: copy newer ones over them, do not retype values.
- **What it changes:** likes, dislikes and memories, exactly as the web app saves them (`../client/src/marks.rs`), and Ctrl+Z takes the last one back; and one record for each song that was heard (`../client/src/plays.rs`). **Nothing else: no editing.** What it cannot do yet opens in the web app.
- **Its folders:** `~/.config`, `~/.local/share` and `~/.cache`, each with a folder called `TM_NAME`. The token is in `settings.json`, readable by the user only.

## Names, versions, updates
Set when it is built:

| Variable | Means | Without it |
|---|---|---|
| `TM_NAME` | folders, package, window | `turbomusic-next` |
| `TM_TITLE` | what people read | `TurboMusic Next` |
| `TM_VERSION` | the version | "made by hand" |
| `TM_FEED` | address of the list of updates | it never looks for updates |

`scripts/pack.sh VERSION deb|appimage|feed` packs `target/desktop/turbomusic` into `out/`. Test builds are `turbomusic-next` and touch nothing of the real app. `src/update.rs` looks 15 seconds after the start and every six hours, checks the SHA-512, and installs on the button in Settings.

## Taking the Electron app's place
1. The Electron app keeps `native.json` in its own folder: server, token, Cloudflare Access, colour, size, volume, crossfade, equaliser, and how many songs it kept offline (`apps/web/src/lib/handover.ts`).
2. It looks at `native-deb-linux.yml` before its own list, but only as a .deb on 64-bit Linux, without the server module, connected to a server, with every change and upload sent (`apps/electron/src/nativeMove.ts`). Everyone else, AppImages too, goes on with Electron. Each release brings both under one number, and the native app is offered to an Electron install that has that number already. **Never publish a `native-linux.yml`:** AppImages of v2026.12.167 look there and would get stuck.
3. The package has the same name and the same path (`/opt/TurboMusic/turbomusic`), because the old app starts that path after an update.
4. On its first start this app reads `native.json`. **The old folder is never changed or deleted**, so installing the last Electron release brings it back as it was.

`ci/move.mjs` does all of it on a fresh machine, from the released v2026.12.166 on: the move, an own update, the way back, the installs that must stay (the AppImage too). It runs on turboui's `claude/turbomusic-desktop` branch.

## Where things are
| File | What |
|---|---|
| `src/main.rs`, `once.rs` | the window, when to redraw; one window only |
| `src/app.rs` | what the app knows and does |
| `src/ui.rs`, `full.rs`, `dock.rs` | the pages and menus; the full-screen player; the dock |
| `src/kit.rs`, `icons.rs`, `goo.rs`, `glass.rs`, `glass.wgsl` | the kit's parts and its glass in egui |
| `src/player.rs`, `decode.rs`, `resample.rs`, `eq.rs` | sound: MP3, M4A (AAC-LC), Opus, OGG, FLAC, WAV; gapless, crossfade, ten bands |
| `src/update.rs`, `media.rs`, `calm.rs`, `covers.rs`, `wheel.rs`, `mood.rs` | updates; media keys; less movement; covers; the wheel; colours from the cover |
| `src/demo.rs`, `scripts/demo.sh` | the built-in library and how its files were made |
| `src/shot.rs` | the app without a window, for pictures and repeatable tries |

## Building
Ubuntu: `libasound2-dev pkg-config cmake`. In `native/`: `cargo test --profile desktop -p turbomusic-desktop`, `cargo build --profile desktop -p turbomusic-desktop`.

    target/desktop/turbomusic --steps "wait 1; click 330,200; wait 1; png a.png; tree a.txt; say"

draws without a window (`--keep` uses the saved settings and server). `--times` prints how long the start took. Measurements against Electron are in the trial's README (turboui, `native/turbomusic-trial`).
