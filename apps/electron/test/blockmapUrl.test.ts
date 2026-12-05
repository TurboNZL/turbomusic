import { describe, expect, it } from 'vitest';
import { blockmapRedirect } from '../src/blockmapUrl.ts';

describe('blockmapRedirect', () => {
  it('sends a numbered release blockmap to the updates release', () => {
    expect(blockmapRedirect('https://github.com/TurboNZL/turbomusic/releases/download/v2026.12.8/turbomusic-2026.12.8.exe.blockmap', 'TurboNZL', 'TurboMusic'))
      .toBe('https://github.com/TurboNZL/turbomusic/releases/download/updates/turbomusic-2026.12.8.exe.blockmap');
  });
  it('leaves installers, feeds and other repositories alone', () => {
    const r = (u: string) => blockmapRedirect(u, 'TurboNZL', 'TurboMusic');
    expect(r('https://github.com/TurboNZL/turbomusic/releases/download/v2026.12.8/turbomusic-2026.12.8.exe')).toBeNull();
    expect(r('https://github.com/TurboNZL/turbomusic/releases/download/updates/latest.yml')).toBeNull();
    expect(r('https://github.com/Other/thing/releases/download/v1/a.blockmap')).toBeNull();
  });
});
