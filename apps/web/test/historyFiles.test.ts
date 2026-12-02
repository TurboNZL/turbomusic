import { describe, expect, it } from 'vitest';
import type { PlaybackLogData, SyncRecord } from '@turbomusic/core';
import { planFileImport, summarizeFiles } from '../src/lib/historyFiles.ts';

const log = (o: Partial<PlaybackLogData> = {}): PlaybackLogData => ({ trackId: '', timestamp: 1000, duration: 200, sourceType: 'spotify', sourceId: null, isSkip: false, imported: 'spotify', name: 'Song', ...o });
const rec = (id: string, d: PlaybackLogData): SyncRecord => ({ table: 'playbackLogs', id, updatedAt: 5, deviceId: 'd', deleted: false, data: d as never });

describe('history files', () => {
  it('lists files with their plays and keeps the unfiled plays apart', () => {
    const rows = [{ id: 'a', data: log({ file: 'A.json', timestamp: 10 }) }, { id: 'b', data: log({ file: 'A.json', timestamp: 20, hidden: true, account: 'Old' }) }, { id: 'c', data: log({}) }, { id: 'd', data: log({ via: 'api' }) }];
    const { files, unfiled } = summarizeFiles(rows);
    expect(files).toHaveLength(1);
    expect(files[0]).toMatchObject({ file: 'A.json', plays: 2, hidden: 1, account: 'Old', from: 10, to: 20 });
    expect(unfiled?.plays).toBe(1); // the automatic play is neither
  });
  it('a re-import keeps what was done to a play, adds the file, and reports how it matches', () => {
    const existing = new Map<string, PlaybackLogData>([['a', log({ hidden: true, account: 'Old' })], ['b', log({ duration: 100 })], ['z', log()]]);
    const incoming = [rec('a', log({ file: 'F.json' })), rec('b', log({ file: 'F.json', duration: 250 })), rec('n', log({ file: 'F.json' }))];
    const { records, check } = planFileImport(incoming, existing, '');
    expect(check).toEqual({ matched: 2, added: 1, differ: 1, unfiledNotInFiles: 1 });
    expect(records[0].data).toMatchObject({ hidden: true, account: 'Old', file: 'F.json' });
    expect(planFileImport(incoming, existing, 'Mine').records[2].data).toMatchObject({ account: 'Mine' });
  });
});
