import { useState } from 'react';
import { Plus, Trash2, X } from 'lucide-react';
import type { TrackData } from '@turbomusic/core';
import { appendTrack, removeTrack } from '../lib/defaults.ts';
import type { Library } from '../lib/derive.ts';
import { useEditor } from '../lib/editor.ts';
import { useStore } from '../lib/store.ts';
import { TrackPicker } from './forms.tsx';
import { Sortable } from './Sortable.tsx';

type Album = Library['albums'][number];

/** Reorder, remove, and add tracks of one album. Order is saved on the album (`trackOrder`). */
export function TracklistEditor({ album, lib }: { album: Album; lib: Library }) {
  const patch = useStore((s) => s.patch);
  const removeRecord = useStore((s) => s.remove);
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const edit = useEditor((s) => s.open);
  const rawAlbums = (trackId: string) => (useStore.getState().rows.tracks.get(trackId)?.data as TrackData | undefined)?.albums ?? [];
  const setOrder = (order: string[]) => patch('albums', album.id, { trackOrder: order });
  const discs = (useStore((s) => s.rows.albums.get(album.id)?.data) as { discs?: { trackId: string; name?: string }[] } | undefined)?.discs ?? [];
  const setDiscs = (d: { trackId: string; name?: string }[]) => patch('albums', album.id, { discs: d });
  const discAt = (id: string) => discs.find((d) => d.trackId === id);
  const toggleDisc = (id: string) => setDiscs(discAt(id) ? discs.filter((d) => d.trackId !== id) : [...discs, { trackId: id }]);

  const chosen = album.trackIds.filter((id) => picked.has(id));
  const toggle = (id: string) => setPicked((p) => { const n = new Set(p); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  /** take the chosen tracks out of this album (they stay in the library) */
  const takeOut = () => {
    if (!chosen.length || !confirm(`Take ${chosen.length} track${chosen.length === 1 ? '' : 's'} out of “${album.title}”? They stay in your library (as singles, unless another album has them).`)) return;
    for (const id of chosen) patch('tracks', id, { albums: rawAlbums(id).filter((l) => l.albumId !== album.id) });
    setOrder(album.trackIds.filter((id) => !picked.has(id)));
    setPicked(new Set());
  };
  /** delete the chosen tracks for good: their records, audio links, votes' history stay in the log but the songs are gone */
  const deleteForGood = () => {
    if (!chosen.length) return;
    const names = chosen.slice(0, 5).map((id) => lib.trackById.get(id)?.title ?? '').join(', ') + (chosen.length > 5 ? `, and ${chosen.length - 5} more` : '');
    if (!confirm(`Delete ${chosen.length} track${chosen.length === 1 ? '' : 's'} from your library?\n\n${names}\n\nThey disappear from every album, release and playlist. The audio files stay on the server until you clean them up. This cannot be undone.`)) return;
    setOrder(album.trackIds.filter((id) => !picked.has(id)));
    for (const id of chosen) removeRecord('tracks', id);
    setPicked(new Set());
  };
  const remove = (id: string) => {
    patch('tracks', id, { albums: rawAlbums(id).filter((l) => l.albumId !== album.id) });
    setOrder(removeTrack(album.trackIds, id));
  };
  const addExisting = (id: string | null) => {
    if (!id) return;
    // the link added here goes first: a track's album, cover and genres come from its first link, and the user just put it here
    patch('tracks', id, { albums: [{ albumId: album.id, order: album.trackIds.length }, ...rawAlbums(id).filter((l) => l.albumId !== album.id)] });
    setOrder(appendTrack(album.trackIds, id));
  };

  return (
    <div className="card overflow-hidden">
      <div className="flex flex-wrap items-center gap-2 border-b border-line px-3 py-2 text-sm">
        <label className="flex items-center gap-2"><input type="checkbox" checked={chosen.length > 0 && chosen.length === album.trackIds.length} ref={(el) => { if (el) el.indeterminate = chosen.length > 0 && chosen.length < album.trackIds.length; }} onChange={(e) => setPicked(e.target.checked ? new Set(album.trackIds) : new Set())} />{chosen.length ? `${chosen.length} selected` : 'Select tracks'}</label>
        {chosen.length > 0 && <div className="ml-auto flex flex-wrap gap-2">
          <button className="btn !py-1 text-xs" onClick={takeOut}><X size={13} />Take out of the album</button>
          <button className="btn !py-1 text-xs text-bad" onClick={deleteForGood}><Trash2 size={13} />Delete {chosen.length}…</button></div>}
      </div>
      {(() => {
        // a disc divider is a row of its own: drag it to where the next disc starts (the first song after it begins that disc)
        type Row = { k: 't'; id: string } | { k: 'd'; id: string; name?: string };
        const rows: Row[] = album.trackIds.flatMap((id, i): Row[] => (i > 0 && discAt(id) ? [{ k: 'd', id, name: discAt(id)!.name }, { k: 't', id }] : [{ k: 't', id }]));
        const commit = (next: Row[]) => {
          const order: string[] = [], nd: { trackId: string; name?: string }[] = [];
          let pending: { name?: string } | null = null;
          for (const row of next) {
            if (row.k === 'd') { if (order.length) pending = pending ?? { name: row.name }; continue; }
            if (pending) nd.push({ trackId: row.id, ...(pending.name ? { name: pending.name } : {}) });
            pending = null; order.push(row.id);
          }
          patch('albums', album.id, { trackOrder: order, discs: nd });
        };
        const free = album.trackIds.find((id, i) => i > 0 && !discAt(id));
        return <>
          <Sortable items={rows} keyOf={(x) => (x.k === 'd' ? `d:${x.id}` : x.id)} onReorder={commit} className="divide-y divide-line/60" rowClass="bg-surface"
            render={(x, { handle, index: i }) => {
              if (x.k === 'd') return (
                <div className="flex items-center gap-2 border-y border-dashed border-accent/60 px-3 py-1 text-xs text-accent">{handle}<span className="shrink-0 font-medium">New disc</span>
                  <input className="input !w-40 !py-0.5 text-xs max-sm:!w-28" aria-label="Disc name" placeholder="Disc name (optional)" value={x.name ?? ''} onChange={(e) => setDiscs(discs.map((d) => (d.trackId === x.id ? { ...d, name: e.target.value || undefined } : d)))} />
                  <button className="ml-auto px-1 text-muted hover:text-bad" aria-label="Remove this disc divider" onClick={() => toggleDisc(x.id)}><X size={14} /></button></div>);
              const id = x.id, t = lib.trackById.get(id)!;
              return (
                <div className="flex items-center gap-2 px-3 py-2">
                  {handle}
                  <input type="checkbox" aria-label={`Select ${t.title}`} checked={picked.has(id)} onChange={() => toggle(id)} />
                  <span className="w-6 text-center text-sm text-muted">{rows.slice(0, i).filter((y) => y.k === 't').length + 1}</span>
                  <div className="min-w-0 flex-1"><div className="truncate text-sm font-medium">{t.title}</div><div className="truncate text-xs text-muted">{t.artistName}</div></div>
                  <button className="btn btn-ghost !p-1.5 text-bad" aria-label={`Remove ${t.title} from this album`} onClick={() => remove(id)}><X size={15} /></button>
                </div>);
            }} />
          {free && <div className="border-t border-line p-2"><button className="btn btn-ghost !py-0.5 text-xs" onClick={() => toggleDisc(free)}>Add a disc divider (then drag it where the next disc starts)</button></div>}
        </>;
      })()}
      <div className="flex flex-wrap items-center gap-3 border-t border-line p-3">
        <div className="w-64 max-w-full"><TrackPicker value={null} onChange={addExisting} /></div>
        <span className="text-xs text-muted">adds an existing track</span>
        <button className="btn ml-auto" onClick={() => edit({ kind: 'new-track', id: album.id })}><Plus size={15} />New track</button>
      </div>
    </div>
  );
}
