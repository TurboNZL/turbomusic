import { useState } from 'react';
import { ArrowDown, ArrowUp, ChevronDown, ChevronRight, Shuffle, X } from 'lucide-react';
import { useLibrary } from '../lib/derive.ts';
import { usePlayer } from '../lib/player.ts';
import { Link } from 'react-router-dom';
import { TrackTable } from '../components/TrackTable.tsx';
import { Cover } from '../components/Cover.tsx';
import { queueGroups } from '../lib/queueGroups.ts';
import { sourceLabel } from '../lib/sourceLabel.ts';

/** "Album: Name": the kind stays grey caps like the rest of the heading, only the name is the link */
function SrcName({ s }: { s: { text: string; to?: string | null } }) {
  const m = /^([A-Za-z ]{2,14}):\s+(.+)$/.exec(s.text);
  const name = m ? m[2] : s.text;
  return <>{m && <>{m[1]}: </>}{s.to ? <Link to={s.to} className="normal-case text-fg hover:underline">{name}</Link> : <span className="normal-case text-fg">{name}</span>}</>;
}

export function QueuePage() {
  const lib = useLibrary();
  const source = usePlayer((s) => s.source);
  const labels = usePlayer((st) => st.queueLabels);
  const { queue, dequeue, moveQueued, clearQueuedRange, shuffleQueuedRange, shuffleRest, keepRest, clearRest, dropParked } = usePlayer();
  const get = (ids: string[]) => ids.map((id) => lib.trackById.get(id)).filter((t) => !!t);
  const current = queue.currentId ? lib.trackById.get(queue.currentId) : null;
  const user = get(queue.user), active = get(queue.active);
  const from = sourceLabel(lib, source);
  const groups = queueGroups(lib, labels, queue.user.filter((id) => lib.trackById.has(id)));
  // a lineup can be folded away (it keeps its place in the queue)
  const [folded, setFolded] = useState<ReadonlySet<string>>(new Set());
  const fold = (k: string) => setFolded((f) => { const n = new Set(f); if (n.has(k)) n.delete(k); else n.add(k); return n; });
  const foldBtn = (k: string, n: number) => <button key={`fold-${k}`} className="btn btn-ghost !p-1" aria-expanded={!folded.has(k)} title={folded.has(k) ? `Show ${n} songs` : 'Fold this lineup'} onClick={() => fold(k)}>{folded.has(k) ? <ChevronRight size={16} /> : <ChevronDown size={16} />}</button>;
  return (
    <div className="space-y-6">
      <h1 className="text-2xl font-bold">Queue</h1>
      {current && <section><h2 className="mb-2 !text-sm font-semibold !leading-snug uppercase tracking-wider text-muted [font-stretch:100%] [font-variation-settings:normal]">Now playing</h2><div className="card overflow-hidden"><TrackTable tracks={[current]} source="track" covers /></div></section>}
      {groups.map((g, gi) => { const gt = get(g.ids); const k = `u${g.from}`; return (
        <section key={k}>
          <div className="mb-2 flex items-center justify-between gap-2"><h2 className="flex min-w-0 flex-wrap items-center gap-x-1 !text-sm font-semibold !leading-snug uppercase tracking-wider text-muted [font-stretch:100%] [font-variation-settings:normal]">{foldBtn(k, gt.length)}Lineup · from {(() => { const m = /^([A-Za-z ]{2,14}):\s+(.+)$/.exec(g.label); return <>{m && <span>{m[1]}:</span>}<span className="min-w-0 max-w-full truncate normal-case text-fg">{m ? m[2] : g.label}</span></>; })()}</h2>
            <div className="flex gap-1">{gt.length > 1 && <button className="btn btn-ghost" onClick={() => shuffleQueuedRange(g.from, g.ids.length)}><Shuffle size={14} />Shuffle</button>}<button className="btn btn-ghost" onClick={() => clearQueuedRange(g.from, g.ids.length)}>Clear</button></div></div>
          {!folded.has(k) && <div className="card divide-y divide-line/60">{gt.map((t, j) => { const i = g.from + j; return (
            <div key={`${t.id}-${i}`} className="flex items-center gap-3 px-3 py-2"><Cover hash={t.cover} seed={t.albumTitle ?? t.title} className="w-10 shrink-0" /><div className="min-w-0 flex-1"><div className="truncate text-sm font-medium">{t.title}</div><div className="truncate text-xs text-muted">{t.artistName}</div></div>
              <button className="p-1 text-muted hover:text-fg disabled:opacity-30" aria-label="Move up" disabled={i === 0} onClick={() => moveQueued(i, i - 1)}><ArrowUp size={15} /></button>
              <button className="p-1 text-muted hover:text-fg disabled:opacity-30" aria-label="Move down" disabled={i === user.length - 1} onClick={() => moveQueued(i, i + 1)}><ArrowDown size={15} /></button>
              <button className="p-1 text-muted hover:text-fg" aria-label="Remove" onClick={() => dequeue(i)}><X size={15} /></button></div>); })}</div>}
        </section>); })}
      {active.length > 0 && <section><div className="mb-2 flex items-center justify-between gap-2"><h2 className="flex min-w-0 flex-wrap items-center gap-x-1 !text-sm font-semibold !leading-snug uppercase tracking-wider text-muted [font-stretch:100%] [font-variation-settings:normal]">{foldBtn('active', active.length)}Lineup · from {from ? <SrcName s={from} /> : 'the album or list'}</h2>
        <div className="flex gap-1"><button className="btn btn-ghost" onClick={shuffleRest}><Shuffle size={14} />Shuffle</button><button className="btn btn-ghost" onClick={clearRest}>Clear</button></div></div>{!folded.has('active') && <div className="card overflow-hidden"><TrackTable tracks={active.slice(0, 100)} source="track" covers /></div>}</section>}
      {!current && !user.length && !active.length && !(queue.parked ?? []).length && <div className="text-sm text-muted">Nothing queued. Use the ⋯ menu on any track (or right-click it).</div>}
      {(queue.parked ?? []).map((g, gi) => { const gl = sourceLabel(lib, g.source); const tracks = get(g.ids); return (
        <section key={`p${gi}`}><div className="mb-2 flex items-center justify-between gap-2"><h2 className="flex min-w-0 flex-wrap items-center gap-x-1 !text-sm font-semibold !leading-snug uppercase tracking-wider text-muted [font-stretch:100%] [font-variation-settings:normal]">{foldBtn(`p${gi}`, tracks.length)}Lineup · from {gl ? <SrcName s={gl} /> : 'an earlier lineup'}</h2>
          <button className="btn btn-ghost" onClick={() => dropParked(gi)}>Clear</button></div>{!folded.has(`p${gi}`) && <div className="card overflow-hidden"><TrackTable tracks={tracks.slice(0, 100)} source="track" covers /></div>}</section>); })}
    </div>
  );
}
