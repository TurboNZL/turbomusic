import { useMemo, useState } from 'react';
import { AlertTriangle, ArrowDownToLine, Check, ExternalLink, HeartPulse, Loader2, RefreshCw } from 'lucide-react';
import { useLibrary } from '../lib/derive.ts';
import { api } from '../lib/store.ts';
import { useEditor, type EditTarget } from '../lib/editor.ts';
import { entityCheckup, type CheckRow, type CheckupKind } from '../lib/entityHealth.ts';
import { openImportIntoAlbum } from '../lib/openImport.ts';
import { cn } from '../lib/cn.ts';
import { Modal } from './forms.tsx';

const KINDS: CheckupKind[] = ['album', 'artist', 'track', 'playlist', 'era'];
/** "album:<id>" as the editor stores it */
export const checkupTarget = (kind: CheckupKind, id: string): EditTarget => ({ kind: 'entity-health', id: `${kind}:${id}` });

/** The words for a check that passes: "No tracks without audio". */
const okText = (title: string) => `No ${title.charAt(0).toLowerCase()}${title.slice(1)}`;

/**
 * A quick look at whether one album (artist, song, playlist, era) is complete: the library's health checks, narrowed to what belongs to it, each
 * ticked or listed with what is wrong, with the shortcut that fixes it where there is one.
 */
export function EntityHealthDialog({ target, onClose }: { target: string; onClose: () => void }) {
  const lib = useLibrary(true);
  const edit = useEditor((s) => s.open);
  const [kindRaw, ...rest] = target.split(':');
  const kind = (KINDS as string[]).includes(kindRaw) ? (kindRaw as CheckupKind) : 'album';
  const id = rest.join(':');
  const checkup = useMemo(() => entityCheckup(lib, kind, id), [lib, kind, id]);
  const [busy, setBusy] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  if (!checkup) return <Modal title="Health check-up" onClose={onClose} footer={<button className="btn ml-auto" onClick={onClose}>Close</button>}><p className="text-sm text-muted">That is not in the library any more.</p></Modal>;
  const { rows, passing, total, scope } = checkup;
  const open = (i: { kind: string; id: string }) => {
    const k = i.kind === 'track' ? 'track' : i.kind === 'release' ? 'release' : i.kind === 'artist' ? 'artist' : 'album';
    edit({ kind: k, id: i.id });
  };
  const then = (fn: () => void) => () => { fn(); };
  /** the one-click fix a row offers, when there is one */
  const fix = (r: CheckRow): { label: string; icon: React.ReactNode; run: () => void } | null => {
    const albumId = kind === 'album' ? id : scope.albums.size === 1 ? [...scope.albums][0] : null;
    switch (r.id) {
      case 'no-youtube': return albumId ? { label: 'Find its YouTube Music album', icon: <ExternalLink size={14} />, run: then(() => { onClose(); void openImportIntoAlbum(albumId); }) } : null;
      case 'no-spotify': return albumId ? { label: 'Find Spotify links', icon: <ExternalLink size={14} />, run: then(() => edit({ kind: 'spotify-album-links', id: albumId })) } : null;
      case 'no-audio': {
        const ids = r.items.filter((i) => lib.trackById.get(i.id)?.youtubeMusicUrl).map((i) => i.id);
        return ids.length ? { label: `Download ${ids.length} missing song${ids.length === 1 ? '' : 's'}`, icon: busy === 'dl' ? <Loader2 size={14} className="animate-spin" /> : <ArrowDownToLine size={14} />,
          run: () => { setBusy('dl'); api().acquire(ids).then((q) => setNote(`${q.queued} queued for download.`)).catch((e) => setNote((e as Error).message)).finally(() => setBusy(null)); } } : null;
      }
      case 'release-no-date': return { label: 'Look up the dates', icon: <ExternalLink size={14} />, run: then(() => edit({ kind: 'find-dates', id: '' })) };
      case 'album-no-genre': return { label: 'Find genres', icon: <ExternalLink size={14} />, run: then(() => edit({ kind: 'find-genres', id: '' })) };
      case 'artist-no-image': return { label: 'Find pictures', icon: <ExternalLink size={14} />, run: then(() => edit({ kind: 'find-artist-images', id: '' })) };
      default: return null;
    }
  };
  const bad = rows.filter((r) => !r.ok), good = rows.filter((r) => r.ok);
  const pct = total ? Math.round((passing / total) * 100) : 100;
  return (
    <Modal title={`Health check-up: ${checkup.name}`} onClose={onClose} wide footer={<button className="btn btn-accent ml-auto" onClick={onClose}>Done</button>}>
      <div className="flex items-center gap-4">
        <span className={cn('grid h-12 w-12 shrink-0 place-items-center rounded-full', bad.length ? 'bg-warn/20 text-warn' : 'bg-good/20 text-good')}>{bad.length ? <AlertTriangle size={22} /> : <HeartPulse size={22} />}</span>
        <div className="min-w-0 flex-1">
          <div className="text-base font-semibold">{bad.length ? `${bad.length} thing${bad.length === 1 ? '' : 's'} to look at` : 'Everything looks complete'}</div>
          <div className="text-xs text-muted">{passing} of {total} checks pass</div>
          <div className="bt-glassbar mt-1.5 h-1.5 overflow-hidden rounded-full bg-raised"><div className={cn('h-full rounded-full transition-all', bad.length ? 'bg-warn' : 'bg-good')} style={{ width: `${pct}%` }} /></div>
        </div>
      </div>
      {(kind === 'album' || kind === 'track') && (() => {
        const albumId = kind === 'album' ? id : null;
        const rereadId = kind === 'album' ? id : !lib.trackById.get(id)?.albumId ? id : null; // a song on an album is re-read through its album
        return <div className="flex flex-wrap gap-2">
          {albumId && <button className="btn !py-1 text-xs" onClick={() => edit({ kind: 'spotify-album-links', id: albumId })}><ExternalLink size={14} />Find Spotify links…</button>}
          {rereadId && <button className="btn !py-1 text-xs" onClick={() => edit({ kind: 'reparse-credits', id: rereadId })}><RefreshCw size={14} />Re-read credits and order from YouTube Music…</button>}
        </div>;
      })()}
      {note && <div className="rounded-theme bg-raised p-2 text-sm" role="status">{note}</div>}
      {bad.length > 0 && <ul className="space-y-2">{bad.map((r) => { const f = fix(r); return (
        <li key={r.id} className="rounded-theme border border-warn/40 bg-warn/5 p-3">
          <div className="flex flex-wrap items-center gap-2"><AlertTriangle size={15} className="shrink-0 text-warn" /><span className="min-w-0 flex-1 text-sm font-medium">{r.title}</span><span className="chip text-[11px]">{r.items.length}</span>
            {f && <button className="btn !px-2.5 !py-1 text-xs" disabled={busy !== null} onClick={f.run}>{f.icon}{f.label}</button>}</div>
          <ul className="mt-2 space-y-0.5 text-xs">{r.items.slice(0, 6).map((i) => (
            <li key={`${i.kind}${i.id}`}><button type="button" className="flex w-full items-center gap-2 rounded-theme px-1.5 py-1 text-left text-muted hover:bg-raised hover:text-fg" onClick={() => open(i)}><span className="min-w-0 flex-1 truncate">{i.label}</span>{i.detail && <span className="shrink-0 text-[11px]">{i.detail}</span>}</button></li>))}
            {r.items.length > 6 && <li className="px-1.5 text-muted">and {r.items.length - 6} more (see the Health page)</li>}</ul>
        </li>); })}</ul>}
      {good.length > 0 && <details className={cn('rounded-theme border border-line', !bad.length && 'open')} open={!bad.length}>
        <summary className="cursor-pointer px-3 py-2 text-sm text-muted">{good.length} check{good.length === 1 ? '' : 's'} pass</summary>
        <ul className="grid gap-x-4 gap-y-1 px-3 pb-3 text-xs sm:grid-cols-2">{good.map((r) => <li key={r.id} className="flex items-start gap-1.5 text-muted"><Check size={13} className="mt-px shrink-0 text-good" />{okText(r.title)}</li>)}</ul>
      </details>}
      {!rows.length && <p className="text-sm text-muted">Nothing to check here yet.</p>}
    </Modal>
  );
}
