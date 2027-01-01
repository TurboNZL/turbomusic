# TurboMusic native plan

Written 2026-12-25 from the owner's decisions in the planning chat and a read of the code at `464a5de`. Nothing here is built unless it says so (step 1 is, see there). Update this file when a step lands or a decision changes; keep the parity checklist honest.

**The goal:** a feature is built once and appears on the phone, the desktop and in the browser. Nobody has to remind a session about parity.

## Decided by the owner
| Topic | Decision |
|---|---|
| Phone | Native Compose app |
| Desktop | Native egui app, replacing Electron |
| Browser | Stays |
| Logic | One Rust core decides, each platform only draws ("Native apps: build it once" in turboengine's `CLAUDE.md`) |
| Shape | A light **player**, plus an optional **node** that holds music and serves it. Node code is never packed into the player |
| Parity | Full parity in the end. Unfinished versions are fine on the way |
| Styles | The six built-in ones. More may come as a download one day |
| Running costs | Only the `prismalite.org` domain. No rented servers or relays |
| Front door | `turbomusic.prismalite.org` is for everyone and only forwards. It never carries music and never leads to the owner's Pi |
| Owner's tunnel | Private. Other people are never routed through it |
| Away from home | Tailscale, the person's own Cloudflare tunnel, or Tailscale Funnel as an optional button |
| Car | TurboDroid Auto shows the player when installed (can be disabled). TurboMusic keeps its own playback service and works in the car without it. No custom car screens |
| Blood | Small pieces with language-neutral tests, so parts can move to Blood later. Shipped code is Rust until the owner says otherwise |
| Selling | Wanted later. Model and price are not decided |

## Answered by the owner (2026-12-25, second round)
| Question | Answer |
|---|---|
| One device with everything, or spread over several? | A **home** node with everything is the normal setup. Spreading the library over several nodes is an **option** |
| Several people in one house? | Yes, worth doing: each person has their own library and ratings on the same node |
| Downloading on a phone node? | Yes. The phone app does not have to be a node, but a phone that is one can download by itself. The tools live in the node app, never in the player |
| Liquid Glass only in the first desktop version? | Yes. Copy the **Compose** Liquid Glass, not the web version |
| Spotify playback? | Not built in. Plugins can be installed from any GitHub address, and the app does not mention or suggest Spotify playback |

### What those answers mean for the build
- **Several people:** every record store carries a library id from step 1. On the node each person has their own access key; one person's key never opens another's library. Song files are stored once and shared, because they are addressed by their content. Today's server holds one library, so this arrives with the light node (step 5).
- **Making room is not deleting.** When a node frees space, only its own copy goes and the song stays in the library. It may not drop the last copy: another node must confirm it holds one first. The app shows songs held in one place only, since those are not backed up.
- **Deleting is for everywhere.** Deleting a song in the app removes it from the catalogue on every device, and its audio from every node, the home node included. Today only the first half happens: the record is deleted everywhere, but nothing removes the audio file from the main server, and a relay drops it only when it needs the space (`relay.ts`, read 2026-12-25). The new node must delete the file, but only when nothing else in any library on it uses that file, and after a period in which the delete can be undone (suggested: 30 days).

## Featured plugins (the owner's hard rule, 2026-12-30)

When the native rewrites are finished, no grey-area third-party integration is officially featured. Those stay mods a person installs on the platform, not functionality the app sponsors. Until then, two may be featured: Genius links, and the feedback toolbar (which is only for the owner, while the projects are unfinished). Things like the streaming widget are good featured plugins.

## The parts
```
                 turbomusic core (Rust)
   rules · library · screens · sync · plugins host
      |              |               |            |
  Compose app     egui app      browser app      node
  (phone player)  (desktop      (React today,    (Rust, no screen,
                   player)       core as WASM)    optional)
```

**Player:** screens, playback, its own full copy of the library data, and whichever songs were kept offline. Works with no node reachable.

**Node:** stores music and pictures, syncs records, serves the browser version, answers to `turbomusic.local`. On a phone it is a separate app without screens, installed only when the person wants it, as `apps/android-server` is today. On a computer it is a tray program or service.

**Core pieces.** Each has plain data in and out, does not reach into the others, and has a file of inputs and expected answers any language can run.

| Piece | Holds | Comes from |
|---|---|---|
| `ratings` | Elo, vote replay, 0-10 rating | `core/elo.ts`, `core/preference.ts`. **In Rust** |
| `queue` | Queue, parked lineups, playback rules, crossfade choice | `core/queue.ts`. The phone has a second copy in Kotlin (`QueueBrain.kt`, `NativeQueue.kt`), which this ends. **In Rust** |
| `sync` | Records, which one wins, cursor, outbox | `core/sync.ts`. **In Rust** |
| `library` | Entities, derived titles, covers, credits, search, filters, sorting | `core/model.ts`, `web/src/lib/{library,filters,listSort,entities,covers}.ts`. **In Rust** |
| `edit` | Merge, move, delete, health fixes | `web/src/lib/{mergeTracks,mergeEntities,albumOps,releaseOps,deleteOps,health}.ts` |
| `stats` | Listens, recaps, Wrapped, memories | `web/src/lib/{listens,listenStats,recap,wrappedEditions,memories}.ts` |
| `connect` | Play on a device | `core/connect.ts` |
| `reach` | The list of addresses for a library and which one answers | New |
| `screens` | What is on each screen, labels, menus, settings and their order | Now spread over `pages/` and `components/` |

Storage is something the core is handed: SQLite on phone, desktop and node; the browser's own database in the browser.

## Moving without breaking anything
1. **The existing apps keep working and keep releasing** until their replacement has parity. **Except the desktop app on Linux (owner, 2026-12-26):** the native one takes the Electron app's place before parity ("I did mean no longer beside as well it's good enough and i can wait for parity"). The browser app keeps every feature.
2. **The sync API stays the same.** New players talk to the current server, and a new node serves the current apps, so nobody has to switch everything at once.
3. **Same records, same ids.** No conversion of anyone's library. Unknown fields in a record are kept and passed on, so an older app cannot erase what a newer one wrote.
4. **New native apps install beside the old ones**, with a temporary app id, until the owner says to swap. For the desktop they said so on 2026-12-26 (step 4). Test builds go on `TurboNZL/turboui` releases, never on TurboMusic's.
5. **New features go in the core from the day a piece exists there.** Until then, write them in `packages/core` or as pure functions in `lib/`, not inside a component.

## Build order

### Step 1: the core's rules
`ratings`, `queue`, `sync`, then `library`. For each: write the test file from the TypeScript version first, then make the Rust pass it.

**Done when:** the Rust pieces pass the same files as the TypeScript, a copy of a real library loads and gives the same lists and ratings, and the browser app runs at least `ratings` from the shared core with no visible change.

**State (2026-12-25): built. One check is left: a copy of a real library.** None was available where this was written.
| Part | Where |
|---|---|
| The core | `native/core`: `ratings`, `queue`, `sync`, `library`. Each is a Cargo feature, so an app can leave pieces out |
| Questions and answers | `packages/core/test/{ratings,queue,sync,library}.vectors.json`, written by the TypeScript. After a deliberate change to a rule: run the tests with `UPDATE_VECTORS=1`, then make the Rust agree (`cargo test` in `native/`) |
| Records | `sync` keeps every record under a library id. Fields and tables it does not know are stored and passed on |
| Browser | `native/browser` holds only `ratings`: 130 KB, 53 KB compressed. `scripts/build-core.sh` builds it into `apps/web/src/core/`, and it is committed, so building the web app needs no Rust. Where it cannot run, `apps/web/src/lib/core.ts` uses the TypeScript rules |
| Real library | `scripts/check-core.sh <backup.db>` on a **copy** (Settings > Backup). It asks both versions the same questions and deletes the answers afterwards |
| CI | `native.yml` runs the answers and checks that the committed module matches the source. Changes to `native/` alone release nothing |

**Check ratings (Settings > Data, 2026-12-25)** lets the owner make part of that last check on their own device, without sending a library anywhere: every rating is worked out by the TypeScript rules and by the core, from the votes on, and compared (`apps/web/src/lib/checkRatings.ts`). If the core does not run it says so and reports no match. **It covers ratings only.** The library, queue and sync pieces have still not been checked on real data, whatever it says. Tried in Chromium with 20,000 made-up songs and 40,000 votes. Remove it together with the TypeScript rating rules.

Looked at in Chromium with 700 made-up songs and 5,600 votes, with and without the core: the same text on seven pages and the same start-up time. Not run on a phone or in the packaged desktop app.

**Found on the way, for later steps:**
- **A new table cannot go through an older server.** Today's server refuses a whole push that contains a table it does not know, and it drops unknown fields that sit beside `data` (those inside `data` survive). The browser app also ignores tables it does not know. So rule 3 of "Moving without breaking anything" (above) holds for fields, not yet for tables: update the server first, or make it lenient before the first new table.
- **The queue rules were in three places,** not two: the web player also held "start this list" and "go back". Those are in `packages/core` now. The phone's Kotlin `ahead` (what to hand the car in advance) still has no shared version.
- **The library export rates differently from the app.** `packages/server/src/libraryExport.ts` always uses Elo and typed-in ratings, while the app uses the preference model unless told otherwise. Left as it is.
- **Sorting names:** the browser sorts by its own language, the core by the neutral order. They differ only for letters some languages place specially, such as Swedish ä. If that matters, the core needs to be told the language.
- **Some logic is still TypeScript only:** what the lists show per page (hidden items, for example), `edit`, `stats` and `connect`.

### Step 2: a small desktop trial
A throwaway-sized egui app: one album list, one player bar in Liquid Glass (copied from the Compose kit, not the web version), real sound, media keys. It answers the risky questions early:
- Does Liquid Glass look right and stay smooth in egui?
- Sound: gapless, crossfade up to 12 seconds, the ten-band equaliser, seeking in a streamed song. Downloads are stored as MP3; uploaded files can also be M4A, Opus, OGG, FLAC or WAV. Symphonia, the usual Rust decoder, has no Opus of its own and needs an adapter.
- Typing, right-click menus, dragging, screen readers.
- Memory and start time, measured against the Electron app.

**Done when:** the owner has used it and said yes to egui. If not, stop and rethink before step 4.

**Verdict (owner, 2026-12-25, test build 4): egui is approved.** "It feels so nice to use i love it." Glass, sound, scrolling, lyrics, the full-screen player and full motion were all fine on their own Kubuntu computer. Step 3 may start. What they asked to have fixed is in test build 5, except glassier buttons and menus, which wait for the kit (below).

**State (2026-12-25): built and approved.** Code: `native/turbomusic-trial` on turboui's `claude/turbomusic-desktop-trial` (its README has the measurements and what was checked how). Test build: release `turbomusic-egui-trial-5` on `TurboNZL/turboui`, Linux x86_64. It uses this repository's `native/core` for the library, the queue and the ratings, reads the kit's `looks.json`, and only reads from a server.
- Sound: all six formats, gapless, crossfade, the equaliser and jumps in a streamed song pass their tests. Opus goes through `symphonia-adapter-libopus`. M4A is AAC-LC only (no HE-AAC).
- Typing, right-click and keyboard menus, dragging in the queue and media keys (MPRIS) worked in real X11 and Wayland windows or scripted runs. Every control has a name in the screen reader tree; no real screen reader was run.
- Against Electron 2026.12.162, both drawn in software, 5,000 made-up songs: library on the screen 0.26 s against 0.72 s; memory with the album list open 239 MB against 554 MB. The trial does far less, so expect the gap to shrink.
- The owner tried it on Kubuntu: the glass looks good and clean, the sound is right on a real sound card, and scrolling is smooth but was a little slow (a wheel step was too short; changed in test build 3).
- Test build 4 adds the glass dock (Albums, Songs, Queue) and the full-screen player with timed lyrics, both from "The look". Drawn in software here at 907x573 points and 1.5x: about 25 pictures a second in the player, 22 ms each, 0 when paused. The owner finds it smooth on their graphics card. The lyrics request makes the server write nothing; it asks LRCLIB and keeps the answer in memory.
- Test build 5 (2026-12-25): fills holes in a saved library; opening something closes what it would cover; Settings has its place in the dock; the volume button works like today's; no lines across round buttons. The holes came from builds 1 and 2: after a failed request they went on from the middle and saved the rest as complete. This was found in the code and recreated in tests; that it is what the owner saw is likely, not proven.
- The same made-up library in the web app and the trial (hidden, vault, never imported, pre-release, linked, deleted and orphaned entries): both hold the same 19 songs and 7 albums. **The lists differ the other way round:** the web app leaves 6 songs and 4 albums out behind its Hidden switch, the trial shows all the songs and hides only the one album that was hidden by hand. That rule is in the core now (`library::left_out`, question `library.leftOut`, same answers as `lib/unimported.ts` and `lib/vault.ts`); the phone starts with it and the trial follows with its next build.

**Out of trial (2026-12-26):** the code moved to `native/desktop` here and is the start of step 4. The trial folder in turboui stays only as history.

**What worked here and belongs in the phone and desktop apps (2026-12-25).** Measured with a made-up library of 464,297 records (400,000 of them plays) behind a 60 ms, 2.5 MB/s link; the owner is often on Tailscale. First start: albums after 1.0 s instead of 72.6 s. Later starts: 0.6 s instead of 5.9 s, and 546 MB of memory instead of 2.9 GB.
- **Save every page as it arrives, in one transaction with its cursor** (SQLite). Closing half way loses nothing, and the next start goes on from there. Do not write one large file at the end.
- **Show albums as soon as there are any**, then renew the list while the rest arrives. A renewed list never plays its entrance again and never jumps: the album that was looked at stays where it is.
- **Do not load plays to show albums.** Read only the tables a page needs; plays are read when Stats or Home asks. Rebuild only when a table that is shown has changed.
- **Small covers of their own** (256 px) on disk beside the originals. Those on the screen come first, then a screen and a quarter ahead in the direction of the scroll and half a screen behind; what has scrolled away is no longer asked for. Reading from disk and fetching have separate threads. While the page moves, at most two covers a frame go to the graphics card.
- **A mouse wheel step is 120 points on desktop**, as in Chromium and so the Electron app (measured), eased, and independent of the interface size. Count the steps the desktop sends, so that its scroll speed setting counts.
- **Round icons:** a closed path whose last point lies on its first makes long spikes at some positions and sizes. Drop such points; test each icon at many places and sizes. This is for the egui kit; Compose draws its paths itself.
- **Loading times the owner can read and copy** (Settings), without names or addresses: saved copy found, read, put together, first albums, server waiting and saving.
- **Never call a library complete without proof.** Only an empty answer to `/api/sync/pull` is the end. After it, compare the counts with the server once per start; if they differ, read again from the beginning. A copy taken over from an older build counts as unproven. While something is missing, say so on the screen.
- **Slow and broken connections:** give up on an answer that stands still (25 s without a byte), not on one that is merely long. Ask for smaller pages after a failure and grow back. Never drop what arrived, never skip ahead of what failed.
- **A cover that failed is asked for again** after 3, 6, 12 seconds and so on, and the screen is redrawn then even if nobody touches it.
- Worth doing on the server (not done): compress the answers of `/api/sync/pull`, and let a client ask for some tables first. Records come in the order they last changed, so the first albums can sit behind a lot of plays.

### Step 3: the phone app
The Compose kit is ready: turboengine module `compose-kit`, package `turbonzl.kit`, guide in its `MODULE.md` (landed 2026-12-25; checked in an emulator, not yet on a real phone). Its styles are data in `looks.json`, which the egui side should read too.
1. **Listen:** library, album, artist and playlist pages, search, queue, playback, now playing with lyrics, offline copies, pairing. Keep the current playback service so the car, notification and Bluetooth carry on.
2. **Yours:** Rank in all its modes, thumbs, memories, notes, journal, editing, playlists, library health.
3. **The rest:** Stats, Recaps, Wrapped, Discover, equaliser, crossfade, Play on a device, all settings, welcome tour, plugins.

**State (2026-12-26): built in part, never run on a real phone.** Code: `apps/phone` (Compose) over `native/phone` and `native/client`. Every build runs in an emulator against a made-up library, with pictures that are looked at. What works there: pairing, Home, the library lists, album, artist, era and playlist pages, search, the queue with its lineups, playback, lyrics and settings. Offline copies are built, but the run does not check them. The rows below stay open until they were used on a phone.
Not in it yet from 3.1: reading a QR code, similar artists, the address list, cover pool, credits and suggestions on the album page, reordering a playlist, the wallpaper, the switch for hidden albums on the artist page, Shuffle above the albums, Play above the songs. The car and TurboDroid Auto have not been tried with it.

**Done when:** every row of the checklist is ticked for the phone.

### Step 4: the desktop app
Mostly drawing, because the core and the screens exist by now. Extra work: windows, tray, Discord, installers and updates, moving settings over from Electron.

**It replaces the Electron app on Linux, same name, same updates (owner, 2026-12-26).** Code: `native/desktop` (its README explains the move, the names and the packaging), `apps/electron/src/nativeMove.ts` and `apps/web/src/lib/handover.ts`.
- **Who moves:** 64-bit Linux .deb installs without the server module that are connected to a server and have sent everything. **Who stays on Electron:** Windows (never tried there), AppImages (see "Not explained"), installs that run a server inside the app until the server app can take their data folder over, and installs without any server, whose library exists only in the app.
- **What comes along:** server, token, Cloudflare Access, colour, size, volume, crossfade, equaliser. Songs kept offline do not: the app says so on its first start. The old folder is never touched.
- **The switch:** the owner said yes on 2026-12-27, for the .deb installs. `build.yml` builds the native app with every release (`turbomusic-native-<version>.deb`, list `native-deb-linux.yml` on the `updates` release), and the Electron app of that release offers it to the installs that may move. v2026.12.167 looked at `native-linux.yml`, AppImages too: that file is never published, so 167 first takes one more Electron update. To stop the moving, take `native-deb-linux.yml` off the `updates` release and the native job out of `build.yml`; the way back for one computer is installing an Electron .deb.
- **Not explained:** the AppImage did not start by itself after the move once, in a run on 2026-12-26; the file had been replaced properly. It started every time in the 22 tries after that (the test had by then been changed to close Electron the way a person does). The cause was never found. The test keeps the app's messages (`TM_LOG`) and `TM_TRIES` says how often it tries. Until it is explained or shown to be rare, AppImage installs can be left on Electron.
- **Plays (owner, 2026-12-26: "desktop app should save plays"):** the rules of the web app, in `native/client/src/plays.rs`, used by the phone too: one record for each time a song is left after a second or more, none for going back to the song before. While the server is away they wait on the computer. A song that was on when the app was closed or broke off is written at the next start. Play on a device is on the desktop (`client/src/connect.rs`, not yet on the phone): a song that is handed over is counted where it goes on, not here as well.
- **Checked again as released (2026-12-27, turboui run 52106901491):** both apps under one number, the native app offered to the .deb only, its own update, the way back, and that an AppImage stays and still finds Electron's next update.
- **Checked (2026-12-26, a fresh Ubuntu 24.04 machine without a graphics card, `native/desktop/ci/move.mjs`):** from the released v2026.12.166 as .deb, and as AppImage from a newer Electron build: the move, an own update, the way back, and that installs with a server inside or without any server stay. **Not checked:** a real desktop session with its password question, Wayland, a real graphics card, and an app that may not ask for more rights (NoNewPrivs).
- **Way back:** the last Electron release stays downloadable and opens with everything it had.
- **Not in it yet:** artists, eras, playlists and singles pages, Home, Rank, Stats, recaps, Discover, notes, editing, imports, offline songs, Discord, light mode and the other styles. Editing opens in the web app.

**Shared screens (2026-12-29).** A page is described once in `native/pages` with the engine's `screens` module and drawn by its painter (`native/egui-kit`, `native/egui-paint`, copies that are not edited here; `scripts/screens-gate.mjs` checks). The desktop's Settings was the first, then Tracks and the page of one album (a row's menu is described only when it is asked for). `native/try` draws it on its own, in a window or a browser.

### Step 5: the light node
Replaces the Node.js server, one group of routes at a time, tested by running the same requests against both and comparing the answers. Order: sync and files, then relay and `turbomusic.local`, then health and storage, then imports. Until it is ready, today's server and server app do the job. It can run beside steps 3 and 4.

It should be much smaller than the 73 MB phone server app, most of which is Node itself. That is an expectation, not a measurement.

**Downloading.** A computer node fetches yt-dlp and ffmpeg as separate downloads. Android does not let an app run programs it downloaded, so the phone node app has to ship them inside itself (`youtubedl-android` is the candidate, see `ANDROID_SERVER.md`; nobody has tried it here). That makes the phone node app bigger and unsuitable for Google Play, so it is offered from GitHub. The player stays small and free of all this.

## The look
**Keep it as clean as the trial.** The owner's verdict on the egui trial (2026-12-25): "Glass looks so much better. It's so clean looking", and features should come back without losing that. A new control goes in a menu or on the page it belongs to before it goes on the main screen.

**The bottom dock stays** (owner, 2026-12-25: "a definite want"). On the desktop and the phone, the pages sit in a floating glass dock at the bottom with the player bar above it, as in today's Bottom dock layout. It is the default. The kit already has the parts (`LiquidBottomTabs`). The egui trial has it since test build 4. Keeping things clean never means dropping the dock.

### House rules
Drawn from the owner's feedback notes (the private `turbofeedback` repository, `turbomusic/`) and the trial. Read the newest notes there before building a screen: they say what was asked for and what is still not right.

1. **Same thing, same part.** One list row for every list, one menu, one slider, one filter bar, tweaked per page and never rebuilt. The same goes for Rank: Head to head is the best mode, and the others are variations of it. Differences between pages are the most common complaint in the notes.
2. **No extra boxes.** No card around a cover or a picture that does not need one. Corners that sit next to each other must fit each other.
3. **No extra words or buttons.** No explaining text where the control is clear, and never two buttons that do the same thing. Rarely used actions go in the right-click or long-press menu, which works on every item in every view.
4. **Direct handling.** Drag, swipe, and tap to undo what a tap did. The volume button is the model: a click mutes, dragging it sideways turns it into a slider, and nothing pops out on hover or on a plain click.
5. **Buttons do not move or change size when clicked**, and hover, press and open states work on every one of them. A second click closes what the first one opened.
6. **Motion is wanted**, playful and quick, and closing plays the opening backwards. It never makes anybody wait and never gets in the way of playing. Reduced motion is respected when it is set.
7. **One glass.** Menus, buttons and chips should look like the same glass as the dock, not a darker or flatter kind.
8. **Everything themed:** scroll bars, dates, menus and pickers. No system widgets.
9. **Numbers and icons sit exactly in the middle.** Dates read `12 Mar 2026`. Hide a count that is zero.
10. **Pages remember where they were**, and long lists, votes and ratings never make the app stutter.
11. **Colour is one accent over black or white**, not accent on accent. Light and dark never change the chosen colour.
12. **Settings belong where people would look for them.** Settings gets its own place in the dock.

**Now playing, Liquid Glass.** The owner's reference is Apple Music's full-screen player on macOS. What to take from it:
- **The background is the cover's own colours**, as large, very soft patches across the whole window. No cards or panels on top of it.
- **On this full-screen view only, glass is kept to the few small controls at the edges:** close and mini player at the top left, volume at the top right, the lyrics/queue switch at the bottom right. Play controls, the seek bar and the text sit straight on the background.
- **Two halves on a wide window:** cover, title, seek bar and controls on the left, lyrics on the right. The cover is large, with small corners and a soft shadow.
- **Lyrics are the biggest text on the screen:** bold, left-aligned, the current line white and sharp, the others tinted by the background, fainter and blurred the further away they are, fading out at the top and bottom.
- **A thin seek bar without a handle**, time passed on the left, time left on the right.
- **One tint for everything**, taken from the background, not the app's accent colour.

It is a reference for layout and restraint, with TurboMusic's own icons, fonts and features (thumbs, rating, memories). Our lyrics from LRCLIB are timed by line, so lines can light up but single words cannot. Blurred lines have to stay readable when somebody scrolls through them, and reduced motion and higher contrast need a version without the blur. The other five styles keep their own player.

## Reaching your music
Every library has a short list of addresses. Apps try them and use the first that answers, preferring the local one:
1. `turbomusic.local` at home
2. a Tailscale address
3. the person's own Cloudflare tunnel
4. a Funnel address

**At home.** A Pi or computer node takes port 80 if it is free, giving `http://turbomusic.local`. If something else has port 80 it **offers** to add one small rule to nginx, Caddy or Apache and shows it first. Otherwise, and always on a phone node, the address is `http://turbomusic.local:47813`. Android finds `.local` names from version 12, and not over a VPN.

**The front door** (`turbomusic.prismalite.org`): one static page on free hosting.
- A browser is paired once by QR or link. The addresses are saved only in that browser.
- They travel in the part of the link after `#`, which browsers do not send to the website. Today's `pairLink` uses `?pair=`, which **is** sent, so it must not be reused as it is.
- The page saves addresses, **never the access token**. If the page or domain were ever hijacked, saved tokens would hand over everyone's library.
- **One button, no choosing.** It checks which address answers and goes there. Chrome 142 and later [asks permission once](https://developer.chrome.com/blog/local-network-access) before a website contacts the home network, so the check starts when the person presses the button, with a line saying why. Only if they refuse, or the browser cannot check, does it list the saved addresses to pick from. Test page: <https://turbonzl.github.io/turboui/front-door/> (branch `gh-pages` of `TurboNZL/turboui`). On 2026-12-25 it worked in desktop Chromium 161 against a pretend server, with permission given and refused. Not tested: a phone, a real server, Firefox, Safari.
- **The owner's devices move first:** give the private tunnel its new name, switch every device over, check them, and only then let the public page take the address.

**What the browser version cannot hide:** a browser treats each address as a different website, so the token, library copy and settings are separate for home, Tailscale and tunnel. Plain `http` addresses also cannot use the browser's offline mode. The native apps have neither limit.

**"Use my music away from home"** is a button on the node that sets up Funnel. Tested on 2026-12-25 with a made-up song served from the roost: about 23 Mbps, 618 ms to start on the owner's phone over Wi-Fi, about half that on mobile data. Before building it:
- Test from the owner's Pi and with an hour or more of listening. Tailscale limits Funnel's bandwidth and does not publish the number.
- Say plainly that the address is reachable by anyone, so the token is the only lock. Limit wrong guesses.
- Warn that the device's name goes in a public certificate list for good, and suggest a plain one.
- Tailscale's free plan is for personal use. Check that before selling anything that leans on it.

## Welcome tour
1. **Where is your music?** Pair with a node, set one up here, or look around first.
2. **Setting up a node:** the plain question "should this device keep your music for your other devices?", then a slider for how much space to give, showing what is free and roughly how many songs fit.
3. **Songs that did not fit** show as *not downloaded*, and play when a node that has them is reachable.
4. Offer pairing for the next device with a QR code.

No server words (port, token, relay) unless the person opens the details.

## Keeping it sellable
- **Plugins, not built in:** YouTube downloads in the player, Genius, Spotify, Discord and the OBS widget.
- **Plugins are like mods:** anyone can write one, and the app installs them from any GitHub address. The app treats them all the same and warns that they are not checked.
- **A plugin published by TurboNZL is not an unaffiliated mod.** Spotify's [developer policy](https://developer.spotify.com/policy.md) does not permit commercial use of apps that stream from it, so a Spotify playback plugin made by the seller of a paid app is a real risk. Decide who publishes it before selling, and get proper advice. A new version of the policy takes effect on 7 January 2027. Importing listening history from a file does not use their service and is a separate matter.
- **Google Play is stricter:** an app [may not update itself](https://support.google.com/googleplay/android-developer/answer/16559646?hl=en), and code loaded while running must not break any Play rule. The app can be held responsible for plugins it loads, so a store version may need plugins limited or left out.
- **The updater is one removable piece**, left out of a store build.
- **No GPL code** from TurboDroid Auto or TurboMC. They talk to TurboMusic from outside.
- **Outside contributions** need the contributor's written permission for commercial use.
- **Page plugins** are React components today. In the native apps a plugin describes its page with the shared parts, and its JavaScript runs in the shared plugin engine. That engine is in TurboViewer now and moves to turboengine first.

## Where everything lives
The target is everything the Electron app does, with the calm of the trial (owner, 2026-12-25). This map comes from reading every page, menu, dialog and setting of the web client that Electron shows (`c881ffd`). The phone and the desktop share it. **The owner answered it on 2026-12-26; where this section says otherwise, "The owner's answers" wins.**

### The owner's answers (2026-12-26)
- **Playbar dock:** it is not there at all when no song is loaded. Its volume is a slider that is always open; the button that turns into a slider stays in the full-screen player.
- **Thumbs, rating and memories belong on the playbar** when there is room: thumb down, rating badge, thumb up in one row, and the memories counter stacked above it, both blocks the same width. Where there is no good spot (a phone, a narrow window) thumbs and memories are in the song's menu, thumbs only when that menu was opened from the playbar. The full-screen player has them too.
- **Rating badge:** the web app's badge (`Rating.tsx`, `AvgChip.tsx`: star, number in its band's colour, small count, one size everywhere), never plain text.
- **Full-screen player by hand:** bring over what the web app does: scroll up or swipe up on the playbar opens it, swipe down closes it (`PlayerBar.tsx`, `NowPlaying.tsx`). It follows the finger.
- **Lyrics/queue switch:** the owner asked whether the highlight should flow or snap. Proposal: it flows from one to the other when switching, and fades when the one that is on is pressed again. The owner judges it in the next build.
- **Custom dock:** choosing which pages are in it and their order comes back.
- **Library** as one page with sub-pages: yes, if it is done with care. **Discover and Notes** as shelves on Home: build it, then the owner judges.
- **Left behind on purpose:** agreed, the screensaver included. No side bar, top bar or tool bar layouts, also not later.

#### Lineups and the queue
The owner's own definitions. The web app has them (`lib/queueGroups.ts`, `QueuePage`, `MiniQueue`); the trial and the first phone screens do not.
- A **lineup** is a song or a group of songs from one source. The **queue** is every lineup, in the order they play.
- **Play** makes a lineup the first one, and what was playing waits under it. **Play next** puts a lineup at the front. **Play last** puts it after everything, not after "what I queued".
- Every heading reads **LINEUP · FROM ALBUM: Love Sick**: the kind of source in grey capitals, outside the link. The small queue leaves out the source's name so the heading stays on one line; the full queue shows it.
- Every way of queueing carries its source. Neighbours with the same source are one lineup: "Play next, shuffled" from an artist is one lineup, not one for each song. Moving to another device keeps this.
- Every lineup folds, and has its own Shuffle and Clear. An empty queue is one line.
- Nobody "adds by hand": no "Queued by you", "Added by you", "Playing next", "Then", "Set aside" or "Waiting" anywhere.
- The grouping and the headings are rules, so they belong in `native/core`, with vectors from the web app.

### Four levels
| Level | What belongs there | Test |
|---|---|---|
| **Main screen** | The dock, the player bar, search | Used every time the app is open |
| **Page** | What the page is about, and at most three controls | Used on most visits to that page |
| **Menu** | What can be done to one thing | Long press or right-click on it, the same menu wherever it appears |
| **Settings** | What is chosen once | Nobody needs it while listening |

Something that fits two levels goes in the lower one. Nothing is in two places on one screen. A page shows a feature only when it has something to show: no empty cards, no zeros, no "connect a server first".

### The dock
**Home · Library · Rank · Stats · Settings.** Fourteen pages today become five places. A place appears in the dock in the step that builds it. Holding the dock lets a person put any page of their own in it and set the order, which replaces the two lists under Settings > Appearance > Pages.

| Today | Goes to |
|---|---|
| Home | Home |
| Albums, Artists, Tracks, Singles, Eras, Playlists | **Library**, one page with a row to switch between them. It opens on the last one used |
| Rank | Rank |
| Stats, Recaps, Wrapped, Listening history | **Stats** |
| Discover | Home, as a shelf that opens the full page |
| Notes, journal | Home, as a shelf that opens the full page; a thing's own notes are on its page |
| Health | Library, as an item in its page menu; one line on Home when something new needs attention |
| Queue | The queue button on the player bar, and in the full-screen player. Pressing it again closes it |
| Search | The search field at the top of every page: it searches everything, and narrows the list when on Library |
| Settings | Settings |

### Main screen
| Part | Holds | Does not hold |
|---|---|---|
| **Search** (top) | The field, with the filters as suggestions while typing (`artist:`, `era:`, `before:`, `has:` ...) | Back and forward buttons: the phone has a gesture, the desktop has the mouse buttons and Alt+arrows |
| **Player bar** | Cover, title, artist, play, next, queue; wide windows add previous, the seek bar, the volume slider (always open), and thumbs, rating badge and memories | Info. It is hidden when no song is loaded |
| **Player bar, by hand** | Swipe up or click for the full-screen player, sideways for the next or previous song, hold for the song's menu | |
| **Playing elsewhere** | "Playing on ..." under the title, only while it does | A device button that is always there |

**Full-screen player:** cover, title, seek bar, controls, lyrics or queue, volume, thumbs and rating. Its menu holds the rest: song menu, play on a device, crossfade for this pair, equaliser, lyrics timing. The three-way "controls" switch and "hide these buttons" go: controls fade by themselves while lyrics play and come back on a touch.

### Pages
| Page | On the page | In its menu |
|---|---|---|
| **Home** | Pick up where you left off, recently played, latest additions, one question for the ranking, something new, rediscover, "on this day", a recap when one is ready | Which shelves, and their order |
| **Library lists** | The switch row, sort, the list | Covers or list, show hidden, select several, add, library health |
| **Album** | Cover, title, artist, date, play, shuffle, songs with their discs. Below: other releases, singles, notes | Everything in the album menu below |
| **Artist** | Picture, name, play, shuffle, albums, singles, songs, features. Below: timeline, from the vault, similar artists, notes | Order by date, only one era, artist menu |
| **Era** | Cover, name, dates, play, its albums, singles, playlists and songs, description | Era menu |
| **Playlist** | Cover, name, play, shuffle, entries with their notes; hold and drag to reorder | Add songs, search inside, sync, playlist menu |
| **Rank** | The cards and Skip; Undo after a vote. Later: an "open in Rank" button on the Home question | Mode, which songs to compare, one-handed layout, only songs with audio |
| **Stats** | One period picker, then listening time, top lists, clock, calendar, streaks, history; recaps and Wrapped as covers | Imported files, export, clean up |
| **Stats of one thing** | Plays, time, votes, over time, history | Its own menu |
| **Discover** | The mixes; genres and decades; unfinished albums; artists like yours | New mix, save as playlist |
| **Notes** | The notes, the journal, new note | Sort, category |
| **Health** | What is wrong, worst first, each with its fix | Ignored items, run all checks |

### Menus
One menu for each kind of thing, the same in every list, on its own page and in the player. The first group is always about playing.

| Thing | First level | Second level |
|---|---|---|
| **Song** | Play, Play next, Play last, Add to playlist, Go to, Info and stats, Edit | *Go to:* each album, each artist. *Info and stats:* info, stats page, write a note, rank it, open on Genius (plugin). *Edit:* edit, add to an album, make a single, merge, vault, keep offline, delete. Memories is a counter in the menu |
| **Album** | Play, Shuffle, Play next, Play last, Keep offline, Go to, Info and stats, Edit | *Edit:* edit, songs and discs, order by preference, new release, add files, import (plugin), merge, turn into a single, add to a playlist, vault, hide, delete |
| **Release** | Show, Make default, Edit | *Edit:* edit, add to a playlist, merge a single into it, move to its own album, vault, delete |
| **Artist** | Play, Shuffle, Play next, Play last, Info and stats, Edit | *Edit:* edit, other names, merge, hide |
| **Era** | Play, Shuffle, Stats, Edit | |
| **Playlist** | Play, Shuffle, Play next, Play last, Keep offline, Stats, Edit | *Edit:* edit, merge into, merge from, sync (plugin), delete |
| **Song in the queue** | The song menu, with Remove at the top | |
| **Several at once** | Play, Shuffle, Next, Last, Playlist, Hide, Merge, Delete | Only what works for all of them |
| **Add** (Library's page menu) | Files, album, song, artist, playlist, era, note; imports come from plugins | |

Shuffle is a switch the menu keeps open, as today. "Menu defaults" (what pressing a group does) goes: a group opens, always.

### Dialogs
Editing, merging, importing and deleting open a sheet over the page, one at a time. Every editor has the same shape: picture, names, dates, credits, genres, eras, links, then the rare things folded away. A sheet says what will happen before it happens.

### Settings
Grouped by the question a person has, at most seven groups on the first page. Each setting is one line; a sentence only where the control does not explain itself. Search finds settings too.

| Group | Holds | From today's tab |
|---|---|---|
| **Look** | Style, colour, light or dark, wallpaper, interface size, layout and dock, movement, touch feedback, more looks | Appearance |
| **Playing** | Crossfade, equaliser, playback rules, what a new list does to the old one, what playing a search result does, how the full-screen player opens | Playback & storage |
| **On this device** | Songs kept offline, their quality, the size limit and what makes room, device name | Playback & storage, This app |
| **Your music's home** | Which server, pair another device by code or QR, speed test, server health and storage, relay, a server on this device; address, token and Cloudflare details folded away | Server, This app |
| **Library** | Ratings from votes, stretched rating, vault, genres and roles, release names, other names, default pictures, hidden recaps, clean up singles, backup, library files | Library, Data |
| **Plugins** | Installed ones with their own settings, get more. Spotify, Discord, YouTube and the OBS widget live here | Plugins, Spotify, Server |
| **About** | Version and updates, guides, welcome tour, loading times | Guides, This app |

The desktop adds window buttons and graphics to Look, and the tray to Playing. The phone adds the car player to Playing.

### Left behind on purpose
Each of these has a replacement above or no use in a native app. **The owner can take any of them back.**
- Menu defaults, the full-screen player's controls switch, the pin on the small queue.
- Page order as two lists (hold the dock instead).
- The moving-in card for the old settings folder, and Chromium's graphics start-up options.
- Check ratings: it goes when the TypeScript rating rules go.
- The test switches for the glass kit's menus.
- The screensaver in the full-screen player: nothing in today's app turns it on (owner, 2026-12-26: gone).
- Side bar, top bar and tool bar layouts: only the bottom dock (owner, 2026-12-26).

## Parity checklist
From the pages, settings and server routes in the code. **The build writes the columns Described, Phone and Desktop**, from `native/client/src/parity.rs`; never change them here. A test fails when a row is only in one of the two, so nothing can drop out.

- **Described**: `core` means the shared Rust code says what is there and both apps draw that; `by hand` means each app decides for itself, which is how they drift apart; `—` means no native app has it.
- **missing**, **partly**, **built** (there and through its checks, nobody has used it for real), **used**. The build knows what is described and what is drawn. How well it works, and whether somebody used it, is still a person's word, given in `parity.rs`.
- When a feature is added anywhere, add its row here and its line there in the same commit.

<!-- parity: written by a test, from here -->

77 features. Phone: 0 used, 31 built, 11 partly, 32 missing. Desktop: 5 used, 11 built, 17 partly, 41 missing. Described by the core: 6, partly: 4, drawn by hand in each app: 37.

| What the core describes | Phone | Desktop |
|---|---|---|
| Place in the dock: Home | yes | yes |
| Place in the dock: Library | yes | yes |
| Place in the dock: Rank | yes | missing |
| Place in the dock: Albums | yes | yes |
| Place in the dock: Artists | yes | missing |
| Place in the dock: Tracks | yes | yes |
| Place in the dock: Singles | yes | missing |
| Place in the dock: Eras | yes | missing |
| Place in the dock: Playlists | yes | missing |
| Place in the dock: Queue | yes | yes |
| Place in the dock: Settings | yes | yes |
| Own page: album | yes | yes |
| Own page: artist | yes | missing |
| Own page: era | yes | missing |
| Own page: playlist | yes | missing |
| What can be done: Play | yes | yes |
| What can be done: Shuffle | yes | yes |
| What can be done: PlayLast | yes | yes |
| What can be done: PlayNext | yes | yes |
| What can be done: Keep | yes | missing |
| What can be done: Drop | yes | missing |
| What can be done: ThumbUp | yes | yes |
| What can be done: ThumbDown | yes | yes |
| What can be done: Remember | yes | yes |
| What can be done: Forget | yes | yes |
| What can be done: Go | yes | yes |
| What can be done: Info | yes | missing |
| What can be done: Web | missing | yes |
| What can be done: Unqueue | yes | yes |
| What can be done: Timing | yes | missing |
| What can be done: Resume | yes | yes |
| What can be done: Vote | yes | yes |
| What can be done: Another | yes | yes |
| What can be done: Listen | yes | yes |
| What can be done: Previous | yes | yes |
| What can be done: Toggle | yes | yes |
| What can be done: Next | yes | yes |
| What can be done: Seek | yes | yes |
| What can be done: Volume | missing | yes |
| What can be done: Face | yes | yes |
| What can be done: PlayHere | missing | yes |
| What can be done: SendThere | missing | yes |
| What can be done: PlayBoth | missing | yes |
| What can be done: Control | missing | yes |
| What can be done: Disconnect | missing | yes |
| What can be done: PauseThere | missing | yes |
| In a menu: switch | missing | yes |
| In a menu: counter | missing | yes |
| In a menu: group | missing | yes |
| Part of a page: Resume | yes | yes |
| Part of a page: Shelf | yes | yes |
| Part of a page: Rows | yes | yes |
| Part of a page: Mix | yes | yes |
| Part of a page: Note | yes | yes |
| Part of a page: Duel | yes | yes |
| Part of a page: Blank | yes | yes |

| What a page offers | Phone | Desktop |
|---|---|---|
| Home: resume | page | top |
| Home: recent | page | middle |
| Home: added | page | end |
| Home: empty | page | end |
| Home: something new | page | right |
| Home: rediscover | page | left |
| Home: on this day | page | right |
| Home: last days | missing | missing |
| Home: recap | missing | missing |
| Home: question | page | beside |
| Home: discover | missing | missing |
| Home: notes | page | right |
| Player: close | top | top |
| Player: menu | top | missing |
| Player: cover | middle | middle |
| Player: name | name | name |
| Player: seek | controls | controls |
| Player: previous | controls | controls |
| Player: play | controls | controls |
| Player: next | controls | controls |
| Player: lyrics | foot | foot |
| Player: queue | foot | foot |
| Player: volume | no: the phone has keys for it | top |
| Player: thumbs | name | marks |
| Player: memories | name | marks |
| Player: shuffle rest | queue | controls |
| Player: album | name | controls |
| Player: artist | name | missing |
| Player: lyrics timing | menu | missing |
| Player: device | missing | sound sheet of the player bar |
| Player: crossfade | missing | sound sheet of the player bar |
| Player: equaliser | missing | sound sheet of the player bar |

<!-- parity: to here -->

| Feature | Step | Described | Phone | Desktop | Browser |
|---|---|---|---|---|---|
| **Library** | | | | | |
| Albums, Artists, Eras, Tracks, Singles lists with search chips, sort, covers/list | 3.1 | by hand | built | partly | ☐ |
| Album page: releases, discs, cover pool, credits, vault, suggestions | 3.1 | by hand | partly | partly | ☐ |
| Artist page, era timeline, similar artists | 3.1 | by hand | partly | missing | ☐ |
| Search across everything | 3.1 | by hand | built | partly | ☐ |
| Search filters: artist, album, era, genre, tag, has, before, after, rating | 3.1 | by hand | built | missing | ☐ |
| What lists leave out (hidden, never imported, vault) and the switch that shows it (rule: `library::left_out`) | 3.1 | by hand | built | partly | ☐ |
| Era page | 3.1 | by hand | built | missing | ☐ |
| Playlists that fill themselves from the thumbs | 3.1 | by hand | built | missing | ☐ |
| Song info | 3.1 | by hand | built | missing | ☐ |
| Playlists: songs or albums, mosaics, notes on entries, reordering | 3.1 | by hand | partly | missing | ☐ |
| Playlists synced with Spotify | plugin | — | missing | missing | ☐ |
| Merging playlists into one another | 3.2 | — | missing | missing | ☐ |
| Order an album's songs by preference | 3.2 | — | missing | missing | ☐ |
| Editors for every entity, paste and re-read credits | 3.2 | — | missing | missing | ☐ |
| Merging tracks, albums, artists and releases; duplicates; other versions and pre-releases | 3.2 | — | missing | missing | ☐ |
| Select many, right-click and long-press menus, menu defaults | 3.2 | partly | partly | partly | ☐ |
| Library health: gaps, dates, links, dead videos, audio check | 3.2 | — | missing | missing | ☐ |
| Notes with categories, journal with moods and pins | 3.2 | — | missing | missing | ☐ |
| Hidden items, aliases, genres, roles, release names, default images | 3.2 | — | missing | missing | ☐ |
| Cover pool: every picture kept, one locked as the cover | 3.2 | — | missing | missing | ☐ |
| Release editor: disc names, default release, moving a release to its own album | 3.2 | — | missing | missing | ☐ |
| Loose links between versions of a song, own title per album entry | 3.2 | — | missing | missing | ☐ |
| Clean up loose singles; delete an album or songs with a choice of what goes along | 3.2 | — | missing | missing | ☐ |
| **Playback** | | | | | |
| Play, pause, seek, volume, spinner while loading, next song fetched early | 3.1 | by hand | built | built | ☐ |
| Queue: play next, play last, reorder, set-aside lineups, mini queue | 3.1 | partly | built | built | ☐ |
| Playback rules, shuffle that keeps pairs together | 3.1 | by hand | built | built | ☐ |
| Crossfade, with per-pair length, position and shape | 3.3 | by hand | missing | partly | ☐ |
| Ten-band equaliser and presets | 3.3 | by hand | missing | built | ☐ |
| Now playing, synced lyrics | 3.1 | by hand | built | built | ☐ |
| Media keys, lock screen, notification, Bluetooth | 3.1 | by hand | built | built | ☐ |
| Pick up where you left off after a restart | 3.1 | by hand | built | built | ☐ |
| Lyrics: scroll away and back, tap a line, untimed lyrics, timing correction | 3.1 | by hand | built | partly | ☐ |
| Offline quality (original to 64 kbps), saved copy or stream | 3.1 | by hand | built | missing | ☐ |
| Playing from search: only that song, or all results | 3.1 | by hand | built | partly | ☐ |
| A new list replaces the waiting one or sets it aside | 3.1 | by hand | built | partly | ☐ |
| Offline copies and storage limit | 3.1 | by hand | built | missing | ☐ |
| Play on a device: pull, push, both, remote control | 3.3 | by hand | missing | built | ☐ |
| Spotify devices and Soloist | plugin | — | missing | missing | ☐ |
| **Home** | | | | | |
| Plays go into the listening history, also after being offline or a crash | 3.1 | by hand | built | **used** | ☐ |
| Pick up where you left off, recently played, latest additions | 3.1 | core | built | built | ☐ |
| Something new, rediscover, on this day, the last 30 days | 3.3 | core | partly | partly | ☐ |
| Recap announcements, dismissed on every device | 3.3 | — | missing | missing | ☐ |
| **Ranking** | | | | | |
| Head to head with previews, swipes and keys | 3.2 | core | partly | missing | ☐ |
| Place a song, Albums, Best of three, Best of four, Odd one out, Is it a 10?, Gut check | 3.2 | — | missing | missing | ☐ |
| Choosing which part of the ranking to compare | 3.2 | — | missing | missing | ☐ |
| Home page questions, stretched rating | 3.2 | core | partly | partly | ☐ |
| Thumbs and memories: on the player bar, in its song menu, in the full-screen player | 3.2 | partly | built | **used** | ☐ |
| Taking back the last thumb or memory (desktop: Ctrl+Z) | 3.2 | by hand | built | **used** | ☐ |
| How votes become ratings: preference fit or Elo | 3.2 | — | missing | missing | ☐ |
| One-handed Rank, only songs with audio | 3.2 | core | built | missing | ☐ |
| **Looking back** | | | | | |
| Stats: Overview, Top, Activity, History, Library; stats for one item | 3.3 | — | missing | missing | ☐ |
| Weekly and monthly recaps, Wrapped, share cards | 3.3 | — | missing | missing | ☐ |
| Discover: For you, Genres and decades, Unfinished albums, Artists like yours | 3.3 | — | missing | missing | ☐ |
| Spotify history import, export and manager | 3.3 | — | missing | missing | ☐ |
| **Getting music in** | | | | | |
| Add files and tracks by hand | 3.2 | — | missing | missing | ☐ |
| YouTube import, album finder, missing audio with progress | plugin | — | missing | missing | ☐ |
| Backup, restore, library as files | 3.3 | — | missing | missing | ☐ |
| **App** | | | | | |
| Six styles, colours, light and dark, wallpaper, interface size | 3.1 on | by hand | partly | partly | ☐ |
| Page order and layouts | 3.3 | partly | partly | partly | ☐ |
| The dock: hold it (or Settings) to choose its pages and their order | 3.1 | core | built | **used** | ☐ |
| Pairing by code, link and QR; address list | 3.1 | by hand | partly | partly | ☐ |
| Welcome tour | 3.3 | — | missing | missing | ☐ |
| Plugins page, guides, self-update | 3.3 | by hand | missing | partly | ☐ |
| Server settings: health, storage, relay, update, speed test | 3.3 | — | missing | missing | ☐ |
| Server on this device: install, start, stop | 3.3 | — | missing | missing | ☐ |
| Cloudflare Access service token | 3.1 | by hand | built | built | ☐ |
| Sync: changes waiting, offline and error states, sync now | 3.1 | by hand | built | partly | ☐ |
| Extra looks and newer themes without an app update | 3.3 | — | missing | missing | ☐ |
| Settings page in the seven groups, with search | 3.1 | by hand | partly | partly | ☐ |
| Bitrate shown in song lists | 3.1 | by hand | built | missing | ☐ |
| **One platform only** | | | | | |
| Car: Android Auto browsing, voice, TurboDroid Auto hooks, hiding the own player there | 3.1 | by hand | built | n/a | n/a |
| TurboDroid Auto hooks in detail: play/pause/next/previous, play a song, album, playlist or artist by name, what is playing, library summary for Gemini (opt-in there) | 3.1 | by hand | built | n/a | n/a |
| Vibration feedback | 3.1 | by hand | built | n/a | n/a |
| Taking the Electron app's place: settings, updates, way back | 4 | by hand | n/a | **used** | n/a |
| Discord, tray, window frame, connecting to a server on the same computer | 4 | — | n/a | missing | n/a |
| OBS and KDE now-playing widgets (served by the node) | 5 | — | n/a | missing | ☐ |
| Feedback toolbar: draw on the app and send it (the owner's; a featured plugin for now) | 5 | by hand | built | built | ☐ |

The list was made by reading the code (completed 2026-12-25 from every page, menu and setting of the web client), not by using every screen. Before a platform is called finished, walk through the old app beside it.

## Who does what
| Work | Where | Session |
|---|---|---|
| Compose kit, later the egui kit | turboengine | Big Picture UI calls only |
| Plugin engine | TurboViewer now, turboengine next | The TurboViewer session, before step 3.3 |
| Car player | TurboDroid Auto | turbodroid-auto |
| Core, phone app, desktop app, node | this repository | The TurboMusic session |

Other sessions ask the owner of a shared part for changes and do not fork it.

## Risks
| Risk | What limits it |
|---|---|
| egui cannot match the look or feel | Step 2 finds out before the big spend |
| The new core disagrees with the old one and changes ratings | Shared test files, and a real library compared before anything ships |
| A song is lost when the library is spread out | Never drop the last copy; show songs held in one place only |
| Two versions of every app to look after for months | Old apps get fixes only once the phone app starts |
| Android stops a phone node in the background | Test overnight on the owner's phone before telling anyone it can run all day |
| A small feature is lost on the way | The checklist, and the side-by-side walk through |
