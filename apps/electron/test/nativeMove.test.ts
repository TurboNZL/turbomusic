import { existsSync, mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { HANDOVER_FILE, mayMove, writeHandover, type Situation } from '../src/nativeMove.ts';

describe('the move to the native app', () => {
  const ok: Situation = { platform: 'linux', arch: 'x64', edition: 'full', deb: true, serverModule: false, sent: true };
  it('is only for installs that lose nothing', () => {
    expect(mayMove(ok)).toBe(true);
    for (const no of [{ platform: 'win32' }, { platform: 'darwin' }, { arch: 'arm64' }, { edition: 'app' as const }, { deb: false }, { serverModule: true }, { sent: false }]) expect(mayMove({ ...ok, ...no })).toBe(false);
  });
  it('leaves a file only this user can read, and takes it away again', () => {
    const d = mkdtempSync(join(tmpdir(), 'tm-move-'));
    const f = join(d, HANDOVER_FILE);
    expect(writeHandover(d, '{"v":1,"server":{"url":"https://x","token":"t"}}')).toBe(true);
    expect(statSync(f).mode & 0o777).toBe(0o600);
    expect(JSON.parse(readFileSync(f, 'utf8')).server.token).toBe('t');
    for (const bad of ['nonsense', '{"v":2}', 5, null]) expect(writeHandover(d, bad)).toBe(false);
    expect(existsSync(f)).toBe(true);
    expect(writeHandover(d, '')).toBe(false);
    expect(existsSync(f)).toBe(false);
    rmSync(d, { recursive: true });
  });
});
