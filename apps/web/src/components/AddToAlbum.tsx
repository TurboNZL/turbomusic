import { Select, albumOptions } from './Select.tsx';
import { fmtDate } from './SingleCard.tsx';
import { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Plus } from 'lucide-react';
import { newAlbumData } from '../lib/defaults.ts';
import type { TrackData } from '@turbomusic/core';
import { useLibrary } from '../lib/derive.ts';
import { defaultChoice, planAddToAlbum, type ReleaseChoice } from '../lib/albumOps.ts';
import { useStore } from '../lib/store.ts';
import { Field, Modal } from './forms.tsx';
import { plural } from '../lib/cn.ts';
import { Cover } from './Cover.tsx';
import { useEditor } from '../lib/editor.ts';
import { suggestAlbums } from '../lib/albumSuggest.ts';

/** Write what planAddToAlbum worked out: the track's link, the album order and the releases. */
export function useAddToAlbum() {
  const lib = useLibrary();
  const { put, patch } = useStore();
  return (trackId: string, albumId: string, choice: ReleaseChoice) => {
    const album = lib.albumById.get(albumId);
    const raw = useStore.getState().rows.tracks.get(trackId)?.data as TrackData | undefined;
    if (!album || !raw) return;
    const plan = planAddToAlbum(lib, raw, trackId, album, choice);
    put('tracks', { ...raw, albums: plan.trackAlbums }, trackId);
    patch('albums', album.id, { trackOrder: plan.trackOrder });
    for (const a of plan.releaseAppends) patch('releases', a.id, { trackIds: a.trackIds });
    if (plan.newRelease) put('releases', plan.newRelease);
    if (plan.singleRelease) put('releases', plan.singleRelease);
  };
}

/** Which releases of the chosen album the track joins. Shown when a track is put on an album. */
export function ReleaseChoicePicker({ albumId, trackTitle, hasOwnCover, cover, value, onChange }: {
  albumId: string; trackTitle: string; hasOwnCover: boolean; cover: string | null; value: ReleaseChoice; onChange: (c: ReleaseChoice) => void;
}) {
  const lib = useLibrary();
  const album = lib.albumById.get(albumId);
  if (!album) return null;
  const releases = lib.releases.filter((r) => r.albumId === albumId);
  const toggle = (id: string, on: boolean) => onChange({ ...value, releaseIds: on ? [...value.releaseIds, id] : value.releaseIds.filter((x) => x !== id) });
  return (
    <fieldset className="space-y-2 rounded-theme border border-line p-3">
      <legend className="px-1 text-sm font-medium">Releases of {album.title}</legend>
      <p className="text-xs text-muted">{hasOwnCover
        ? 'This track has its own cover, so it starts as the album’s single. You can also add it to existing releases.'
        : 'This track has no cover of its own, so it joins the default release. Pick others if it belongs on them too.'}</p>
      <label className="flex items-center gap-3 text-sm">
        <input type="checkbox" checked={value.newRelease || !!value.asSingle} onChange={(e) => onChange({ ...value, newRelease: e.target.checked, asSingle: false })} />
        <Cover hash={cover} seed={trackTitle} className="h-9 w-9 shrink-0" />
        <span className="min-w-0 flex-1"><span className="block truncate font-medium">Single in {album.title}</span><span className="block text-xs text-muted">{hasOwnCover ? 'uses the song’s own cover and date; ' : ''}it stays on the Singles page and opens the song’s own page</span></span>
      </label>
      {releases.map((r) => (
        <label key={r.id} className="flex items-center gap-3 text-sm">
          <input type="checkbox" checked={value.releaseIds.includes(r.id)} onChange={(e) => toggle(r.id, e.target.checked)} />
          <Cover hash={r.cover ?? album.cover} seed={r.title} className="h-9 w-9 shrink-0" />
          <span className="min-w-0 flex-1"><span className="block truncate font-medium">{r.title}{album.defaultReleaseId === r.id && <span className="chip ml-2">default</span>}</span>
            <span className="block text-xs text-muted">{r.releaseDate ? fmtDate(r.releaseDate) : 'undated'} · {plural(r.trackIds.length, 'track')}</span></span>
        </label>))}
    </fieldset>
  );
}

/** "Add to album…" for a track (usually a single): pick the album, then which releases it joins. */
export function AddToAlbumDialog({ trackId, onClose }: { trackId: string; onClose: () => void }) {
  const lib = useLibrary();
  const add = useAddToAlbum();
  const track = lib.trackById.get(trackId);
  const [albumId, setAlbumId] = useState('');
  const [choice, setChoice] = useState<ReleaseChoice>({ releaseIds: [], newRelease: false });
  const { put, patch } = useStore();
  const nav = useNavigate();
  const edit = useEditor((st) => st.open);
  const [into, setInto] = useState('');
  const [fresh, setFresh] = useState<string | null>(null); // title of the album to create, null = pick an existing one
  if (!track) return null;
  /** A new album built from this single: same credits and genres, one release (the single's own edition, with its cover and date). */
  const createAlbum = () => {
    const raw = useStore.getState().rows.tracks.get(trackId)?.data as TrackData | undefined;
    const title = (fresh ?? '').trim();
    if (!raw || !title) return;
    const albumId = put('albums', newAlbumData({ title, credits: raw.credits ?? [], genres: raw.genres ?? [], cover: raw.cover ?? null, trackOrder: [trackId] }));
    const releaseId = put('releases', { albumId, title, cover: raw.cover ?? null, releaseDate: raw.releaseDate ?? null, trackIds: [trackId] });
    patch('albums', albumId, { defaultReleaseId: releaseId });
    patch('tracks', trackId, { albums: [{ albumId, order: 0 }, ...(raw.albums ?? [])], syncWithAlbumCredits: true });
    onClose();
    nav(`/albums/${albumId}`);
  };
  const hasOwnCover = !!track.cover;
  const suggestions = useMemo(() => suggestAlbums(lib, track), [lib, track]);
  const pick = (id: string) => {
    setAlbumId(id);
    const a = lib.albumById.get(id);
    if (a) setChoice(defaultChoice(lib, a, hasOwnCover));
  };
  return (
    <Modal title={`Add “${track.title}” to an album`} onClose={onClose} footer={<div className="ml-auto flex gap-2">
      <button className="btn btn-ghost" onClick={onClose}>Cancel</button>
      {fresh !== null
        ? <button className="btn btn-accent" disabled={!fresh.trim()} onClick={createAlbum}>Create album</button>
        : <button className="btn btn-accent" disabled={!albumId} onClick={() => { add(trackId, albumId, choice); onClose(); }}>Add to album</button>}</div>}>
      {fresh !== null
        ? <>
            <Field label="New album title"><input className="input" autoFocus value={fresh} onChange={(e) => setFresh(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && createAlbum()} /></Field>
            <p className="text-xs text-muted">The album gets this track’s credits, genres, cover and release date, with the track as its first release. Add the other tracks afterwards.</p>
            <button className="btn btn-ghost" onClick={() => setFresh(null)}>Pick an existing album instead</button></>
        : <>
            {suggestions.length > 0 && <div className="space-y-1.5"><div className="text-xs font-medium text-muted">Likely albums (same artist, closest in time)</div>
              <div className="flex flex-wrap gap-2">{suggestions.map((a) => (
                <button key={a.id} className={`flex items-center gap-2 rounded-theme border px-2 py-1 text-left text-sm ${albumId === a.id ? 'border-accent bg-accent/10' : 'border-line hover:bg-hover'}`} onClick={() => pick(a.id)}>
                  <Cover hash={a.cover} seed={a.title} className="h-8 w-8 shrink-0" /><span className="min-w-0"><span className="block max-w-[11rem] truncate font-medium">{a.title}</span><span className="block text-xs text-muted">{a.releaseDate ? a.releaseDate.slice(0, 10) : 'no date'}</span></span></button>))}</div></div>}
            <Field label="Album"><Select value={albumId} options={albumOptions(lib, 'Choose an album…')} onChange={pick} /></Field>
            <button className="btn" onClick={() => setFresh(track.title)}><Plus size={15} />New album from this track</button></>}
      {fresh === null && albumId && <ReleaseChoicePicker albumId={albumId} trackTitle={track.title} hasOwnCover={hasOwnCover} cover={track.cover} value={choice} onChange={setChoice} />}
      {fresh === null && albumId && (() => {
        const others = (lib.albumById.get(albumId)?.trackIds ?? []).filter((id) => id !== trackId).map((id) => lib.trackById.get(id)).filter((t) => !!t);
        return others.length > 0 && <Field label="Or merge it into a song already on this album" hint="For when this single IS one of the album's songs: the two become one song (you choose which details to keep on the next screen) and the single can stay as a release.">
          <div className="flex gap-2"><div className="min-w-0 flex-1"><Select value={into} onChange={setInto} searchable placeholder="Choose a song…" options={[{ value: '', label: 'Choose a song…' }, ...others.map((t) => ({ value: t.id, label: t.title }))]} /></div>
            <button className="btn" disabled={!into} onClick={() => { onClose(); edit({ kind: 'merge-tracks', id: `${into},${trackId}` }); }}>Merge…</button></div></Field>;
      })()}
    </Modal>
  );
}
