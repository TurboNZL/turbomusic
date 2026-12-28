// The server package as a person gets it: installed on a Linux with systemd, over the last release and from nothing, by hand and from the app. A CI machine: it uses sudo.
//   node --experimental-strip-types apps/electron/ci/server-deb.mjs <new .deb> <its version> [<the .deb of a release>]
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { ServerApp } from '../src/serverApp.ts';

const [file, version, before] = [resolve(process.argv[2]), process.argv[3], process.argv[4]];
const sh = (c) => { try { return execFileSync('bash', ['-c', `{ ${c}\n} 2>&1`], { encoding: 'utf8' }).trim(); } catch (e) { return `${e.stdout ?? ''}`.trim(); } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (what, ok, more = '') => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${ok ? '' : ` | ${more}`}`); if (!ok) bad++; };
const answers = async () => { try { return (await fetch('http://127.0.0.1:47813/api/health', { signal: AbortSignal.timeout(2000) })).ok; } catch { return false; } };
const within = async (s, f) => { for (let i = 0; i < s * 2; i++) { if (await f()) return true; await sleep(500); } return false; };
const state = () => sh('systemctl is-active turbomusic-server');
const install = (f) => sh(`sudo dpkg -i '${f}' || sudo apt-get install -f -y`);

async function runs(when) {
  check(`${when}: the server answers on its port`, await within(20, answers), sh('sudo journalctl -u turbomusic-server -n 15 --no-pager'));
  await sleep(6000); // longer than systemd waits before it tries again
  check(`${when}: the service is active and was never started again`, state() === 'active' && sh('systemctl show -p NRestarts --value turbomusic-server') === '0', sh('systemctl status turbomusic-server --no-pager'));
  check(`${when}: it starts with the computer`, sh('systemctl is-enabled turbomusic-server') === 'enabled');
  check(`${when}: the command is there`, sh('readlink -f /usr/bin/turbomusic-server') === '/opt/TurboMusic Server/turbomusic-server', sh('ls -l /usr/bin/turbomusic-server'));
}

check('nothing answers before', !(await answers()));
if (before) { console.log(install(resolve(before))); await sleep(2000); console.log(`the package of the last release: ${state()}, ${await answers() ? 'answers' : 'does not answer'}`); }
let said = install(file);
console.log(said);
check('it says that it runs', said.includes('TurboMusic Server is running'));
await runs(before ? 'over the last release' : 'installed');
const token = sh('sudo cat /var/lib/turbomusic/token');
check('it has a token', token.length >= 16);
const page = await (await fetch('http://127.0.0.1:47813/')).text();
check('it serves the web app', page.includes('<div id="root"'), page.slice(0, 200));

said = install(file);
await runs('once more over itself');
check('the library stayed', sh('sudo cat /var/lib/turbomusic/token') === token);

// a server that cannot start is not called running
sh("echo 'TURBOMUSIC_DATA_DIR=/etc/passwd/nowhere' | sudo tee -a /etc/turbomusic/server.env");
said = install(file);
check('one that cannot start is not called running', !said.includes('is running') && said.includes('did not start'), said);
sh("sudo sed -i '/nowhere/d' /etc/turbomusic/server.env");

sh('sudo dpkg -r turbomusic-server');
check('taken away: no service, no command, nothing answers', !existsSync('/lib/systemd/system/turbomusic-server.service') && sh('ls /usr/bin/turbomusic-server').includes('No such file') && !(await answers()), sh('ls -l /usr/bin/turbomusic-server; systemctl status turbomusic-server --no-pager'));
check('the library is kept', sh('sudo cat /var/lib/turbomusic/token') === token);

// ---- "Install the server" in the app: its own code, with this package as the newest release, and sudo where a desktop asks for the password
const bin = mkdtempSync('/tmp/server-deb-');
writeFileSync(join(bin, 'pkexec'), '#!/bin/sh\nexec sudo "$@"\n', { mode: 0o755 });
process.env.PATH = `${bin}:${process.env.PATH}`;
const name = `turbomusic-server-${version}.deb`, real = globalThis.fetch;
globalThis.fetch = async (url, o) => {
  const u = String(url);
  if (u.startsWith('https://api.github.com/')) return Response.json([{ tag_name: `v${version}`, assets: [{ name, browser_download_url: `https://example.test/${name}`, size: statSync(file).size }] }]);
  if (u.startsWith('https://example.test/')) return new Response(readFileSync(file), { headers: { 'content-length': String(statSync(file).size) } });
  return real(url, o);
};
const seen = [];
const app = new ServerApp((s) => { if (seen.at(-1) !== s.phase) seen.push(s.phase); }, answers, async () => '');
await app.fetch();
check('the app gets the package', app.state.phase === 'ready', JSON.stringify(app.state));
await app.install();
check('the app installs it and sees the server', app.state.phase === 'done', JSON.stringify(app.state));
console.log(seen.join(' > '));
await runs('from the app');
const info = await app.info();
check('the app knows it', info.installed === version && info.running && info.service === 'active' && info.canControl, JSON.stringify(info));
const stopped = await app.control('stop');
check('the app stops it', stopped.ok && !(await answers()), stopped.message);
const started = await app.control('start');
check('the app starts it', started.ok && await answers(), started.message);

console.log(bad ? `${bad} failed` : 'all well');
process.exit(bad ? 1 : 0);
