# TurboMusic native plan

Written 2026-12-25 from the owner's decisions in the planning chat and a read of the code at `464a5de`. Nothing here is built unless it says so. Update this file when a step lands or a decision changes; keep the parity checklist honest.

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

## Open questions, and what to assume until answered
Work can start on these assumptions. None of them affects step 1.

| # | Question | Assume for now |
|---|---|---|
| 1 | Does one device hold the whole library, or can it be spread over several? | One "home" node holds everything; the others keep a part (how relays work today) |
| 2 | Can several people in a house each have their own library and ratings? | One library per node, but every record store carries a library id so more can be added |
| 3 | Should a phone node download from YouTube by itself? | No. A computer node does it, and a phone node asks one |
| 4 | Can the first desktop version ship with Liquid Glass only? | Yes, the other five follow |
| 5 | Spotify playback in a version that is sold? | Left out of the sold version (see "Keeping it sellable") |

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
| `ratings` | Elo, vote replay, 0-10 rating | `core/elo.ts`, `core/preference.ts`. **Test file exists:** `packages/core/test/ratings.vectors.json` |
| `queue` | Queue, parked lineups, playback rules, crossfade choice | `core/queue.ts`. The phone has a second copy in Kotlin (`QueueBrain.kt`, `NativeQueue.kt`), which this ends |
| `sync` | Records, which one wins, cursor, outbox | `core/sync.ts` |
| `library` | Entities, derived titles, covers, credits, search, filters, sorting | `core/model.ts`, `web/src/lib/{library,filters,listSort,entities,covers}.ts` |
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

### Step 2: a small desktop trial
A throwaway-sized egui app: one album list, one player bar in Liquid Glass, real sound, media keys. It answers the risky questions early:
- Does Liquid Glass look right and stay smooth in egui?
- Sound: gapless, crossfade up to 12 seconds, the ten-band equaliser, seeking in a streamed song. Downloads are stored as MP3; uploaded files can also be M4A, Opus, OGG, FLAC or WAV. Symphonia, the usual Rust decoder, has no Opus of its own and needs an adapter.
- Typing, right-click menus, dragging, screen readers.
- Memory and start time, measured against the Electron app.

**Done when:** the owner has used it and said yes to egui. If not, stop and rethink before step 4.

### Step 3: the phone app
Needs the Compose kit in turboengine first (it is still in TurboKeep).
1. **Listen:** library, album, artist and playlist pages, search, queue, playback, now playing with lyrics, offline copies, pairing. Keep the current playback service so the car, notification and Bluetooth carry on.
2. **Yours:** Rank in all its modes, thumbs, memories, notes, journal, editing, playlists, library health.
3. **The rest:** Stats, Recaps, Wrapped, Discover, equaliser, crossfade, Play on a device, all settings, welcome tour, plugins.

**Done when:** every row of the checklist is ticked for the phone.

### Step 4: the desktop app
Mostly drawing, because the core and the screens exist by now. Extra work: windows, tray, Discord, installers and updates, moving settings over from Electron.

### Step 5: the light node
Replaces the Node.js server, one group of routes at a time, tested by running the same requests against both and comparing the answers. Order: sync and files, then relay and `turbomusic.local`, then health and storage, then imports. Until it is ready, today's server and server app do the job. It can run beside steps 3 and 4.

It should be much smaller than the 73 MB phone server app, most of which is Node itself. That is an expectation, not a measurement.

yt-dlp, ffmpeg and Soloist stay separate downloads that a computer node runs. The node never contains them.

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
- It cannot quietly test which address works. Chrome 142 and later [asks permission](https://developer.chrome.com/blog/local-network-access) before a website contacts the home network. Plan for two buttons, *At home* and *Away*, remembering the last choice.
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
- **Plugins, not built in:** YouTube downloads, Genius, Spotify, Discord and the OBS widget. Google Play [forbids an app updating itself](https://support.google.com/googleplay/android-developer/answer/16559646?hl=en), and code downloaded while running must still follow every Play rule, so **moving something into a plugin does not by itself make it allowed in a store version**.
- **Spotify:** its [developer policy](https://developer.spotify.com/policy.md) does not permit commercial use of apps that stream from it. Importing listening history from a file does not use their service and is a separate matter. Read the policy again before selling; a new version takes effect on 7 January 2027.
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
| Two versions of every app to look after for months | Old apps get fixes only once the phone app starts |
| Android stops a phone node in the background | Test overnight on the owner's phone before telling anyone it can run all day |
| A small feature is lost on the way | The checklist, and the side-by-side walk through |
