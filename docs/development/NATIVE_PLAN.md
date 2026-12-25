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
1. **The existing apps keep working and keep releasing** until their replacement has parity.
2. **The sync API stays the same.** New players talk to the current server, and a new node serves the current apps, so nobody has to switch everything at once.
3. **Same records, same ids.** No conversion of anyone's library. Unknown fields in a record are kept and passed on, so an older app cannot erase what a newer one wrote.
4. **New native apps install beside the old ones**, with a temporary app id, until the owner says to swap. Test builds go on `TurboNZL/turboui` releases, never on TurboMusic's.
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

**Verdict (owner, 2026-12-25, test build 4): egui is approved.** "It feels so nice to use i love it." Glass, sound, scrolling, lyrics, the full-screen player and full motion were all fine on their own Kubuntu computer. Step 3 may start. Still to fix in the trial: a library that seems not to finish loading, panels that stay open under others, a stray line on a round button, glassier buttons and menus, and the volume button.

**State (2026-12-25): built, waiting for the owner's verdict.** Code: `native/turbomusic-trial` on turboui's `claude/turbomusic-desktop-trial` (its README has the measurements and what was checked how). Test build: release `turbomusic-egui-trial-4` on `TurboNZL/turboui`, Linux x86_64. It uses this repository's `native/core` for the library, the queue and the ratings, reads the kit's `looks.json`, and only reads from a server.
- Sound: all six formats, gapless, crossfade, the equaliser and jumps in a streamed song pass their tests. Opus goes through `symphonia-adapter-libopus`. M4A is AAC-LC only (no HE-AAC).
- Typing, right-click and keyboard menus, dragging in the queue and media keys (MPRIS) worked in real X11 and Wayland windows or scripted runs. Every control has a name in the screen reader tree; no real screen reader was run.
- Against Electron 2026.12.162, both drawn in software, 5,000 made-up songs: library on the screen 0.26 s against 0.72 s; memory with the album list open 239 MB against 554 MB. The trial does far less, so expect the gap to shrink.
- The owner tried it on Kubuntu: the glass looks good and clean, the sound is right on a real sound card, and scrolling is smooth but was a little slow (a wheel step was too short; changed in test build 3). The verdict on egui itself is still open.
- Test build 4 adds the glass dock (Albums, Songs, Queue) and the full-screen player with timed lyrics, both from "The look". Drawn in software here at 907x573 points and 1.5x: about 25 pictures a second in the player, 22 ms each, 0 when paused. Whether it is smooth on a graphics card is for the owner to see. The lyrics request makes the server write nothing; it asks LRCLIB and keeps the answer in memory.

**What worked here and belongs in the phone and desktop apps (2026-12-25).** Measured with a made-up library of 464,297 records (400,000 of them plays) behind a 60 ms, 2.5 MB/s link; the owner is often on Tailscale. First start: albums after 1.0 s instead of 72.6 s. Later starts: 0.6 s instead of 5.9 s, and 546 MB of memory instead of 2.9 GB.
- **Save every page as it arrives, in one transaction with its cursor** (SQLite). Closing half way loses nothing, and the next start goes on from there. Do not write one large file at the end.
- **Show albums as soon as there are any**, then renew the list while the rest arrives. A renewed list never plays its entrance again and never jumps: the album that was looked at stays where it is.
- **Do not load plays to show albums.** Read only the tables a page needs; plays are read when Stats or Home asks. Rebuild only when a table that is shown has changed.
- **Small covers of their own** (256 px) on disk beside the originals. Those on the screen come first, then a screen and a quarter ahead in the direction of the scroll and half a screen behind; what has scrolled away is no longer asked for. Reading from disk and fetching have separate threads. While the page moves, at most two covers a frame go to the graphics card.
- **A mouse wheel step is 120 points on desktop**, as in Chromium and so the Electron app (measured), eased, and independent of the interface size. Count the steps the desktop sends, so that its scroll speed setting counts.
- **Round icons:** a closed path whose last point lies on its first makes long spikes at some positions and sizes. Drop such points; test each icon at many places and sizes. This is for the egui kit; Compose draws its paths itself.
- **Loading times the owner can read and copy** (Settings), without names or addresses: saved copy found, read, put together, first albums, server waiting and saving.
- Worth doing on the server (not done): compress the answers of `/api/sync/pull`, and let a client ask for some tables first. Records come in the order they last changed, so the first albums can sit behind a lot of plays.

### Step 3: the phone app
The Compose kit is ready: turboengine module `compose-kit`, package `turbonzl.kit`, guide in its `MODULE.md` (landed 2026-12-25; checked in an emulator, not yet on a real phone). Its styles are data in `looks.json`, which the egui side should read too.
1. **Listen:** library, album, artist and playlist pages, search, queue, playback, now playing with lyrics, offline copies, pairing. Keep the current playback service so the car, notification and Bluetooth carry on.
2. **Yours:** Rank in all its modes, thumbs, memories, notes, journal, editing, playlists, library health.
3. **The rest:** Stats, Recaps, Wrapped, Discover, equaliser, crossfade, Play on a device, all settings, welcome tour, plugins.

**Done when:** every row of the checklist is ticked for the phone.

### Step 4: the desktop app
Mostly drawing, because the core and the screens exist by now. Extra work: windows, tray, Discord, installers and updates, moving settings over from Electron.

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

## Parity checklist
From the pages, settings and server routes in the code. **P** phone, **D** desktop, **B** browser on the shared core. Tick a box only when it has been used on that platform, not when it compiles. When a feature is added anywhere, add its row in the same commit.

| Feature | Step | P | D | B |
|---|---|---|---|---|
| **Library** | | | | |
| Albums, Artists, Eras, Tracks, Singles lists with search chips, sort, covers/list | 3.1 | ☐ | ☐ | ☐ |
| Album page: releases, discs, cover pool, credits, vault, suggestions | 3.1 | ☐ | ☐ | ☐ |
| Artist page, era timeline, similar artists | 3.1 | ☐ | ☐ | ☐ |
| Search across everything | 3.1 | ☐ | ☐ | ☐ |
| Playlists: songs or albums, mosaics, notes on entries, reordering | 3.1 | ☐ | ☐ | ☐ |
| Playlists synced with Spotify | plugin | ☐ | ☐ | ☐ |
| Editors for every entity, paste and re-read credits | 3.2 | ☐ | ☐ | ☐ |
| Merging tracks, albums, artists and releases; duplicates; other versions and pre-releases | 3.2 | ☐ | ☐ | ☐ |
| Select many, right-click and long-press menus, menu defaults | 3.2 | ☐ | ☐ | ☐ |
| Library health: gaps, dates, links, dead videos, audio check | 3.2 | ☐ | ☐ | ☐ |
| Notes with categories, journal with moods and pins | 3.2 | ☐ | ☐ | ☐ |
| Hidden items, aliases, genres, roles, release names, default images | 3.2 | ☐ | ☐ | ☐ |
| **Playback** | | | | |
| Play, pause, seek, volume, spinner while loading, next song fetched early | 3.1 | ☐ | ☐ | ☐ |
| Queue: play next, play last, reorder, set-aside lineups, mini queue | 3.1 | ☐ | ☐ | ☐ |
| Playback rules, shuffle that keeps pairs together | 3.1 | ☐ | ☐ | ☐ |
| Crossfade, with per-pair length, position and shape | 3.3 | ☐ | ☐ | ☐ |
| Ten-band equaliser and presets | 3.3 | ☐ | ☐ | ☐ |
| Now playing, synced lyrics, screensaver | 3.1 | ☐ | ☐ | ☐ |
| Media keys, lock screen, notification, Bluetooth | 3.1 | ☐ | ☐ | ☐ |
| Pick up where you left off after a restart | 3.1 | ☐ | ☐ | ☐ |
| Offline copies and storage limit | 3.1 | ☐ | ☐ | ☐ |
| Play on a device: pull, push, both, remote control | 3.3 | ☐ | ☐ | ☐ |
| Spotify devices and Soloist | plugin | ☐ | ☐ | ☐ |
| **Ranking** | | | | |
| Head to head with previews, swipes and keys | 3.2 | ☐ | ☐ | ☐ |
| Place a song, Albums, Best of three, Best of four, Odd one out, Is it a 10?, Gut check | 3.2 | ☐ | ☐ | ☐ |
| Choosing which part of the ranking to compare | 3.2 | ☐ | ☐ | ☐ |
| Home page questions, thumbs, memories, stretched rating | 3.2 | ☐ | ☐ | ☐ |
| **Looking back** | | | | |
| Stats: Overview, Top, Activity, History, Library; stats for one item | 3.3 | ☐ | ☐ | ☐ |
| Weekly and monthly recaps, Wrapped, share cards | 3.3 | ☐ | ☐ | ☐ |
| Discover: For you, Genres and decades, Unfinished albums, Artists like yours | 3.3 | ☐ | ☐ | ☐ |
| Spotify history import, export and manager | 3.3 | ☐ | ☐ | ☐ |
| **Getting music in** | | | | |
| Add files and tracks by hand | 3.2 | ☐ | ☐ | ☐ |
| YouTube import, album finder, missing audio with progress | plugin | ☐ | ☐ | ☐ |
| Backup, restore, library as files | 3.3 | ☐ | ☐ | ☐ |
| **App** | | | | |
| Six styles, colours, light and dark, wallpaper, interface size | 3.1 on | ☐ | ☐ | ☐ |
| Page order and layouts | 3.3 | ☐ | ☐ | ☐ |
| Pairing by code, link and QR; address list | 3.1 | ☐ | ☐ | ☐ |
| Welcome tour | 3.3 | ☐ | ☐ | ☐ |
| Plugins page, guides, self-update | 3.3 | ☐ | ☐ | ☐ |
| Server settings: health, storage, relay, update | 3.3 | ☐ | ☐ | ☐ |
| **One platform only** | | | | |
| Car: Android Auto browsing, voice, TurboDroid Auto hooks | 3.1 | ☐ | n/a | n/a |
| TurboDroid Auto hooks in detail: play/pause/next/previous, play a song, album, playlist or artist by name, what is playing, library summary for Gemini (opt-in there) | 3.1 | ☐ | n/a | n/a |
| Vibration feedback | 3.1 | ☐ | n/a | n/a |
| Discord, tray, window frame, GPU choice | 4 | n/a | ☐ | n/a |
| OBS and KDE now-playing widgets (served by the node) | 5 | n/a | ☐ | ☐ |

The list was made by reading the code, not by using every screen. Before a platform is called finished, walk through the old app beside it.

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
