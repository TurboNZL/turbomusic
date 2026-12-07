import { useState } from 'react';
import { Check, Plus, Trash2, X } from 'lucide-react';
import type { TrackData } from '@turbomusic/core';
import { appendTrack, removeTrack } from '../lib/defaults.ts';
import type { Library } from '../lib/derive.ts';
import { useEditor } from '../lib/editor.ts';
import { useStore } from '../lib/store.ts';
import { TrackPicker } from './forms.tsx';
import { Sortable } from './Sortable.tsx';

type Album = Library['albums'][number];

/**
 * Reorder, remove and add tracks, and place disc dividers. Without `release` it edits the album's own order ("All tracks", no discs);
 * with one it edits that release's tracklist and discs. Everything is a draft in this component until Done, so dragging and typing
 * a disc name never rebuilds the library (that was the lag).
 */
export function TracklistEditor({ album, lib, release, onDone }: { album: Album; lib: Library; release?: { id: string; trackIds: string[] }; onDone: () => void }) {
  const patch = useStore((s) => s.patch);
  const removeRecord = useStore((s) => s.remove);
  const edit = useEditor((s) => s.open);
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const [ids, setIds] = useState<string[]>(() => (release ? release.trackIds : album.trackIds).filter((id) => lib.trackById.has(id)));
  const [discs, setDiscs] = useState<{ trackId: string; name?: string }[]>(() => (release ? ((useStore.getState().rows.releases.get(release.id)?.data as { discs?: { trackId: string; name?: string }[] } | undefined)?.discs ?? []) : []));
  const rawAlbums = (trackId: string) => (useStore.getState().rows.tracks.get(trackId)?.data as TrackData | undefined)?.albums ?? [];
  const discAt = (id: string) => discs.find((d) => d.trackId === id);
  const save = () => {
    if (release) patch('releases', release.id, { trackIds: ids, discs: discs.filter((d) => ids.includes(d.trackId)) });
    else patch('albums', album.id, { trackOrder: ids });
  };
  const done = () => { save(); onDone(); };

  const chosen = ids.filter((id) => picked.has(id));
  const toggle = (id: string) => setPicked((p) => { const n = new Set(p); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const drop = (gone: string[]) => { setIds((x) => x.filter((id) => !gone.includes(id))); setDiscs((d) => d.filter((y) => !gone.includes(y.trackId))); setPicked(new Set()); };
  /** take a song out of the album's own link (it stays in the library) */
  const unlink = (id: string) => patch('tracks', id, { albums: rawAlbums(id).filter((l) => l.albumId !== album.id) });
  const takeOut = () => {
    if (!chosen.length) return;
    if (release) { drop(chosen); return; } // from a release only: the album still has them
    if (!confirm(`Take ${chosen.length} track${chosen.length === 1 ? '' : 's'} out of “${album.title}”? They stay in your library (as singles, unless another album has them).`)) return;
    for (const id of chosen) unlink(id);
    patch('albums', album.id, { trackOrder: album.trackIds.filter((id) => !chosen.includes(id)) });
    drop(chosen);
  };
  /** delete the chosen tracks for good: their records, audio links, votes' history stay in the log but the songs are gone */
  const deleteForGood = () => {
    if (!chosen.length) return;
    const names = chosen.slice(0, 5).map((id) => lib.trackById.get(id)?.title ?? '').join(', ') + (chosen.length > 5 ? `, and ${chosen.length - 5} more` : '');
    if (!confirm(`Delete ${chosen.length} track${chosen.length === 1 ? '' : 's'} from your library?\n\n${names}\n\nThey disappear from every album, release and playlist. The audio files stay on the server until you clean them up. This cannot be undone.`)) return;
    patch('albums', album.id, { trackOrder: album.trackIds.filter((id) => !chosen.includes(id)) });
    for (const id of chosen) removeRecord('tracks', id);
    drop(chosen);
  };
  const remove = (id: string) => {
    if (!release) { unlink(id); patch('albums', album.id, { trackOrder: removeTrack(album.trackIds, id) }); }
    drop([id]);
  };
  const addExisting = (id: string | null) => {
    if (!id || ids.includes(id)) return;
    if (!album.trackIds.includes(id)) {
      // the link added here goes first: a track's album, cover and genres come from its first link, and the user just put it here
      patch('tracks', id, { albums: [{ albumId: album.id, order: album.trackIds.length }, ...rawAlbums(id).filter((l) => l.albumId !== album.id)] });
      patch('albums', album.id, { trackOrder: appendTrack(album.trackIds, id) });
    }
    setIds((x) => appendTrack(x, id));
  };

  // a disc divider is a row of its own: drag it to where the next disc starts (the first song after it begins that disc); it may sit above the first song
  type Row = { k: 't'; id: string } | { k: 'd'; id: string; name?: string };
  const showDiscs = !!release;
  const rows: Row[] = ids.flatMap((id): Row[] => (showDiscs && discAt(id) ? [{ k: 'd', id, name: discAt(id)!.name }, { k: 't', id }] : [{ k: 't', id }]));
  const commit = (next: Row[]) => {
    const order: string[] = [], nd: { trackId: string; name?: string }[] = [];
    let pending: { name?: string } | null = null;
    for (const row of next) {
      if (row.k === 'd') { pending = pending ?? { name: row.name }; continue; } // two dividers in a row count once
      if (pending) nd.push({ trackId: row.id, ...(pending.name ? { name: pending.name } : {}) });
      pending = null; order.push(row.id);
    }
    setIds(order); setDiscs(nd);
  };
  const free = ids.find((id) => !discAt(id));
  const discNumber = (i: number) => rows.slice(0, i + 1).filter((y) => y.k === 'd').length + (rows[0]?.k === 'd' ? 0 : 1);

  return (
    <div className="card overflow-hidden">
      <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2 text-sm">
        <label className="flex items-center gap-2"><input type="checkbox" checked={chosen.length > 0 && chosen.length === ids.length} ref={(el) => { if (el) el.indeterminate = chosen.length > 0 && chosen.length < ids.length; }} onChange={(e) => setPicked(e.target.checked ? new Set(ids) : new Set())} />{chosen.length ? `${chosen.length} selected` : release ? 'Editing this release' : 'Editing all tracks'}</label>
        {chosen.length > 0 && <>
          <button className="btn !py-1 text-xs" onClick={takeOut}><X size={13} />{release ? 'Take out of this release' : 'Take out of the album'}</button>
          {!release && <button className="btn !py-1 text-xs text-bad" onClick={deleteForGood}><Trash2 size={13} />Delete {chosen.length}…</button>}</>}
        <button className="btn btn-accent ml-auto !py-1" onClick={done}><Check size={14} />Done</button>
      </div>
      <Sortable items={rows} keyOf={(x) => (x.k === 'd' ? `d:${x.id}` : x.id)} onReorder={commit} className="divide-y divide-line/60" rowClass="bg-surface"
        render={(x, { handle, index: i }) => {
          if (x.k === 'd') return (
            <div className="flex items-center gap-2 border-y border-dashed border-accent/60 px-3 py-1 text-xs text-accent">{handle}<span className="shrink-0 font-medium">Disc {discNumber(i)}</span>
              <input className="input !w-48 !py-0.5 text-xs max-sm:!w-28" aria-label="Disc name" placeholder="Name (shown instead of “Disc N”)" value={x.name ?? ''} onChange={(e) => setDiscs((d) => d.map((y) => (y.trackId === x.id ? { ...y, name: e.target.value || undefined } : y)))} />
              <button className="ml-auto px-1 text-muted hover:text-bad" aria-label="Remove this disc divider" onClick={() => setDiscs((d) => d.filter((y) => y.trackId !== x.id))}><X size={14} /></button></div>);
          const id = x.id, t = lib.trackById.get(id)!;
          return (
            <div className="flex items-center gap-2 px-3 py-2">
              {handle}
              <input type="checkbox" aria-label={`Select ${t.title}`} checked={picked.has(id)} onChange={() => toggle(id)} />
              <span className="w-6 text-center text-sm text-muted">{rows.slice(0, i).filter((y) => y.k === 't').length + 1}</span>
              <div className="min-w-0 flex-1"><div className="truncate text-sm font-medium">{t.title}</div><div className="truncate text-xs text-muted">{t.artistName}</div></div>
              <button className="btn btn-ghost !p-1.5 text-bad" aria-label={`Remove ${t.title} from ${release ? 'this release' : 'this album'}`} onClick={() => remove(id)}><X size={15} /></button>
            </div>);
        }} />
      {showDiscs && free && <div className="border-t border-line p-2"><button className="btn btn-ghost !py-0.5 text-xs" onClick={() => setDiscs((d) => [...d, { trackId: free }])}>Add a disc divider (then drag it where the disc starts)</button></div>}
      <div className="flex flex-wrap items-center gap-3 border-t border-line p-3">
        <div className="w-64 max-w-full"><TrackPicker value={null} onChange={addExisting} /></div>
        <span className="text-xs text-muted">adds an existing track</span>
        <button className="btn ml-auto" onClick={() => { save(); onDone(); edit({ kind: 'new-track', id: album.id }); }}><Plus size={15} />New track</button>
      </div>
    </div>
  );
}
