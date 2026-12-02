import type { PlaybackLogData } from '@turbomusic/core';
import type { SyncRecord } from '@turbomusic/core';
import { isSpotifyLog, type LogRow } from './historyGroups.ts';

/** One imported export file as the history manager lists it (`file` is '' for plays imported before files were tracked). */
export interface FileSummary { file: string; plays: number; hidden: number; ms: number; from: number; to: number; account: string; ids: string[] }

/** Plays found by the automatic check have no export file and are not part of this list. */
const fromFile = (l: PlaybackLogData) => isSpotifyLog(l) && l.via !== 'api';

/** The imported files (oldest plays first), with the plays that no file is recorded for kept apart in the returned `unfiled` group. */
export function summarizeFiles(rows: readonly LogRow[]): { files: FileSummary[]; unfiled: FileSummary | null } {
  const m = new Map<string, FileSummary>();
  for (const r of rows) {
    if (!fromFile(r.data)) continue;
    const key = r.data.file ?? '';
    const f = m.get(key) ?? { file: key, plays: 0, hidden: 0, ms: 0, from: Infinity, to: -Infinity, account: '', ids: [] };
    f.plays++; f.ms += Math.max(0, (r.data.duration ?? 0) * 1000); f.ids.push(r.id);
    if (r.data.hidden) f.hidden++;
    f.from = Math.min(f.from, r.data.timestamp); f.to = Math.max(f.to, r.data.timestamp);
    if (r.data.account && !f.account) f.account = r.data.account;
    m.set(key, f);
  }
  const unfiled = m.get('') ?? null;
  m.delete('');
  return { files: [...m.values()].sort((a, b) => a.from - b.from || a.file.localeCompare(b.file)), unfiled };
}

export interface ReimportCheck {
  /** plays in the files that are already here */
  matched: number;
  /** plays that are new */
  added: number;
  /** already here, but the length or the title differs from what the file says */
  differ: number;
  /** plays here with no file recorded that none of the chosen files holds: probably in a file that was not chosen */
  unfiledNotInFiles: number;
}

/**
 * Importing files whose plays may already be here. A play that is already here keeps what was done to it (hidden, an account name) and
 * only gains its file name (and the account name typed now, if any); new plays are added as they are. Also reports how well the files
 * match what was imported before, so a wrong file is noticed before anything is written. Pure; tested.
 */
export function planFileImport(incoming: SyncRecord[], existing: ReadonlyMap<string, PlaybackLogData>, account: string): { records: SyncRecord[]; check: ReimportCheck } {
  const check: ReimportCheck = { matched: 0, added: 0, differ: 0, unfiledNotInFiles: 0 };
  const seen = new Set<string>();
  const records = incoming.map((r) => {
    seen.add(r.id);
    const old = existing.get(r.id);
    const d = r.data as unknown as PlaybackLogData;
    if (!old) { check.added++; return account ? { ...r, data: { ...r.data, account } } : r; }
    check.matched++;
    if (Math.abs((old.duration ?? 0) - (d.duration ?? 0)) > 2 || (old.name ?? '') !== (d.name ?? '')) check.differ++;
    return { ...r, data: { ...(old as unknown as Record<string, unknown>), ...(d.file ? { file: d.file } : {}), ...(account ? { account } : {}) } };
  });
  for (const [id, l] of existing) if (!seen.has(id) && !l.file && fromFile(l)) check.unfiledNotInFiles++;
  return { records, check };
}
