import { describe, expect, it } from 'vitest';
import { isNewer, kindFor, pickServerAsset, type Release } from '../src/serverApp.ts';

const rel = (tag: string, names: string[], draft = false): Release => ({ tag_name: tag, draft, assets: names.map((name) => ({ name, browser_download_url: `https://example.test/${name}` })) });
const v146 = rel('v2026.12.146', ['turbomusic-2026.12.146.deb', 'turbomusic-server-2026.12.146.deb', 'turbomusic-server-2026.12.146.exe', 'turbomusic-server-2026.12.146.AppImage', 'turbomusic-server-2026.12.146.apk', 'turbomusic-server-2026.12.146.tar.gz']);

describe('the server app package', () => {
  it('takes the package that fits the system', () => {
    expect(kindFor('linux', true)).toBe('deb'); expect(kindFor('linux', false)).toBe('appimage'); expect(kindFor('linux', true, true)).toBe('appimage');
    expect(kindFor('win32', false)).toBe('exe'); expect(kindFor('darwin', false)).toBeNull();
  });
  it('picks the SERVER file, not the app\u2019s, and the right extension', () => {
    expect(pickServerAsset([v146], 'deb')).toMatchObject({ version: '2026.12.146', asset: { name: 'turbomusic-server-2026.12.146.deb' } });
    expect(pickServerAsset([v146], 'exe')!.asset.name).toBe('turbomusic-server-2026.12.146.exe');
    expect(pickServerAsset([v146], 'appimage')!.asset.name).toBe('turbomusic-server-2026.12.146.AppImage');
  });
  it('skips drafts and releases without the package, newest first', () => {
    const none = rel('v2026.12.147', ['turbomusic-2026.12.147.deb']);
    expect(pickServerAsset([rel('v2026.12.148', ['turbomusic-server-2026.12.148.deb'], true), none, v146], 'deb')!.version).toBe('2026.12.146');
    expect(pickServerAsset([none], 'deb')).toBeNull();
  });
  it('compares versions as numbers', () => {
    expect(isNewer('2026.12.146', '2026.12.145')).toBe(true);
    expect(isNewer('2026.12.146', '2026.12.146')).toBe(false);
    expect(isNewer('2026.12.9', '2026.12.10')).toBe(false);
    expect(isNewer('2027.1.1', '2026.12.200')).toBe(true);
    expect(isNewer('v2026.12.146', '2026.12.146-1')).toBe(false);
  });
});
