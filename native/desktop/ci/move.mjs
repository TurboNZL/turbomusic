// The move from the Electron app to this one, done for real on a fresh Linux (a CI machine: it installs packages with sudo). What it needs, in FILES:
//   old.deb            the Electron app as it was released (v2026.12.166)
//   bridge.deb/.AppImage   the Electron app of now, its updates pointed at 127.0.0.1:47555, version 2026.12.901
//   native-902.* and native-903.*   this app under the real name with the same address for updates
// Run inside a desktop session (Xvfb, dbus-run-session). Pictures go to SHOTS.
import { spawn, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const FILES = process.env.FILES, SHOTS = process.env.SHOTS, HERE = import.meta.dirname, ROOT = path.join(HERE, '../../..');
const DIR = fs.mkdtempSync('/tmp/move-'), sleep = (s) => new Promise((r) => setTimeout(r, s * 1000));
const sh = (c, o = {}) => execFileSync('bash', ['-c', c], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], ...o }).trim();
let bad = 0;
const check = (what, ok, more = '') => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${ok ? '' : ` ${more}`}`); if (!ok) bad++; };
const until = async (what, f, s = 60) => { const t = Date.now(); let last; while (Date.now() - t < s * 1000) { try { last = await f(); if (last) { check(what, true); return last; } } catch (e) { last = e.message; } await sleep(1); } check(what, false, `after ${s} s: ${JSON.stringify(last)}`); return null; };
const shot = (n) => { try { sh(`ffmpeg -v error -y -f x11grab -i ${process.env.DISPLAY} -frames:v 1 ${SHOTS}/${n}.png`); } catch (e) { console.log('no picture', e.message); } };
const click = (...at) => sh(`python3 ${HERE}/xclick.py ${process.env.DISPLAY.replace(/[:.].*?(\d+).*/, '$1')} ${at.join(' ')}`);

// ---- the home, with a little music
fs.mkdirSync(`${DIR}/home`);
const home = spawn('node', ['--experimental-strip-types', '--disable-warning=ExperimentalWarning', `${ROOT}/packages/server/src/index.ts`], { env: { ...process.env, TURBOMUSIC_DATA_DIR: `${DIR}/home`, TURBOMUSIC_PORT: '47992', TURBOMUSIC_HOST: '127.0.0.1', TURBOMUSIC_TOKEN: 'seedtoken', TURBOMUSIC_MDNS: '0', TURBOMUSIC_UPDATE: '0' }, stdio: 'ignore' });
const H = { Authorization: 'Bearer seedtoken', 'content-type': 'application/json' }, HOME = 'http://127.0.0.1:47992';
await until('the server is there', async () => (await fetch(`${HOME}/api/health`)).ok);
sh(`ffmpeg -v error -y -f lavfi -i sine=330:d=30 -b:a 128k ${DIR}/a.mp3`);
const song = fs.readFileSync(`${DIR}/a.mp3`), hash = createHash('sha256').update(song).digest('hex');
await fetch(`${HOME}/api/files/${hash}`, { method: 'PUT', headers: H, body: song });
const row = (table, id, data) => ({ table, id, updatedAt: 1000, deviceId: 'seed', deleted: false, data }), credits = [{ artistId: 'ar', role: ['Lead artist'] }], ids = ['t0', 't1', 't2'];
await fetch(`${HOME}/api/sync/push`, { method: 'POST', headers: H, body: JSON.stringify({ records: [row('artists', 'ar', { name: 'The Movers' }), row('albums', 'al', { title: 'Boxes', credits, genres: [], cover: null, defaultReleaseId: 'r' }), row('releases', 'r', { albumId: 'al', title: '', cover: null, releaseDate: '2026-03-12', trackIds: ids }), ...ids.map((id, order) => row('tracks', id, { title: `Box ${order + 1}`, credits, genres: [], albums: [{ albumId: 'al', order }], syncWithAlbumCredits: true, file: hash, memories: 0 }))] }) });

// ---- the updates
const feed = `${DIR}/feed`; fs.mkdirSync(feed);
http.createServer((q, r) => { const f = path.join(feed, path.basename(q.url.split('?')[0])); if (!fs.existsSync(f)) { r.writeHead(404); return r.end(); } r.writeHead(200, { 'content-length': fs.statSync(f).size }); fs.createReadStream(f).pipe(r); }).listen(47555, '127.0.0.1');
const publish = (name, version, base) => {
  let y = `version: ${version}\nfiles:\n`, first;
  for (const e of ['AppImage', 'deb']) { const f = `turbomusic-${version}.${e}`; fs.copyFileSync(`${FILES}/${base}.${e}`, `${feed}/${f}`); const b = fs.readFileSync(`${feed}/${f}`), s = createHash('sha512').update(b).digest('base64'); first ??= s; y += `  - url: http://127.0.0.1:47555/${f}\n    sha512: ${s}\n    size: ${b.length}\n`; }
  fs.writeFileSync(`${feed}/${name}`, `${y}path: http://127.0.0.1:47555/turbomusic-${version}.AppImage\nsha512: ${first}\nreleaseDate: '2026-12-26T00:00:00.000Z'\n`);
};
publish('latest-linux.yml', '2026.12.901', 'bridge');
publish('native-linux.yml', '2026.12.902', 'native-902');

// ---- a desktop that asks for a password the way a machine with no password would
fs.mkdirSync(`${DIR}/bin`); fs.writeFileSync(`${DIR}/bin/pkexec`, '#!/bin/sh\nexec sudo "$@"\n', { mode: 0o755 });
const place = (n) => { for (const d of ['cfg', 'data', 'cache']) fs.mkdirSync(`${DIR}/${n}/${d}`, { recursive: true }); fs.mkdirSync(`${DIR}/${n}/run`, { recursive: true, mode: 0o700 }); return { ...process.env, PATH: `${DIR}/bin:${process.env.PATH}`, XDG_CONFIG_HOME: `${DIR}/${n}/cfg`, XDG_DATA_HOME: `${DIR}/${n}/data`, XDG_CACHE_HOME: `${DIR}/${n}/cache`, XDG_RUNTIME_DIR: `${DIR}/${n}/run`, TM_LOG: `${SHOTS}/native.txt` }; };
const desk = (n, more = {}) => { fs.mkdirSync(`${DIR}/${n}/cfg/TurboMusic`, { recursive: true }); fs.writeFileSync(`${DIR}/${n}/cfg/TurboMusic/desktop.json`, JSON.stringify({ gpuMode: 'software', ...more })); };
const start = (bin, env, ...args) => { const log = fs.openSync(`${SHOTS}/log.txt`, 'a'); fs.writeSync(log, `\n==== ${bin}\n`); const c = spawn(bin, ['--remote-debugging-port=9333', '--look-after', '5', ...args], { env, stdio: ['ignore', log, log], detached: true }); c.unref(); return c; };
const quit = async () => { try { const v = await (await fetch('http://127.0.0.1:9333/json/version')).json(), w = new WebSocket(v.webSocketDebuggerUrl); await new Promise((r, j) => { w.onopen = r; w.onerror = j; }); w.send(JSON.stringify({ id: 1, method: 'Browser.close' })); for (let i = 0; i < 15; i++) { await sleep(1); try { await fetch('http://127.0.0.1:9333/json/version'); } catch { return; } } } catch { /* not Electron, or gone */ } };
const running = (what) => sh(`pgrep -f '${what}' || true`).split('\n').filter(Boolean);
// the way a person closes it: the app itself is told, and it writes down what it knows. Its helpers only go after it: all at once, the settings of the last seconds were lost now and then.
const stop = async () => { await quit(); for (const p of [...running('[/]opt/TurboMusic/turbomusic'), ...running('[T]urboMusic.AppImage'), ...running('[.]mount_')]) try { process.kill(+p, 'SIGTERM'); } catch { /* gone */ } await sleep(4); for (const p of [...running('[/]opt/TurboMusic/turbomusic'), ...running('[.]mount_')]) try { process.kill(+p, 'SIGKILL'); } catch { /* gone */ } await sleep(1); };
const page = async (code) => {
  const t = (await (await fetch('http://127.0.0.1:9333/json')).json()).find((x) => x.type === 'page' && x.url.startsWith('http://127.0.0.1'));
  if (!t) throw new Error('no page');
  const w = new WebSocket(t.webSocketDebuggerUrl);
  await new Promise((r, j) => { w.onopen = r; w.onerror = () => j(new Error('no answer')); });
  const a = await new Promise((r) => { w.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id === 1) r(d); }; w.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: code, awaitPromise: true, returnByValue: true } })); });
  w.close();
  if (a.result?.exceptionDetails) throw new Error(a.result.exceptionDetails.exception?.description ?? 'failed');
  return a.result?.result?.value;
};
const connect = () => page(`(() => { const s = JSON.parse(localStorage.getItem('turbomusic.settings') ?? '{}'); Object.assign(s, { serverUrl: '${HOME}', token: 'seedtoken', theme: 'red', uiScale: 0.9, crossfade: 3, eqOn: true, eqBass: 4 }); localStorage.setItem('turbomusic.settings', JSON.stringify(s)); localStorage.setItem('turbomusic.volume', '0.25'); location.reload(); return true; })()`);
const state = () => page('window.turbomusicDesktop.updates.state()');
const json = (f) => JSON.parse(fs.readFileSync(f, 'utf8'));
const version = () => sh('dpkg-query -W -f=\'${Version}\' turbomusic');
const APP = '/opt/TurboMusic/turbomusic';

// ---- 1. the app as it was released, connected to the server
console.log(sh(`sudo apt-get install -y ${FILES}/old.deb 2>&1 | tail -2`));
check('the released app is installed', version() === '2026.12.166', version());
const env = place('deb'); desk('deb');
start(APP, env);
await until('the released app opens', () => page('document.readyState === "complete" && window.turbomusicDesktop.version === "2026.12.166"'));
await connect();
await until('and shows the music', () => page('document.body.innerText.includes("Boxes")'), 40);
shot('1-released'); await stop();

// ---- 2. the bridge: an ordinary update that leaves the settings
console.log(sh(`sudo dpkg -i ${FILES}/bridge.deb 2>&1 | tail -2`));
const left = `${DIR}/deb/cfg/TurboMusic/native.json`;
start(APP, env);
await until('the bridge leaves the settings', () => fs.existsSync(left));
if (fs.existsSync(left)) { const h = json(left); check('with the server, the look and the sound', h.server.token === 'seedtoken' && h.palette === 'red' && h.zoom === 0.9 && h.volume === 0.5 && h.crossfade === 3 && h.bands[0] === 4, JSON.stringify({ ...h, server: '…' })); check('for this user only', (fs.statSync(left).mode & 0o777) === 0o600); }
await until('it finds the native app', async () => { const s = await state(); return s.status === 'ready' && s.version === '2026.12.902'; }, 90);
shot('2-bridge');

// ---- 3. the button: the native app takes its place
await page('window.turbomusicDesktop.updates.install()');
await until('the native app is installed', () => version() === '2026.12.902', 90);
await until('and started by the old one', () => sh(`ss -xl | grep -c '${DIR}/deb/run/turbomusic.sock' || true`) !== '0', 40);
await sleep(4); shot('3-native');
const set = `${DIR}/deb/cfg/turbomusic/settings.json`;
if (fs.existsSync(set)) { const s = json(set); check('it is connected and dressed as before', s.server?.token === 'seedtoken' && s.palette === 'red' && Math.abs(s.zoom - 0.9) < 0.01 && s.crossfade === 3, JSON.stringify({ ...s, server: '…' })); } else check('it is connected and dressed as before', false, 'no settings');
check('the command is there', sh('readlink -f /usr/bin/turbomusic') === APP, sh('ls -l /usr/bin/turbomusic /etc/alternatives/turbomusic 2>&1 || true'));
check('nothing of Electron is left in /opt', sh('ls /opt/TurboMusic') === 'turbomusic', sh('ls /opt/TurboMusic'));
check('one entry in the menu', sh("grep -l 'Name=TurboMusic' /usr/share/applications/*.desktop") === '/usr/share/applications/turbomusic.desktop');
check('the old folder is as it was', fs.existsSync(`${DIR}/deb/cfg/TurboMusic/Local Storage`) && fs.existsSync(`${DIR}/deb/cfg/TurboMusic/desktop.json`));

// ---- 4. it brings itself up to date
publish('native-linux.yml', '2026.12.903', 'native-903');
await stop(); start(APP, env);
await until('it fetches its own update', () => fs.existsSync(`${DIR}/deb/cache/turbomusic/updates/turbomusic-2026.12.903.deb`), 40);
await sleep(8); shot('4-update-ready');
// at zoom 0.9 in the window of 1180x760: the dock's second place, then the button
click('646,717', 'w3'); shot('4-settings');
click(process.env.BUTTON ?? '405,543');
await until('and installs it', () => version() === '2026.12.903', 60);
await until('and starts again', () => sh(`readlink -f /proc/$(pgrep -f '^${APP}' | tail -1)/exe`) === APP, 30);
await sleep(3); shot('5-updated'); await stop();

// ---- 5. the way back
console.log(sh(`sudo apt-get install -y --allow-downgrades ${FILES}/old.deb 2>&1 | tail -1`));
start(APP, env);
await until('the last Electron app still opens with everything', () => page('document.body.innerText.includes("Boxes") && JSON.parse(localStorage.getItem("turbomusic.settings")).theme === "red"'), 60);
shot('6-back'); await stop();

// ---- 6. who must not move
publish('native-linux.yml', '2026.12.902', 'native-902');
console.log(sh(`sudo dpkg -i ${FILES}/bridge.deb 2>&1 | tail -1`));
for (const [name, more, prepare] of [['a server inside', { serverModule: true }, connect], ['no server at all', {}, null]]) {
  const e = place(name.replaceAll(' ', '-')); desk(name.replaceAll(' ', '-'), more);
  start(APP, e);
  await until(`${name}: opens`, () => page('document.readyState === "complete" && !!window.turbomusicDesktop'));
  if (prepare) { await prepare(); await sleep(3); }
  await until(`${name}: looks for updates`, async () => ['none', 'ready', 'downloading'].includes((await state()).status), 60);
  check(`${name}: stays`, (await state()).status === 'none', JSON.stringify(await state()));
  await stop();
}

// ---- 7. the AppImage
sh('sudo dpkg -r turbomusic');
check('taken away, the command goes too', sh('ls /usr/bin/turbomusic /opt/TurboMusic 2>/dev/null || true') === '');
// several times: once it did not start, and nobody knew why
for (const n of Array.from({ length: +(process.env.TM_TRIES || 4) }, (_, i) => i ? `image-${i + 1}` : 'image')) {
  const at = `${DIR}/${n}-app`, app = `${at}/TurboMusic.AppImage`; fs.mkdirSync(at); fs.copyFileSync(`${FILES}/bridge.AppImage`, app); fs.chmodSync(app, 0o755);
  const env2 = place(n); desk(n);
  start(app, env2, '--no-sandbox');
  await until(`${n}: the AppImage opens`, () => page('document.readyState === "complete" && !!window.turbomusicDesktop'), 60);
  await connect();
  await until(`${n}: it finds the native app`, async () => { const s = await state(); return s.status === 'ready' && s.version === '2026.12.902'; }, 90);
  await page('window.turbomusicDesktop.updates.install()').catch(() => null);
  await until(`${n}: the file is the native app now`, () => { const f = fs.readdirSync(at).filter((x) => x.endsWith('.AppImage')); return f.length === 1 && fs.statSync(`${at}/${f[0]}`).size === fs.statSync(`${FILES}/native-902.AppImage`).size; }, 60);
  if (!await until(`${n}: and runs`, () => fs.existsSync(`${DIR}/${n}/cfg/turbomusic/settings.json`), 40)) {
    console.log(sh(`ls -la ${at} ${DIR}/${n}/cfg ${DIR}/${n}/run; ps -eo pid,ppid,stat,lstart,args | grep -i '[t]urbomusic' | cut -c1-200; mount | grep -i appimage; sudo dmesg | tail -5; tail -20 ${SHOTS}/native.txt`));
    console.log(sh(`cd ${at}; timeout 10 ./*.AppImage 2>&1 | head -30 || true`, { env: env2 }));
  }
  await sleep(3); shot(`7-${n}`); await stop();
}

home.kill();
console.log(bad ? `${bad} went wrong` : 'all of it went well');
process.exit(bad ? 1 : 0);
