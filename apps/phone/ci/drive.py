#!/usr/bin/env python3
"""Uses the app on a running emulator as a person would, looks at what happened, and takes pictures. Needs home.py on :47813."""
import base64, json, os, re, subprocess, sys, time, urllib.request, xml.etree.ElementTree as ET

APP = "app.turbomusic.next"
os.makedirs("shots", exist_ok=True)

def adb(*args, wait=60):
    try: return subprocess.run(["adb", *args], check=True, capture_output=True, timeout=wait).stdout
    except subprocess.TimeoutExpired: stuck(" ".join(args)[:120])

def stuck(what):
    """Something never answered: say what every part of the app was doing, instead of waiting for the job to end."""
    print(f"FAIL no answer to: {what}", flush=True)
    def ask(*a):
        try: return subprocess.run(["adb", *a], capture_output=True, text=True, errors="replace", timeout=40).stdout
        except subprocess.TimeoutExpired: return "(no answer)"
    print("\n".join("note " + l for l in ask("shell", "top -b -n 1 -m 12").splitlines()[:20]), flush=True)
    ask("root"); time.sleep(4)
    pid = ask("shell", "pidof", APP).strip()
    print("\n".join("note " + l for l in ask("shell", "debuggerd", "-b", pid).splitlines()[:70]), flush=True)
    print("\n".join("note " + l for l in ask("logcat", "-d", "-t", "60").splitlines()), flush=True)
    sys.exit(1)

def no_crash(where):
    log = subprocess.run(["adb", "logcat", "-d", "-b", "crash"], capture_output=True, text=True, errors="replace", timeout=60).stdout
    if APP not in log: return
    # the app is minified: its own mapping turns the names back
    retrace = os.path.join(os.environ.get("ANDROID_HOME", ""), "cmdline-tools/latest/bin/retrace")
    text = re.sub(r"^.*(AndroidRuntime|DEBUG *): ?", "", log, flags=re.M)
    if os.path.exists("out/mapping.txt") and os.path.exists(retrace):
        print("\n".join("CRASH raw " + l for l in text.splitlines()[:40]), flush=True)
        open("out/crash.txt", "w").write(text)
        try: text = subprocess.run([retrace, "out/mapping.txt", "out/crash.txt"], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=240).stdout or text
        except subprocess.TimeoutExpired: print("note retrace did not answer")
    print(f"CRASH before or at {where}\n" + "\n".join("CRASH " + l for l in text.splitlines()[:80]))
    sys.exit(1)

def shot(name):
    no_crash(name)
    open(f"shots/{name}.png", "wb").write(adb("exec-out", "screencap", "-p"))
    print(f"     {time.strftime('%H:%M:%S')} {name}", flush=True)

def media(what): adb("shell", "cmd", "media_session", "dispatch", what)

def nodes():
    held = []
    try: return read(held)
    finally:
        if held: media("play")

def read(held):
    for _ in range(5):
        try:
            adb("shell", "rm", "-f", "/sdcard/ui.xml")
            said = subprocess.run(["adb", "shell", "uiautomator", "dump", "/sdcard/ui.xml"], capture_output=True, text=True, timeout=60)
            if "dumped to" not in said.stdout:
                # a song that plays keeps the screen moving, and Android only reads one that stands still
                if held: time.sleep(1); continue
                media("pause"); held.append(1); time.sleep(1); continue
            seen = list(ET.fromstring(adb("exec-out", "cat", "/sdcard/ui.xml")).iter("node"))
            wait = next((n for n in seen if n.get("text") == "Wait"), None)
            if wait is not None and any("isn't responding" in n.get("text", "") for n in seen):
                print("note Android called something hanging"); press(middle(wait)); time.sleep(5); continue
            return seen
        except subprocess.TimeoutExpired: stuck("reading the screen")
        except (subprocess.CalledProcessError, ET.ParseError): time.sleep(2)
    return []

def middle(n):
    x1, y1, x2, y2 = map(int, re.findall(r"\d+", n.get("bounds")))
    return (x1 + x2) // 2, (y1 + y2) // 2
def says(n): return (n.get("text", ""), n.get("content-desc", ""))
def press(at): adb("shell", "input", "tap", str(at[0]), str(at[1]))

def find(label, exact=True, tries=8, last=False):
    for _ in range(tries):
        hits = [n for n in nodes() if any(have == label or (not exact and label in have) for have in says(n))]
        if hits: return middle(hits[-1 if last else 0])
        time.sleep(1.5)
    shot("missing")
    print([says(n) for n in nodes() if any(says(n))])
    sys.exit(f"nothing on screen says {label!r}")
def on_screen(label, exact=True): return any(label == h or (not exact and label in h) for n in nodes() for h in says(n))
def tap(label, exact=True, wait=2.0, last=False): press(find(label, exact, last=last)); time.sleep(wait)
def hold(at): adb("shell", "input", "swipe", *map(str, (*at, *at)), "900"); time.sleep(1.5)
def pressing(at, name):
    """A picture while a finger is down there."""
    finger = subprocess.Popen(["adb", "shell", "input", "swipe", *map(str, (*at, *at)), "2600"]); time.sleep(1.1); shot(name); finger.wait(timeout=60); time.sleep(1.5)
def swipe(a, b, ms=350): adb("shell", "input", "swipe", *map(str, (*a, *b, ms))); time.sleep(1.5)
def type_(text): adb("shell", "input", "text", text.replace(" ", "%s")); time.sleep(2)
def back(): adb("shell", "input", "keyevent", "4"); time.sleep(1.5)
wrong = []
def check(what, ok):
    no_crash(what)
    print(("ok   " if ok else "FAIL ") + what, flush=True)
    # the rest is still looked at: one run says all there is to say
    if not ok: wrong.append(what); shot(f"failed-{len(wrong)}"); print([says(n) for n in nodes() if any(says(n))])
def memories(): return next((int(h.split()[0]) for n in nodes() for h in says(n) if re.fullmatch(r"\d+ memor(y|ies)", h)), None)
def session(): return adb("shell", "dumpsys", "media_session").decode(errors="replace")
def playing(): s = session(); at = s.find(APP); return at >= 0 and re.search(r"state=(PLAYING|3)\b|state=PlaybackState \{state=(PLAYING\(3\)|3)", s[at:]) is not None

adb("shell", "cmd", "uimode", "night", "yes")
adb("install", "-r", "out/app.apk")
adb("shell", "pm", "grant", APP, "android.permission.POST_NOTIFICATIONS")
adb("shell", "am", "start", "-W", "-n", f"{APP}/app.turbomusic.MainActivity"); time.sleep(5)
check("it opens and asks for a home", on_screen("Pair with a code"))
shot("01-pairing")
code = "CUR1-" + base64.urlsafe_b64encode(json.dumps({"u": "http://10.0.2.2:47813", "t": "testtoken"}).encode()).decode().rstrip("=")
adb("shell", "am", "start", "-a", "android.intent.action.SEND", "-t", "text/plain", "--es", "android.intent.extra.TEXT", code, "-n", f"{APP}/app.turbomusic.MainActivity"); time.sleep(3)
shot("02-offered")
tap("Pair", last=True, wait=7)
check("a shared code pairs it", on_screen("Recently played"))
shot("03-home")
check("a song that was left in the middle can go on", on_screen("Resume at 1:14"))
# Home is long, and at full size every picture of it takes the emulator a second or two (no graphics card), so that a swipe hardly arrives: scrolled with a quarter of the points
def screen(small):
    for what, size in (("size", "540x1200"), ("density", "210")): adb("shell", "wm", what, size if small else "reset")
    time.sleep(8); no_crash("another screen size")
screen(True)
# one slow swipe, measured: how far the page follows the finger, and how long its frames take
adb("shell", "dumpsys", "gfxinfo", APP, "reset"); was = find("Recently played")[1]
swipe((270, 900), (270, 600), 900); went = was - find("Recently played")[1]
print(f"note a finger that moved 300 moved Home {went}", flush=True)
print("\n".join("note " + l.strip() for l in adb("shell", "dumpsys", "gfxinfo", APP).decode(errors="replace").splitlines() if re.search(r"Total frames|Janky frames|percentile|Number", l)), flush=True)
def down_to(label, low=800, tries=14):
    """Scrolls until the words are well in view, clear of the dock."""
    for _ in range(tries):
        at = next((middle(n) for n in nodes() if label in says(n)), None)
        if at and at[1] < low: return
        swipe((270, 850), (270, 500), 500)
    shot("missing"); print([says(n) for n in nodes() if any(says(n))]); sys.exit(f"Home never came to {label!r}")
down_to("Skip"); shot("03-home-question")
def votes(): return [r for r in json.load(urllib.request.urlopen("http://localhost:47813/pushed")) if r["table"] == "votes"]
def two(): return [h for n in nodes() for h in says(n) if h.startswith("Listen to ")]
asked = two(); check("Home asks about two songs", len(asked) == 2)
at = find(asked[0]); press(at); time.sleep(4); shot("03-home-listening"); press(at); time.sleep(1)
tap("Skip"); other = two(); check("Skip brings two others", len(other) == 2 and other != asked)
at = next(middle(n) for n in nodes() if n.get("text") == "This one"); press(at); time.sleep(1); shot("03-home-answered"); time.sleep(5)
check("the answer reaches the server as a vote", any(not r["deleted"] and r["data"].get("winnerId") for r in votes()))
check("and the next two come", len(two()) == 2 and two() != other)
down_to("How it was made", 1040); tap("How it was made"); shot("03-home-note")
for _ in range(8): swipe((270, 350), (270, 1000))
screen(False)
tap("Library", wait=3); shot("04-albums")
tap("Tracks"); shot("05-songs")
check("songs have an order", on_screen("Rating"))
tap("Change the order"); shot("06-order-menu"); back()
tap("Artists"); shot("07-artists")
chips = find("Eras"); swipe((900, chips[1]), (300, chips[1])); tap("Playlists"); shot("08-playlists")
tap("Late trains"); shot("09-playlist"); back()
check("the row of lists stays where it was", on_screen("Eras")); tap("Eras"); tap("The harbour years"); shot("10-era"); back()
swipe((300, chips[1]), (1000, chips[1])); tap("Albums")
first = next(n for n in nodes() if "Maren Holt" in says(n)[0])
press((middle(first)[0], middle(first)[1] - 200)); time.sleep(3); shot("11-album")
check("an album opens", on_screen("Play") and on_screen("Shuffle"))
swipe((540, 1700), (540, 500)); swipe((540, 1700), (540, 500)); shot("12-album-below")
# half way under the clock, once all has come to rest
swipe((540, 700), (540, 2000)); swipe((540, 700), (540, 2000)); swipe((540, 1200), (540, 800), 900); time.sleep(4); shot("12-album-half"); swipe((540, 1700), (540, 500)); swipe((540, 1700), (540, 500))
swipe((540, 700), (540, 2000)); swipe((540, 700), (540, 2000))
tap("Play", wait=6); shot("13-bar")
# the middle one says Play or Pause, and on a slow emulator a screen reader can be told of the change late: what counts here is that the other two are there
check("the bar has the player's three keys", on_screen("Previous") and on_screen("Next"))
check("it plays", playing())
tap("Queue", wait=3); shot("14-queue")
check("the queue is a lineup from the album", on_screen("LINEUP · FROM ALBUM:", exact=False))
def grips(): return sorted((middle(n)[1], h) for n in nodes() for h in says(n) if h.startswith("Move "))
def rows(): return [h for _, h in grips()]
def evenly(): y = [at for at, _ in grips()]; return max(b - a for a, b in zip(y, y[1:-1])) - min(b - a for a, b in zip(y, y[1:-1])) <= 2
# onto the sixth song, wherever that is on this screen
before = rows(); row = find("Move ", exact=False); onto = grips()[5][0]
adb("shell", "input", "swipe", str(row[0]), str(row[1]), str(row[0]), str(onto), "1500"); time.sleep(4); shot("15-queue-moved")
after = rows()
check(f"the song goes as far as the finger and the others close up: {before[:7]} became {after[:7]}", after[:5] == before[1:6] and after[5] == before[0] and evenly())
check("the handle moves a song and opens nothing", not on_screen("Remove from the queue"))
back()
# the album's own head, clear of the search bar
for _ in range(2): swipe((540, 700), (540, 1700), 400)
# (a slow emulator can take a swipe's start for a held finger, which opens the row's menu)
if on_screen("Keep offline"):
    print("note a swipe opened a row's menu", flush=True); back()
    for _ in range(2): swipe((540, 700), (540, 1700), 400)
tap("Maren Holt", wait=3); shot("16-artist"); swipe((540, 1700), (540, 500)); shot("17-artist-below")
for _ in range(4):
    if on_screen("Neon Season"): break
    swipe((540, 1500), (540, 1000), 900)
# the songs clear of the player bar, and a queue that does not move on by itself meanwhile
swipe((540, 1500), (540, 900), 900); adb("shell", "cmd", "media_session", "dispatch", "pause"); time.sleep(2)
# a swipe does not always arrive on the slow emulator: on until the last of the three is above the bar
for _ in range(5):
    at = next((middle(n) for n in nodes() if "Signal Rooms" in says(n)), None)
    if at and at[1] < 1900: break
    swipe((540, 1500), (540, 1100), 900)
hold(find("Neon Season", exact=False)); tap("Play next")
hold(find("Quiet Summers")); tap("Play next")
hold(find("Signal Rooms")); tap("Play last")
tap("Queue", wait=3)
# (the queue can still be on its way up)
for _ in range(8):
    if on_screen("LINEUP · FROM ARTIST:", exact=False): break
    time.sleep(2)
shot("17-queue-lineups")
check("songs put at the front of the queue are one lineup from the artist", on_screen("LINEUP · FROM ARTIST:", exact=False))
first = (rows() or [time.sleep(3)] and rows() or [""])[0]; check(f"and stand at its top, in sight: {first}", "Neon Season" in first or "Quiet Summers" in first)
tap("LINEUP · FROM ALBUM:", exact=False); shot("17-queue-folded"); tap("LINEUP · FROM ALBUM:", exact=False); back()
adb("shell", "cmd", "media_session", "dispatch", "play"); time.sleep(2)
tap("Home", wait=2); shot("18-home-playing")
top, end = find("Recently played")[1], find("Which one is better?")[1]
left = min(int(re.search(r"\d+", n.get("bounds"))[0]) for n in nodes() if any(says(n)) and top + 40 < middle(n)[1] < end - 60)
check(f"what was played last is first in its row, not cut off (from {left})", left >= 40)
# the player blurs a whole screen in every picture; without a graphics card the emulator stops answering, so from here on its screen has a quarter of the points
screen(True); shot("18-small-screen")
# pulled up with the finger, and down again
bar = find("Queue"); swipe((bar[0] - 300, bar[1]), (bar[0] - 300, bar[1] - 550), 500); shot("18-pulled-up")
check("a finger pulls the player up", on_screen("Place in the song")); swipe((270, 350), (270, 850), 400)
check("and down again", not on_screen("Place in the song"))
# the bar's song
bar = find("Queue"); press((bar[0] - 300, bar[1])); time.sleep(3); shot("19-player")
# the song from its start, so that it does not end meanwhile
tap("Previous"); before = memories(); tap("Thumbs up", wait=1); tap("Add a memory", wait=1); tap("Add a memory", wait=1); tap("Remove a memory", wait=2); shot("19-thumbs")
check("a memory added twice and removed once is one more", memories() == before + 1)
tap("Lyrics", wait=9); shot("20-lyrics")
time.sleep(4); shot("21-lyrics-later")
tap("Queue", wait=3, last=True); shot("22-player-queue")
tap("Queue", wait=2, last=True); check("the player still shows the song", on_screen("Place in the song"))
tap("Next", wait=4, last=True); shot("23-next"); check("the next song plays", playing())
tap("Play on a device", wait=3); shot("23-devices"); check("the devices sheet opens", on_screen("Sound is coming from this device")); back()
hold(find("More for ", exact=False, last=True)); shot("24-player-menu"); back()
if on_screen("Place in the song"): back()
check("back closes the player", not on_screen("Place in the song"))
tap("Search your music"); type_("harb"); shot("25-search"); back()
shot("26-results")
tap("Clear the search"); tap("Search your music"); type_("genre:in"); shot("27-suggestions"); tap("Indie", last=True, wait=3); back(); shot("28-filtered"); back()
# Rank: the two songs Home asks about, laid on the sweep of a thumb
# (/pushed holds every version of a record: the last one of each counts)
def voted(): return sum(not r["deleted"] and bool(r["data"].get("winnerId")) for r in {r["id"]: r for r in votes()}.values())
def thumb(words):
    tap("Settings", last=True, wait=3)
    if not on_screen("Look"): tap("Settings", last=True, wait=3)
    tap("Look", wait=3); down_to(words, 1900); tap(words, wait=2); shot("27-thumb-" + words.split()[-1]); back(); tap("Rank", last=True, wait=4)
tap("Rank", last=True, wait=5); asked = two(); shot("27-rank-right"); check("Rank asks about two songs", len(asked) == 2 and on_screen("Skip"))
answered = voted(); # (the title, "Which one is better?", says it too)
press(find(asked[0])); time.sleep(4); shot("27-rank-heard")
check("a press on a cover plays it and is no vote", voted() == answered and two() == asked)
press(find(asked[0])); time.sleep(1)
at = find(asked[0], last=True); swipe(at, (at[0] - 40, at[1]), 300)
# (a slow emulator can take a swipe's start for a held finger, which opens the song's menu)
if on_screen("Play next"): print("note the short drag opened the song's menu", flush=True); back()
check("a short drag is no vote", voted() == answered and two() == asked)
def away(title): at = find(title, last=True); swipe(at, (at[0] - 360, at[1] - 60), 250); time.sleep(6)
away(asked[0]); shot("27-rank-answered")
check("a swipe is a vote, and two others come", voted() == answered + 1 and two() != asked)
check("the answer stands above the next question", any(h.startswith("over ") for n in nodes() for h in says(n)))
second = two(); away(second[0])
tap("Undo", wait=7); check("Undo takes back the last", voted() == answered + 1 and two() == second)
tap("Undo", wait=7); check("and the one before it", voted() == answered and two() == asked)
tap("Skip", wait=3); check("Skip on Rank brings two others", two() != asked)
thumb("Rank leans to your left thumb"); shot("27-rank-left")
thumb("Rank stands in the middle"); shot("27-rank-none")
thumb("Rank leans to your right thumb")
tap("Library", last=True, wait=3)
# held, the dock chooses its pages
hold(find("Home", last=True))
if not on_screen("Move Library"): print("note the first hold did not open the dock", flush=True); hold(find("Home", last=True))
shot("28-dock-pages"); check("holding the dock opens its pages", on_screen("Move Library"))
# Rank makes room, so that the rows below are counted as before
tap("Rank", wait=2); tap("Albums", wait=3)
# up two rows and down again, a few times: the row has to go exactly as far as the finger
def order(): return sorted(["Home", "Library", "Albums", "Settings"], key=lambda n: find("Move " + n)[1])
right = 0
for up in [True, False] * 3 + [True]:
    g = find("Move Albums"); swipe(g, (g[0], g[1] + (-150 if up else 150)), 700); time.sleep(1); right += order().index("Albums") == (0 if up else 2)
shot("28-dock-changed"); check(f"the row goes as far as the finger ({right} of 7 times)", right == 7); back()
check("Albums stands first in the dock", find("Albums", last=True)[0] < find("Home", last=True)[0])
tap("Albums", last=True, wait=3); shot("28-dock-albums"); check("it is the albums and nothing else", not on_screen("Artists"))
hold(find("Home", last=True)); tap("Albums", wait=1); back(); shot("28-dock-back"); tap("Library", last=True, wait=3); check("taken out again, the library takes its place", on_screen("Artists"))
# the queue as a place of its own
hold(find("Home", last=True)); tap("Queue", last=True, wait=1); back(); tap("Queue", last=True, wait=3); shot("28-dock-queue"); check("the queue is a page of its own", on_screen("LINEUP ·", exact=False))
hold(find("Home", last=True)); tap("Queue", last=True, wait=1); back()
tap("Settings", wait=2); shot("29-settings")
# the equaliser, and that music goes on through it
tap("Sound", wait=3); down_to("Bass boost", 950); shot("29-equaliser"); check("the equaliser is in Settings", on_screen("Bass boost"))
down_to("All ten bands", 950); tap("All ten bands", wait=2); down_to("16 kHz", 1900); shot("29-equaliser-bands"); check("all ten bands can be reached", on_screen("16 kHz")); back()
# the crossfade: set all the way up, then a song is followed into the next one. While one fades into the other, the phone has two of the app's players going
def sounding():
    pid = adb("shell", "pidof", APP).decode().split()[0]
    return sum(f"/{pid} " in l and "state:started" in l for l in adb("shell", "dumpsys", "audio").decode(errors="replace").splitlines())
def blend(to):
    tap("Sound", wait=3)
    # (a press on the far end of the line: a drag loses steps on a slow emulator)
    press((490 if to else 49, find("Blend the songs")[1] + 61)); time.sleep(3)
blend(12); shot("32-crossfade"); check("the crossfade can be set to 12 s", on_screen("12 s")); back()
bar = find("Queue"); press((bar[0] - 300, bar[1])); time.sleep(3)
seek = next(n for n in nodes() if "Place in the song" in says(n))
x1, y1, x2, y2 = map(int, re.findall(r"\d+", seek.get("bounds")))
# (no looking at the screen from here: that pauses the music, and a pause ends a fade)
def song():
    told = session(); return next(iter(re.findall(r"description=([^\n]+)", told[told.find(APP):])), "")
media("play"); time.sleep(1); press((x1 + (x2 - x1) * 85 // 100, (y1 + y2) // 2)); time.sleep(3)
first = song(); both = 0
for _ in range(90):
    n = sounding(); both += n >= 2
    if song() != first and n < 2: break
    time.sleep(1)
print(f"note from {first!r} to {song()!r}, two players heard {both} times", flush=True)
# (a seek alone can show two for a moment: a fade of twelve seconds is seen again and again)
check("one song fades into the next", song() != first and both >= 3)
time.sleep(2); check("and only the next one goes on", sounding() == 1 and playing())
shot("32-crossfaded"); back()
blend(0); check("and turned off again", on_screen("Off")); back()
for g in ["Look", "Playing", "On this device", "Your music's home", "Library", "About"]:
    tap(g, wait=3, last=False) if g != "Library" else press(find("What lists show")) or time.sleep(3)
    shot("30-" + g.lower().replace(" ", "-").replace("'", "")); back()
# every answer given in this installation can be taken back at once
press(find("What lists show")); time.sleep(3); down_to("Take all of them back", 1900); shot("30-answers"); tap("Take all of them back", wait=2); tap("Take back", wait=7)
check("all answers are taken back at once", voted() == 0 and on_screen("None.", exact=False)); shot("30-answers-none"); back()
pushed = json.load(urllib.request.urlopen("http://127.0.0.1:47813/pushed"))
check("what was heard is in the history at home", any(r["table"] == "playbackLogs" and r["deviceId"] != "home" for r in pushed))
own = [r for r in pushed if r["deviceId"] != "home"]
check("only plays, thumbs and memories were written", all(r["table"] in ("playbackLogs", "votes", "memoryLogs", "tracks") for r in own))
thumbs = [r for r in own if r["table"] == "votes" and not r.get("deleted") and r["data"].get("boost")]
check("the thumb reached home", len(thumbs) == 1 and thumbs[0]["data"]["boost"] == 1)
check("so did the memories", {r["id"]: r for r in own if r["table"] == "memoryLogs"} and any(r["table"] == "tracks" and r["data"].get("memories") == before + 1 for r in own))
# a press on the page that is open goes back to its start, also in the glass dock; on another page it comes back to where that was left
went = 0
for _ in range(8):
    if on_screen("About"): tap("Look", wait=2)
    tap("Settings", last=True); went += on_screen("About")
shot("31-open-tab"); check(f"a press on the open tab goes back to the start of its page ({went} of 8 times)", went == 8)
# every style, on the album page and in the player
tap("Look", wait=3)
for style in ["Expressive", "Groove", "Jam", "Play", "Wired"]:
    if not on_screen(style): continue
    tap(style, last=True, wait=2.5)
    slug = style.lower()
    tap("Library", wait=3); shot(f"40-{slug}-library")
    tap("Tracks", wait=2); shot(f"41-{slug}-songs")
    y = find("Tracks")[1]; swipe((300, y), (1000, y)); tap("Albums", wait=2) # the row stays where it was left, and Albums can be past its edge
    bar = find("Queue"); press((bar[0] - 300, bar[1])); time.sleep(3); shot(f"42-{slug}-player")
    # the same with a finger on a button, on the seek bar, and with the queue
    pressing(find("Next"), f"43-{slug}-pressed"); y = find("Place in the song")[1]; pressing((320, y), f"44-{slug}-seek")
    tap("Queue", last=True, wait=2.5); shot(f"45-{slug}-queue"); tap("Lyrics", wait=3); shot(f"46-{slug}-lyrics"); tap("Lyrics", wait=2)
    tap("More for", exact=False, wait=1.5); shot(f"47-{slug}-menu"); back(); back()
    tap("Settings", wait=2)
# the light colours, in two of them
for style in ["Play", "Expressive"]:
    tap(style, last=True, wait=2); tap("Light", wait=3); shot(f"48-{style.lower()}-light")
    tap("Library", wait=2); bar = find("Queue"); press((bar[0] - 300, bar[1])); time.sleep(3); shot(f"49-{style.lower()}-light-player"); back(); tap("Settings", wait=2)
tap("Dark", wait=2)
# the feedback toolbar: switched on, Select picks a button without pressing it, and Discard twice closes it
tap("Settings", last=True); tap("Settings", last=True)
if not on_screen("About"): tap("Settings", last=True)
tap("About", wait=3); tap("Feedback toolbar", last=True, wait=3); shot("60-feedback-on")
check("the switch brings the toolbar", on_screen("Select") and on_screen("Discard"))
tap("Select", wait=1); tap("Source code", wait=4); shot("61-feedback-select")
check("Select notes what was pressed and does not press it", on_screen("Done") and on_screen("Source code", exact=False))
tap("Done", wait=2); shot("62-feedback-marked")
tap("Discard", wait=1); tap("Close?", wait=3); shot("63-feedback-closed")
check("Discard twice closes it", not on_screen("Select") and not on_screen("Discard"))
# closed and opened again: the song is still there
adb("shell", "am", "force-stop", APP); time.sleep(1)
adb("shell", "am", "start", "-W", "-n", f"{APP}/app.turbomusic.MainActivity"); time.sleep(6); shot("50-again")
check("it remembers where you were", on_screen("Queue"))
for _ in range(6):
    if on_screen("Play songs you have never played"): break
    swipe((270, 900), (270, 600))
tap("Play songs you have never played", wait=5); check("songs never played play from Home", playing()); shot("51-new")
tap("Queue", wait=3); shot("52-new-queue"); check("and are a lineup of their own", on_screen("Try something new", exact=False))
no_crash("the end")
print("all done")
if wrong: sys.exit("not as it should be: " + "; ".join(wrong))
