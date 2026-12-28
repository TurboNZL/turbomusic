import { execFileSync, spawn } from 'node:child_process';
import { chmodSync, createWriteStream, existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { debInstallScript, describePkexec, hasNoNewPrivs, manualInstallCommand, NO_NEW_PRIVS_MESSAGE } from './debInstall.ts';

/**
 * "TurboMusic Server" as a second app that this desktop app gets from the release, installs (the system asks for the password), starts, stops and
 * updates, the way the Android app does with its server apk. The desktop app itself is then only a client: it finds the server on this computer
 * by itself (localServer.ts) and connects. The release carries `turbomusic-server-<version>.deb | .exe | .AppImage` (the Linux .deb installs and
 * starts a systemd service called `turbomusic-server`).
 */
export const SERVER_REPO = { owner: 'TurboNZL', repo: 'TurboMusic' };
export const SERVICE = 'turbomusic-server';

export interface ReleaseAsset { name: string; browser_download_url: string; size?: number }
export interface Release { tag_name: string; draft?: boolean; assets: ReleaseAsset[] }
export type Kind = 'deb' | 'exe' | 'appimage';

/** Which package this computer takes: a .deb where dpkg is the installer, the .exe on Windows, the AppImage on other Linux, nothing on macOS. */
export function kindFor(platform: NodeJS.Platform, hasDpkg: boolean, appImage = false): Kind | null {
  if (platform === 'win32') return 'exe';
  if (platform === 'linux') return hasDpkg && !appImage ? 'deb' : 'appimage';
  return null;
}

const ext: Record<Kind, string> = { deb: '.deb', exe: '.exe', appimage: '.AppImage' };

/** The newest published release that has the server package for `kind`, with that asset. Releases are listed newest first by GitHub. */
export function pickServerAsset(releases: Release[], kind: Kind): { version: string; asset: ReleaseAsset } | null {
  for (const r of releases) {
    if (r.draft) continue;
    const asset = r.assets.find((a) => /^turbomusic-server-\d[\w.+-]*\./.test(a.name) && a.name.endsWith(ext[kind]));
    if (asset) return { version: r.tag_name.replace(/^v/, ''), asset };
  }
  return null;
}

/** Versions are `2026.12.146`: compare part by part as numbers. */
export function isNewer(latest: string, installed: string): boolean {
  const n = (v: string) => v.replace(/^v/, '').split(/[.+-]/).map((x) => Number.parseInt(x, 10) || 0);
  const a = n(latest), b = n(installed);
  for (let i = 0; i < Math.max(a.length, b.length); i++) { const d = (a[i] ?? 0) - (b[i] ?? 0); if (d) return d > 0; }
  return false;
}

export interface ServerAppState {
  phase: 'idle' | 'checking' | 'downloading' | 'ready' | 'installing' | 'done' | 'error';
  /** the version being fetched or installed */
  version?: string;
  percent?: number;
  message?: string;
  /** a command to type in a terminal when the password prompt could not be shown */
  command?: string;
  /** where the downloaded file is (an AppImage is left there for the user to start) */
  file?: string;
}

export interface ServerAppInfo {
  supported: boolean;
  kind: Kind | null;
  /** version of the installed server package, '' when it is not installed or cannot be told (Windows) */
  installed: string;
  /** a server answers on this computer */
  running: boolean;
  /** the newest release's version, when it has been looked up */
  latest: string;
  /** the service can be started and stopped from here (Linux .deb) */
  canControl: boolean;
  /** what systemd says about the service ('active', 'inactive', 'failed', ...), '' when it cannot be asked */
  service: string;
}

const has = (bin: string) => { try { execFileSync('sh', ['-c', `command -v ${bin}`], { stdio: 'ignore' }); return true; } catch { return false; } };

export class ServerApp {
  state: ServerAppState = { phase: 'idle' };
  private latest = '';
  private asset: { version: string; asset: ReleaseAsset } | null = null;
  private file: string | null = null;
  private readonly onState: (s: ServerAppState) => void;
  private readonly isRunning: () => Promise<boolean>;
  private readonly openFile: (path: string) => Promise<string>;
  constructor(onState: (s: ServerAppState) => void, isRunning: () => Promise<boolean>, openFile: (path: string) => Promise<string>) { this.onState = onState; this.isRunning = isRunning; this.openFile = openFile; }

  private set(s: ServerAppState) { this.state = s; this.onState(s); }
  private kind(): Kind | null { return kindFor(process.platform, has('dpkg'), !!process.env.APPIMAGE); }

  installedVersion(): string {
    if (this.kind() !== 'deb') return '';
    try { return execFileSync('dpkg-query', ['-W', '-f=${Version}', 'turbomusic-server'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; }
  }

  /** `systemctl is-active` needs no password. It prints the state and exits non-zero for anything but active. */
  serviceState(): string {
    if (this.kind() !== 'deb' || !this.installedVersion()) return '';
    try { return execFileSync('systemctl', ['is-active', SERVICE], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); }
    catch (e) { return String((e as { stdout?: string }).stdout ?? '').trim() || 'unknown'; }
  }

  async info(): Promise<ServerAppInfo> {
    const kind = this.kind();
    return { supported: kind !== null, kind, installed: this.installedVersion(), running: await this.isRunning(), latest: this.latest, canControl: kind === 'deb' && !!this.installedVersion(), service: this.serviceState() };
  }

  /** The newest release that has this computer's server package. */
  private async lookup(kind: Kind): Promise<{ version: string; asset: ReleaseAsset }> {
    const r = await fetch(`https://api.github.com/repos/${SERVER_REPO.owner}/${SERVER_REPO.repo}/releases?per_page=20`, { headers: { Accept: 'application/vnd.github+json' }, signal: AbortSignal.timeout(20_000) });
    if (!r.ok) throw new Error(r.status === 404 || r.status === 401 ? 'GitHub did not show the releases (the repository may be private, or the address changed).' : `GitHub answered ${r.status}.`);
    const found = pickServerAsset((await r.json()) as Release[], kind);
    if (!found) throw new Error('No release has a server package for this system yet.');
    this.asset = found; this.latest = found.version;
    return found;
  }

  /** Only looks up the newest version (no download): "is there an update?" */
  async check(): Promise<ServerAppInfo> {
    const kind = this.kind();
    if (kind) { this.set({ phase: 'checking' }); try { await this.lookup(kind); this.set({ phase: 'idle' }); } catch (e) { this.set({ phase: 'error', message: (e as Error).message }); } }
    return this.info();
  }

  /** Looks up the newest release and downloads the server package for this computer into a temporary folder. */
  async fetch(): Promise<void> {
    const kind = this.kind();
    if (!kind) { this.set({ phase: 'error', message: 'There is no TurboMusic Server package for this system. Run the server on another computer and connect to it under Server.' }); return; }
    this.set({ phase: 'checking' });
    try {
      const found = await this.lookup(kind);
      const dir = join(tmpdir(), 'turbomusic-server-download'); mkdirSync(dir, { recursive: true });
      const file = join(dir, found.asset.name);
      this.set({ phase: 'downloading', version: found.version, percent: 0 });
      const res = await fetch(found.asset.browser_download_url, { signal: AbortSignal.timeout(30 * 60_000) });
      if (!res.ok || !res.body) throw new Error(`The download answered ${res.status}.`);
      const total = Number(res.headers.get('content-length')) || found.asset.size || 0;
      let got = 0; let last = 0;
      const body = Readable.fromWeb(res.body as never);
      body.on('data', (c: Buffer) => { got += c.length; const p = total ? Math.round((got / total) * 100) : 0; if (p !== last) { last = p; this.set({ phase: 'downloading', version: found.version, percent: p }); } });
      await pipeline(body, createWriteStream(file));
      if (total && statSync(file).size !== total) throw new Error('The download is incomplete. Try again.');
      this.file = file;
      this.set({ phase: 'ready', version: found.version, file });
    } catch (e) { this.set({ phase: 'error', message: (e as Error).message }); }
  }

  /** Installs what `fetch` downloaded. The system asks for the password (pkexec); nothing is installed without it. */
  async install(): Promise<void> {
    const kind = this.kind(); const file = this.file; const version = this.asset?.version ?? this.state.version ?? '';
    if (!kind || !file || !existsSync(file)) { this.set({ phase: 'error', message: 'Download it first.' }); return; }
    if (kind === 'exe') { // the installer asks for administrator rights itself
      const err = await this.openFile(file);
      this.set(err ? { phase: 'error', message: `The installer could not be opened: ${err}` } : { phase: 'done', version, message: 'The installer is open. When it has finished, come back here: this app connects to the server by itself.' });
      return;
    }
    if (kind === 'appimage') {
      try { chmodSync(file, 0o755); } catch { /* the user can still run it with sh */ }
      const dest = join(homedir(), 'Applications'); mkdirSync(dest, { recursive: true });
      const target = join(dest, file.split('/').pop()!);
      try { execFileSync('cp', [file, target]); chmodSync(target, 0o755); } catch (e) { this.set({ phase: 'error', message: `Could not copy it to ${dest}: ${(e as Error).message}` }); return; }
      this.set({ phase: 'done', version, file: target, message: `Saved to ${target}. Start it from there; it has no installer.` });
      return;
    }
    let status = ''; try { status = readFileSync('/proc/self/status', 'utf8'); } catch { /* not readable: try anyway */ }
    if (hasNoNewPrivs(status)) { this.set({ phase: 'error', message: NO_NEW_PRIVS_MESSAGE, command: manualInstallCommand(file), file }); return; }
    this.set({ phase: 'installing', version, message: 'Waiting for your password…' });
    const result = await new Promise<ReturnType<typeof describePkexec>>((resolve) => {
      let err = '';
      const child = spawn('pkexec', ['/bin/sh', '-c', debInstallScript(file)], { stdio: ['ignore', 'ignore', 'pipe'] });
      child.stderr.on('data', (d) => { err += String(d); });
      child.on('error', (e) => resolve({ ok: false, cancelled: false, message: `pkexec could not be started (${e.message}). Install it from a terminal instead:` }));
      child.on('close', (code) => resolve(describePkexec(code, err)));
    });
    if (!result.ok) { this.set({ phase: 'error', version, message: result.message, ...(result.cancelled ? {} : { command: manualInstallCommand(file) }), file }); return; }
    const now = this.installedVersion();
    if (now !== version && !now.startsWith(version)) { this.set({ phase: 'error', version, message: `dpkg finished, but the installed version is ${now || 'not shown'} rather than ${version}.` }); return; }
    this.set({ phase: 'installing', version, message: 'Installed. Waiting for the server to answer…' });
    const up = await this.settle('start');
    this.set(up.ok ? { phase: 'done', version, message: 'Installed. The server runs as a service; this app connects to it by itself.' }
      : { phase: 'error', version, message: `Installed, but the server does not run: the service is ${this.serviceState() || 'in an unknown state'}. See why with:`, command: `journalctl -u ${SERVICE} -n 30` });
  }

  /** systemctl returns before a service has finished stopping: wait until systemd and the port agree with what was asked (up to 20 s). */
  private async settle(action: 'start' | 'stop' | 'restart'): Promise<{ ok: boolean; message: string }> {
    const wantUp = action !== 'stop';
    for (let i = 0; i < 40; i++) {
      const svc = this.serviceState(), up = await this.isRunning();
      if (wantUp ? svc === 'active' && up : svc !== 'active' && svc !== 'activating' && !up) return { ok: true, message: '' };
      await new Promise((r) => setTimeout(r, 500));
    }
    const svc = this.serviceState(), up = await this.isRunning();
    if (!wantUp && svc !== 'active' && up) return { ok: false, message: `The service is stopped (systemd says ${svc || 'inactive'}), but a server still answers on this computer: it is another TurboMusic server, not this service.` };
    return { ok: false, message: `Asked to ${action}, but the service is ${svc || 'in an unknown state'} and the server ${up ? 'still answers' : 'does not answer'}. See: journalctl -u ${SERVICE} -n 30` };
  }

  /** Start or stop the service (Linux .deb), with the system's password prompt. */
  async control(action: 'start' | 'stop' | 'restart'): Promise<{ ok: boolean; message: string }> {
    if (this.kind() !== 'deb' || !this.installedVersion()) return { ok: false, message: 'The server app is not installed from a .deb, so it is started and stopped the way it was installed.' };
    return new Promise((resolve) => {
      let err = '';
      const child = spawn('pkexec', ['systemctl', action, SERVICE], { stdio: ['ignore', 'ignore', 'pipe'] });
      child.stderr.on('data', (d) => { err += String(d); });
      child.on('error', (e) => resolve({ ok: false, message: `pkexec could not be started (${e.message}). Run: sudo systemctl ${action} ${SERVICE}` }));
      child.on('close', (code) => {
        if (code === 0) return void this.settle(action).then(resolve);
        const d = describePkexec(code, err);
        resolve({ ok: false, message: d.ok ? '' : `${d.message} sudo systemctl ${action} ${SERVICE}` });
      });
    });
  }
}
