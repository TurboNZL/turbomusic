#!/usr/bin/env python3
"""A made-up home for the app to talk to: a library nobody owns, with sound and covers made by ffmpeg. Speaks the few words of the server's language the app
uses (packages/server is the real one). Everything pushed to it is kept in memory and can be read at /pushed. Port 47813, token `testtoken`."""
import colorsys, hashlib, json, os, random, subprocess, sys, tempfile, threading, time, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

random.seed(7)
TOKEN = "testtoken"
files, records, pushed = {}, [], []
work = tempfile.mkdtemp()

def keep(path):
    b = open(path, "rb").read()
    h = hashlib.sha256(b).hexdigest()
    files[h] = b
    return h

def ffmpeg(name, *args):
    out = os.path.join(work, name)
    subprocess.run(["ffmpeg", "-v", "error", "-y", *args, out], check=True)
    return keep(out)

def ink(h, s, v):
    return "0x%02x%02x%02x" % tuple(int(c * 255) for c in colorsys.hsv_to_rgb(h % 1, s, v))

def cover(n):
    h = n * 0.137
    kind = ["linear", "radial", "circular", "spiral"][n % 4]
    return ffmpeg(f"c{n}.jpg", "-f", "lavfi", "-i", f"gradients=s=700x700:n=4:type={kind}:seed={n + 1}:c0={ink(h, .85, .95)}:c1={ink(h + .12, .7, .5)}:c2={ink(h + .5, .6, .9)}:c3={ink(h + .3, .9, .3)}", "-frames:v", "1", "-q:v", "3")

def sound(n):
    return ffmpeg(f"s{n}.mp3", "-f", "lavfi", "-i", f"sine=f={220 + 55 * n}:d={150 + 20 * n}", "-af", "tremolo=f=2:d=0.6,volume=0.2", "-b:a", "192k")

COVERS = [cover(n) for n in range(24)]
SOUNDS = [sound(n) for n in range(4)]

def row(table, id, **data):
    records.append({"table": table, "id": id, "updatedAt": 1000 + len(records), "deviceId": "home", "deleted": False, "data": data})

ARTISTS = ["Maren Holt", "The Paper Lanterns", "Ivo Castellan", "Nightferry", "Sable & Finch", "Ólafur Brandt", "June Okafor", "Glass Harbour"]
WORDS = "Winter Signal Harbour Velvet Morning Paper Copper Distant Hollow Silver Static Garden Northern Quiet Electric Marble Ember Tidal Neon Violet".split()
THINGS = "Lights Season Rooms Letters Weather Arcade Motel Ghosts Rivers Machines Parade Kingdom Radio Summers Gravity Stations Mirrors Wolves Engines Maps".split()
def name(): return f"{random.choice(WORDS)} {random.choice(THINGS)}"

for n, a in enumerate(ARTISTS):
    row("artists", f"ar{n}", name=a, image=COVERS[(n * 5) % 24], aliases=["M. Holt"] if n == 0 else [])
songs = []
for n in range(36):
    a, b = f"al{n}", n % len(ARTISTS)
    credits = [{"artistId": f"ar{b}", "role": ["Lead artist"]}] + ([{"artistId": f"ar{(b + 1) % 8}", "role": ["Lead artist"]}] if n % 9 == 4 else [])
    ids = [f"t{n}-{s}" for s in range(9 + n % 5)]
    year = 2008 + n % 18
    row("albums", a, title=name(), credits=credits, genres=["Indie", "Electronic"][: 1 + n % 2], cover=COVERS[n % 24], coverPicked=True, defaultReleaseId=f"r{n}",
        **({"discs": [{"trackId": ids[0], "name": ""}, {"trackId": ids[5], "name": ""}]} if n == 3 else {}))
    row("releases", f"r{n}", albumId=a, title="", cover=None, releaseDate=f"{year}-0{1 + n % 9}-1{n % 10}", trackIds=ids[:8] if n % 6 == 0 else ids)
    if n % 6 == 0:
        row("releases", f"d{n}", albumId=a, title="Deluxe edition", cover=COVERS[(n + 7) % 24], releaseDate=f"{year + 1}-03-04", trackIds=ids)
    for s, t in enumerate(ids):
        row("tracks", t, title=name() if s % 7 != 3 else name() + " and everything that came after the long night", credits=credits, genres=[], albums=[{"albumId": a, "order": s}], syncWithAlbumCredits=True,
            file=None if s == 6 and n % 4 == 1 else SOUNDS[(n + s) % 4], initialRating=None, memories=s % 3, spotifyUrl=None, sourceSeconds=150 + 20 * ((n + s) % 4))
        songs.append(t)
for n in range(8):
    row("tracks", f"s{n}", title=name(), credits=[{"artistId": f"ar{n % 3}", "role": ["Lead artist"]}, {"artistId": f"ar{n % 3 + 3}", "role": ["Featured artist"]}], genres=["Indie"], albums=[], syncWithAlbumCredits=False, cover=COVERS[(n * 3 + 1) % 24], releaseDate=f"{2012 + n}-06-0{n + 1}", file=SOUNDS[n % 4], initialRating=None, memories=0, spotifyUrl=None)
for v in range(3000):
    x, y = random.sample(songs, 2)
    row("votes", f"v{v}", trackAId=x, trackBId=y, winnerId=min(x, y), isEqual=False, timestamp=1000 + v)
row("votes", "up", trackAId="t0-1", trackBId="", winnerId="t0-1", boost=True, isEqual=False, timestamp=9000)
row("playlists", "pl0", name="Late trains", description="For the last hour of the day.", trackIds=random.sample(songs, 14), trackNotes={}, createdAt=5)
row("playlists", "pl1", name="Kitchen", trackIds=random.sample(songs, 30), createdAt=6)
row("eras", "er0", name="The harbour years", description="", albumIds=["al0", "al8", "al16"], trackIds=["s0"], playlistIds=["pl0"], **{"from": "2008-01-01", "to": "2014-01-01"})
row("groups", "g0", name="How it was made", description="Recorded in a boathouse over one long winter, with the windows open. " * 6, type="note")
row("groupMembers", "gm0", groupId="g0", entityType="album", entityId="al0")
for p in range(12):
    row("playbackLogs", f"019b0000-000{p:x}-7000-8000-000000000000", trackId=f"t{p * 3}-0", timestamp=1790000000000 + p * 1000000, duration=140, length=150, sourceType="album", sourceId=f"al{p * 3}", isSkip=False)

# a song that was left in the middle, and one that was heard on this day three years ago
then = time.localtime(); then = int(time.mktime((then.tm_year - 3, then.tm_mon, min(then.tm_mday, 28) if then.tm_mon == 2 else then.tm_mday, 12, 0, 0, 0, 0, -1)) * 1000)
row("playbackLogs", "01800000-0000-7000-8000-000000000000", trackId="t20-1", timestamp=then, duration=140, length=150, isSkip=False)
row("playbackLogs", "019b0000-00ff-7000-8000-000000000000", trackId="t33-2", timestamp=1790000900000 + 12 * 1000000, duration=74, length=150, sourceType="album", sourceId="al33", isSkip=True)

LINES = ["I left the harbour with the lights still on", "You said the tide would know my name", "", "And every window in the town was gold", "And every window in the town was gold",
         "So hold the line until the morning comes", "Hold it for me", "The radio plays what we never said", "Static and summer, salt and thread", "Oh, let it run", "Let it run until the river sleeps", "And I will find the road you keep"]
LYRICS = "\n".join("[%02d:%05.2f] %s" % (t // 60, t % 60, LINES[n % 12]) for n, t in enumerate(x * 3.4 + 1 for x in range(44)))

class Home(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def say(self, code, body=b"", kind="application/json", more={}):
        if not isinstance(body, bytes): body = json.dumps(body).encode()
        self.send_response(code)
        for k, v in {"Content-Type": kind, "Content-Length": str(len(body)), **more}.items(): self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD": self.wfile.write(body)
    def good(self):
        if self.headers.get("Authorization") == "Bearer " + TOKEN: return True
        self.say(401, {"error": "unauthorized"}); return False
    def do_GET(self):
        u = urlparse(self.path); q = {k: v[0] for k, v in parse_qs(u.query).items()}
        if u.path == "/pushed": return self.say(200, pushed)
        if not self.good(): return
        if u.path == "/api/status": return self.say(200, {"cursor": len(records)})
        if u.path == "/api/sync/pull":
            since, most = int(q.get("since", 0)), int(q.get("limit", 500))
            some = records[since:since + most]
            return self.say(200, {"records": some, "cursor": since + len(some)})
        if u.path == "/api/lyrics":
            return self.say(200, {"lyrics": {"synced": LYRICS} if len(q.get("title", "")) % 4 else {"plain": "\n".join(LINES)}})
        b = files.get(u.path.removeprefix("/api/files/"))
        if b is None: return self.say(404)
        kind = "image/jpeg" if b[:2] == b"\xff\xd8" else "audio/mpeg"
        r = self.headers.get("Range", "")
        if r.startswith("bytes="):
            a, _, z = r[6:].partition("-")
            a, z = int(a or 0), min(int(z) if z else len(b) - 1, len(b) - 1)
            return self.say(206, b[a:z + 1], kind, {"Content-Range": f"bytes {a}-{z}/{len(b)}", "Accept-Ranges": "bytes"})
        self.say(200, b, kind, {"Accept-Ranges": "bytes"})
    do_HEAD = do_GET
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if not self.good(): return
        if not self.path.startswith("/api/sync/push"): return self.say(404)
        new = json.loads(body)["records"]; records.extend(new); pushed.extend(new)
        self.say(200, {"applied": len(new), "cursor": len(records)})

print(len(records), "records", len(files), "files", flush=True)
ThreadingHTTPServer(("0.0.0.0", int(sys.argv[1]) if len(sys.argv) > 1 else 47813), Home).serve_forever()
