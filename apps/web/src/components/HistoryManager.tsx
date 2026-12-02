import { useMemo, useState } from 'react';
import { EyeOff, Eye, Tag, Trash2 } from 'lucide-react';
import type { PlaybackLogData, SyncRecord } from '@turbomusic/core';
import { Modal } from './forms.tsx';
import { Download, FileUp, Files, Wand2 } from 'lucide-react';
import { ImportPanel, ExportPanel } from './HistoryTools.tsx';
import { summarizeFiles } from '../lib/historyFiles.ts';
import { useLibraryLive } from '../lib/derive.ts';
import { useStore } from '../lib/store.ts';
import { cn } from '../lib/cn.ts';
import { groupLogs, matchWords, type GroupBy, type LogRow } from '../lib/historyGroups.ts';
import { fmtHours } from './charts.tsx';

const BY: { id: GroupBy; label: string }[] = [
  { id: 'artist', label: 'Artists' }, { id: 'album', label: 'Albums' }, { id: 'track', label: 'Tracks' }, { id: 'account', label: 'Accounts' }, { id: 'year', label: 'Years' }, { id: 'source', label: 'How they arrived' },
];

/**
 * Imported Spotify history, kept simple: see it grouped (by artist, album, account, year), tick what does not belong (for example
 * albums, an old account) and hide it. Hidden plays leave every list and statistic but are kept, so they can come back; delete removes
 * them for good. "Name the account" files plays under an account name so a whole account can be hidden later in one tick.
 */
function CleanUpPanel() {
  const lib = useLibraryLive();
  const importRecords = useStore((s) => s.importRecords);
  const deviceId = useStore((s) => s.settings.deviceId);
  const [by, setBy] = useState<GroupBy>('artist');
  const [q, setQ] = useState('');
  const [words, setWords] = useState('');
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const [account, setAccount] = useState('');
  const [busy, setBusy] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const rows: LogRow[] = useMemo(() => [...lib.logs, ...lib.hiddenLogs].map((l) => ({ id: l.id, data: l as unknown as PlaybackLogData })), [lib.logs, lib.hiddenLogs]);
  const groups = useMemo(() => groupLogs(rows, by), [rows, by]);
  const shown = q.trim() ? groups.filter((g) => `${g.label} ${g.sub ?? ''}`.toLowerCase().includes(q.trim().toLowerCase())) : groups;
  const total = groups.reduce((n, g) => n + g.plays, 0);
  const byId = useMemo(() => new Map(rows.map((r) => [r.id, r] as const)), [rows]);
  // the plays behind the ticks: whole groups, plus any plays the "words" box finds
  const wordIds = useMemo(() => matchWords(rows, words), [rows, words]);
  const ids = useMemo(() => { const s = new Set<string>(wordIds); for (const g of groups) if (picked.has(g.key)) g.ids.forEach((i) => s.add(i)); return [...s]; }, [groups, picked, wordIds]);

  const toggle = (k: string) => setPicked((p) => { const n = new Set(p); if (n.has(k)) n.delete(k); else n.add(k); return n; });
  async function change(what: string, make: (d: PlaybackLogData) => PlaybackLogData | null) {
    if (!ids.length) return;
    setBusy(what); setNote(null);
    const now = Date.now();
    let done = 0;
    for (let i = 0; i < ids.length; i += 4000) {
      const recs: SyncRecord[] = [];
      for (const id of ids.slice(i, i + 4000)) {
        const row = byId.get(id); if (!row) continue;
        const next = make(row.data);
        recs.push(next ? { table: 'playbackLogs', id, updatedAt: now, deviceId, deleted: false, data: next as unknown as Record<string, unknown> } : { table: 'playbackLogs', id, updatedAt: now, deviceId, deleted: true, data: {} });
      }
      await importRecords(recs, 'merge');
      done += recs.length;
      await new Promise((r) => setTimeout(r, 0));
    }
    setBusy(null); setPicked(new Set()); setWords('');
    setNote(`${what}: ${done.toLocaleString()} plays.`);
  }

  return (
    <div className="space-y-3">
      <p className="text-sm text-muted">{total.toLocaleString()} imported plays. Tick the groups that do not belong in your history (an old account, spoken-word albums…) and hide them: they disappear from Stats, Home and the track pages but are kept, so you can bring them back. Plays hidden are shown struck through.</p>
      <div role="tablist" className="flex flex-wrap gap-1.5">
        {BY.map((x) => <button key={x.id} role="tab" aria-selected={by === x.id} onClick={() => { setBy(x.id); setPicked(new Set()); }} className={cn('rounded-full border px-3 py-0.5 text-sm font-medium', by === x.id ? 'border-accent/60 bg-accent/15 text-accent' : 'border-line text-muted hover:text-fg')}>{x.label}</button>)}
      </div>
      <div className="grid gap-2 sm:grid-cols-2">
        <input className="input" placeholder={`Find in ${BY.find((x) => x.id === by)!.label.toLowerCase()}…`} value={q} onChange={(e) => setQ(e.target.value)} />
        <input className="input" placeholder="Or select by words in artist, album or title (comma separated)" value={words} onChange={(e) => setWords(e.target.value)} />
      </div>
      {words.trim() && <p className="text-xs text-muted" role="status">{wordIds.length.toLocaleString()} play{wordIds.length === 1 ? '' : 's'} contain{wordIds.length === 1 ? 's' : ''} those words; they are included in the selection below.</p>}
      <div className="max-h-[22rem] overflow-y-auto rounded-theme border border-line">
        {!shown.length && <p className="p-3 text-sm text-muted">{total ? 'Nothing matches.' : 'No imported Spotify plays yet. Import an export file or turn on the automatic check in Settings > Spotify.'}</p>}
        {shown.slice(0, 400).map((g) => (
          <label key={g.key} className="flex cursor-pointer items-center gap-3 border-b border-line/60 px-3 py-1.5 text-sm last:border-b-0 hover:bg-raised/60">
            <input type="checkbox" checked={picked.has(g.key)} onChange={() => toggle(g.key)} />
            <span className={cn('min-w-0 flex-1 truncate', g.hidden && 'text-muted line-through')}>{g.label}{g.sub && <span className="text-muted"> · {g.sub}</span>}</span>
            <span className="shrink-0 text-xs tabular-nums text-muted">{g.plays.toLocaleString()} plays · {fmtHours(g.ms)}</span>
          </label>))}
        {shown.length > 400 && <p className="p-2 text-center text-xs text-muted">Showing the first 400 of {shown.length.toLocaleString()}: search to narrow it down.</p>}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-sm text-muted">{ids.length.toLocaleString()} selected</span>
        <button className="btn" disabled={!ids.length || !!busy} onClick={() => void change('Hidden', (d) => ({ ...d, hidden: true }))}><EyeOff size={15} />Hide</button>
        <button className="btn" disabled={!ids.length || !!busy} onClick={() => void change('Shown again', (d) => { const { hidden: _h, ...rest } = d; return rest; })}><Eye size={15} />Show again</button>
        <button className="btn text-bad" disabled={!ids.length || !!busy} onClick={() => confirm(`Delete ${ids.length.toLocaleString()} plays for good?`) && void change('Deleted', () => null)}><Trash2 size={15} />Delete</button>
        <span className="ml-auto flex items-center gap-1.5"><input className="input !w-44 !py-1" placeholder="Account name" value={account} onChange={(e) => setAccount(e.target.value)} aria-label="Account name" />
          <button className="btn" disabled={!ids.length || !account.trim() || !!busy} title="File the selected plays under this account name" onClick={() => void change(`Filed under “${account.trim()}”`, (d) => ({ ...d, account: account.trim() }))}><Tag size={15} />Name the account</button></span>
      </div>
      {busy && <p className="text-sm text-muted" role="status">{busy}…</p>}
      {note && <p className="text-sm text-good" role="status">{note}</p>}
    </div>
  );
}


type Tab = 'files' | 'clean' | 'import' | 'export';
const TABS: { id: Tab; label: string; icon: typeof Files }[] = [
  { id: 'files', label: 'Files & accounts', icon: Files }, { id: 'clean', label: 'Clean up', icon: Wand2 }, { id: 'import', label: 'Import', icon: FileUp }, { id: 'export', label: 'Export', icon: Download },
];

/**
 * Everything about your listening history in one place: the files that were imported (with the account each came from, hide or delete a
 * whole file), cleaning up by artist/album/year, importing more, and exporting for stats.fm. Like Settings > Spotify, one card per job.
 */
export function HistoryManager({ onClose, start = 'files' }: { onClose: () => void; start?: Tab }) {
  const [tab, setTab] = useState<Tab>(start);
  return (
    <Modal title="Listening history" onClose={onClose} wide footer={<button className="btn ml-auto" onClick={onClose}>Done</button>}>
      <div role="tablist" className="flex flex-wrap gap-1.5">
        {TABS.map((t) => <button key={t.id} role="tab" aria-selected={tab === t.id} onClick={() => setTab(t.id)}
          className={cn('inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-sm font-medium', tab === t.id ? 'border-accent/60 bg-accent/15 text-accent' : 'border-line text-muted hover:text-fg')}><t.icon size={14} />{t.label}</button>)}
      </div>
      {tab === 'files' && <FilesPanel go={setTab} />}
      {tab === 'clean' && <CleanUpPanel />}
      {tab === 'import' && <ImportPanel onDone={() => setTab('files')} />}
      {tab === 'export' && <ExportPanel />}
    </Modal>
  );
}

/** The imported files, the accounts they came from, and what to do with a whole file. */
function FilesPanel({ go }: { go: (t: Tab) => void }) {
  const lib = useLibraryLive();
  const importRecords = useStore((s) => s.importRecords);
  const deviceId = useStore((s) => s.settings.deviceId);
  const [busy, setBusy] = useState(false);
  const [names, setNames] = useState<Record<string, string>>({});
  const rows: LogRow[] = useMemo(() => [...lib.logs, ...lib.hiddenLogs].map((l) => ({ id: l.id, data: l as unknown as PlaybackLogData })), [lib.logs, lib.hiddenLogs]);
  const { files, unfiled } = useMemo(() => summarizeFiles(rows), [rows]);
  const byId = useMemo(() => new Map(rows.map((r) => [r.id, r] as const)), [rows]);
  const auto = rows.filter((r) => r.data.imported === 'spotify' && r.data.via === 'api').length;
  const accounts = useMemo(() => { const m = new Map<string, number>(); for (const r of rows) if (r.data.imported === 'spotify') { const a = r.data.account?.trim() || 'No account named'; m.set(a, (m.get(a) ?? 0) + 1); } return [...m.entries()].sort((a, b) => b[1] - a[1]); }, [rows]);

  async function apply(ids: string[], make: (d: PlaybackLogData) => PlaybackLogData | null) {
    setBusy(true);
    const now = Date.now();
    for (let i = 0; i < ids.length; i += 4000) {
      const recs: SyncRecord[] = ids.slice(i, i + 4000).flatMap((id) => {
        const row = byId.get(id); if (!row) return [];
        const next = make(row.data);
        return [next ? { table: 'playbackLogs', id, updatedAt: now, deviceId, deleted: false, data: next as unknown as Record<string, unknown> } : { table: 'playbackLogs', id, updatedAt: now, deviceId, deleted: true, data: {} }] as SyncRecord[];
      });
      await importRecords(recs, 'merge');
      await new Promise((r) => setTimeout(r, 0));
    }
    setBusy(false);
  }
  const allHidden = (f: { plays: number; hidden: number }) => f.hidden === f.plays;
  const total = files.reduce((n, f) => n + f.plays, 0) + (unfiled?.plays ?? 0);
  const fmt = (t: number) => new Date(t).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-4 text-sm">
        {[['Plays imported', total.toLocaleString()], ['Files', String(files.length)], ['Accounts', String(accounts.filter(([a]) => a !== 'No account named').length)], ['Found automatically', auto.toLocaleString()]].map(([k, v]) =>
          <div key={k} className="rounded-theme bg-raised px-3 py-2"><div className="text-xs text-muted">{k}</div><div className="text-lg font-semibold tabular-nums">{v}</div></div>)}
      </div>
      {unfiled && <div className="flex flex-wrap items-center gap-3 rounded-theme border border-warn/50 bg-warn/10 p-3 text-sm">
        <span className="min-w-0 flex-1"><b>{unfiled.plays.toLocaleString()} imported plays do not know which file they came from.</b> Import the same export files again: every play that is already here is matched (nothing is duplicated, hidden plays stay hidden), the files get listed below, and you can name the account while you do it.</span>
        <button className="btn btn-accent" onClick={() => go('import')}><FileUp size={15} />Re-import the files</button></div>}
      {!files.length && !unfiled && <p className="text-sm text-muted">No export files imported yet. Use the Import tab with the zip or the Streaming_History_Audio files from Spotify.</p>}
      {files.length > 0 && <div className="overflow-hidden rounded-theme border border-line">
        {files.map((f) => (
          <div key={f.file} className="flex flex-wrap items-center gap-2 border-b border-line/60 px-3 py-2 text-sm last:border-b-0">
            <div className="min-w-0 flex-1"><div className={cn('truncate font-medium', allHidden(f) && 'text-muted line-through')} title={f.file}>{f.file}</div>
              <div className="text-xs text-muted">{f.plays.toLocaleString()} plays · {fmtHours(f.ms)} · {fmt(f.from)} – {fmt(f.to)}{f.hidden > 0 && !allHidden(f) ? ` · ${f.hidden.toLocaleString()} hidden` : ''}</div></div>
            <input className="input !w-40 !py-1 text-xs" placeholder="Account name" aria-label={`Account of ${f.file}`} value={names[f.file] ?? f.account}
              onChange={(e) => setNames((n) => ({ ...n, [f.file]: e.target.value }))}
              onBlur={() => { const v = (names[f.file] ?? f.account).trim(); if (v !== f.account) void apply(f.ids, (d) => { const { account: _a, ...rest } = d; return v ? { ...rest, account: v } : rest; }); }} />
            <button className="btn !px-2" disabled={busy} title={allHidden(f) ? 'Show these plays again' : 'Hide these plays from every list and statistic (kept, can come back)'}
              onClick={() => void apply(f.ids, (d) => { const { hidden: _h, ...rest } = d; return allHidden(f) ? rest : { ...d, hidden: true }; })}>{allHidden(f) ? <Eye size={15} /> : <EyeOff size={15} />}</button>
            <button className="btn !px-2 text-bad" disabled={busy} title="Delete these plays for good" onClick={() => confirm(`Delete the ${f.plays.toLocaleString()} plays from ${f.file} for good?`) && void apply(f.ids, () => null)}><Trash2 size={15} /></button>
          </div>))}
      </div>}
      {accounts.length > 1 || (accounts.length === 1 && accounts[0][0] !== 'No account named') ? <div className="flex flex-wrap gap-1.5 text-xs">{accounts.map(([a, n]) => <span key={a} className="chip">{a} · {n.toLocaleString()}</span>)}</div> : null}
      {busy && <p className="text-sm text-muted" role="status">Working…</p>}
    </div>
  );
}
