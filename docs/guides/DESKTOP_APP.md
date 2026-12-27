# Desktop app (Windows and Linux)

The desktop app is TurboMusic in its own window **with its own server inside it**, so a fresh install works with nothing to set up or connect.

## Which download
Every release has three editions of the desktop software. Pick one; you can add or remove the server part later.

| Edition | File name starts with | What it is |
|---|---|---|
| **TurboMusic** | `turbomusic-` | The window, and a library server you can switch on or off (**Settings → This app → server module**). The simplest choice. |
| **Server only** | `turbomusic-server-` | No window: Windows gets a tray app with a setup wizard; Linux gets a service ([server on Linux](DEPLOY_PI.md)). |

The Linux `.deb` (Debian, Ubuntu, Kubuntu) and the `.AppImage` (any distribution) each come in both editions. There is one download. Its server half is optional: the welcome tour offers "On this computer", and Settings → This app can add or remove it later. (The old separate "App only" file is no longer published; installed copies keep working but get no updates, so install `turbomusic-` instead.)

## Install
Download the installer for your system from the newest [release](https://github.com/TurboNZL/turbomusic/releases/latest). Names look like `turbomusic-<version>-<os>-<arch>.<ext>`:
- **Windows:** `turbomusic-<version>.exe`.
- **Linux, Debian/Ubuntu/Kubuntu:** the `.deb` (installs system-wide; double-click it or `sudo apt install ./file.deb`).
- **Linux, the new app:** `turbomusic-native-<version>.deb`, for use with a server. See "The new app for Linux" below.
- **Linux, any distribution:** the `.AppImage` (make it executable and run it; it needs no root and updates itself).

## Your library
- It lives in a folder; **Settings → This app** shows where and lets you change it (the app restarts, and starts empty in the new folder unless you copy the old folder's contents over first). Put it on a big drive: audio you keep offline is stored there too.
- To use a home server instead, enter its address and token in **Settings → Server**. Then this app syncs with that server, and the built-in one only serves the window. The two libraries are separate, so choose one as home (use **Backup** to move a library).
- Music in: **Add → Add audio files**, or **Import from YouTube** (needs yt-dlp and ffmpeg on the computer: `winget install yt-dlp ffmpeg` on Windows, `sudo apt install ffmpeg yt-dlp` on Debian-based Linux).

## The server module
In the full edition the server module is installed. In the app-only edition it is not, until you press **Settings → This app → Install the server module…**; **Remove the server module…** stops it again, and asks whether to keep or delete the library files. The window's own working copy is kept in both cases.

## Updates
- The app checks for a new version when it starts and every few hours (**Settings → This app → Check for updates**).
- **Windows and AppImage:** the update downloads in the background and installs when you press *Restart to update* or close the app.
- **.deb:** installing a package needs your administrator password. The app opens a terminal window that asks for it. If that cannot work on your system it shows a command to run yourself (`sudo apt install /path/to/file.deb`). The AppImage never needs a password.

## Coming from the old name
The app used to be called Music Curator, and an installed copy keeps its settings, library choice and window data in a folder with the old name (`Music Curator`, `Music Curator App` or `Music Curator Server`, in your user's app-data folder). Nothing breaks if you leave it. To move it to the new name, open **Settings → This app → Move to the TurboMusic folder** and press *Move now*. (The Windows server has the same step in its tray menu.) The card lists exactly what will be renamed first. Then:
- Nothing is copied or deleted: the folder is **renamed**, so there is never a second copy of your library.
- The app restarts to do it, because it cannot rename a folder it has open. If a step fails, everything is put back and the card says why.
- A library you keep inside that folder (the default) is found at its new address automatically. A library you put on another drive is not touched.
- The card disappears once it is done. Fresh installs start in the new folder and never see it.

## Window and graphics
- **Settings → This app → Graphics start-up** chooses how the window is painted. "Automatic" tries several ways on its own and remembers the first that gives hardware acceleration. The line above it says what you got.
- Optional theme-drawn window buttons and Discord status are in the same tab ([Discord status](DISCORD.md)).
- Sound keeps playing in the background, and media keys work.

## If something looks wrong
- **"Software rendering"** on a computer with a graphics card: press *Copy graphics report* and look at `features`; if WebGL and OpenGL say enabled, the picture is hardware-accelerated even when the headline says otherwise.
- **Two icons in the launcher (Wayland):** remove stale copies in `~/.local/share/applications/` and reinstall.

## The new app for Linux
On Debian, Ubuntu and Kubuntu the `.deb` moves to a new, native app through the ordinary **Settings → This app → Restart to update**. It is offered when this computer is connected to a server, everything has been sent there, and the app runs no server itself. Windows, the AppImage and all other installs stay as they are.

- **Comes along:** the server connection, colour, size, volume, crossfade and equaliser.
- **Does not come along:** songs kept offline on this computer. They are still on your server.
- **Not in it yet:** ranking, stats, playlists, notes, editing, imports, offline songs and Discord. TurboMusic in the browser has them all.
- **Going back:** install `turbomusic-<version>.deb` from the same release (`sudo dpkg -i turbomusic-<version>.deb; sudo apt install -f`: both apps have the same version number, so `apt install` alone may think there is nothing to do). The old app opens as you left it; its folder is never touched. It will offer the new app again, but only installs it when you press the button.
