import { useMemo, useState } from 'react';
import { GitMerge } from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { leaveRemoved } from '../lib/leave.ts';
import { statsPath } from '../lib/entityStats.ts';
import type { TrackData } from '@turbomusic/core';
import { useLibraryLive } from '../lib/derive.ts';
import { useStore } from '../lib/store.ts';
import { logJournal } from '../lib/journal.ts';
import { lengthsDiffer, planMerge, planPreRelease, suggestKeeper, titlesDiffer } from '../lib/mergeTracks.ts';
import { allSpotifyUrls } from '../lib/spotifyLinks.ts';
import { cn } from '../lib/cn.ts';
import { Modal } from './forms.tsx';
import { Cover } from './Cover.tsx';
import { findDuplicates } from '../lib/duplicates.ts';

/** Merge tracks that are really one song (the single and the album version): pick the one to keep, see what happens, confirm. */
export function MergeTracksDialog({ ids, onClose }: { ids: string[]; onClose: () => void }) {
  const lib = useLibraryLive();
  // a selection of several songs (Shift-click rows, then Merge): each song joins the copies the library finds of it, and every group is merged at once
  const groups = useMemo(() => {
    const picked = new Set(ids);
    return findDuplicates(lib, { fuzzy: true }).filter((g) => g.ids.some((id) => picked.has(id))).map((g) => g.ids);
  }, [lib, ids]);
  if (groups.length > 1) return <MergeManyDialog groups={groups} onClose={onClose} />;
  return <MergeOneDialog ids={groups.length === 1 && ids.length < 2 ? groups[0] : ids} onClose={onClose} />;
}

/** Several songs at once: one line per song with the copy to keep (the one with the most votes unless you pick another). */
function MergeManyDialog({ groups, onClose }: { groups: string[][]; onClose: () => void }) {
  const lib = useLibraryLive();
  const nav = useNavigate();
  const rows = groups.map((g) => g.flatMap((id) => lib.trackById.get(id) ?? [])).filter((g) => g.length > 1);
  const [keep, setKeep] = useState<Record<number, string>>(() => Object.fromEntries(rows.map((g, i) => [i, suggestKeeper(g).id])));
  const raw = (id: string) => useStore.getState().rows.tracks.get(id)?.data as Partial<TrackData> | undefined;
  const run = () => {
    const { patch, remove, put } = useStore.getState();
    let n = 0;
    rows.forEach((g, i) => {
      const plan = planMerge(lib, keep[i], g.map((t) => t.id), raw, { keepSingle: true });
      if (!plan) return;
      patch('tracks', plan.keepId, plan.keep);
      for (const p of plan.patches) patch(p.table, p.id, p.patch);
      for (const d of plan.deletes) remove(d.table, d.id);
      for (const r of plan.newReleases) put('releases', r);
      for (const id of plan.removeIds) { remove('tracks', id); leaveRemoved(nav, 'track', id, { to: statsPath('track', plan.keepId), fallback: '/tracks' }); }
      n += 1;
    });
    logJournal('edit', `Merged the copies of ${n} songs`, '');
    onClose();
  };
  return (
    <Modal title={`Merge ${rows.length} songs`} onClose={onClose} footer={<div className="ml-auto flex gap-2"><button className="btn btn-ghost" onClick={onClose}>Cancel</button><button className="btn btn-accent" disabled={!rows.length} onClick={run}><GitMerge size={15} />Merge all</button></div>}>
      <p className="text-sm text-muted">Each song below was found more than once. In every group the copy you pick stays, takes what the others had (albums, votes, plays, links) and the others are deleted. Use the one-song dialog (select a single song) for the other ways to link recordings.</p>
      <div className="space-y-2">{rows.map((g, i) => (
        <div key={g[0].id} className="divide-y divide-line/60 rounded-theme border border-line" role="radiogroup" aria-label={`Copy of ${g[0].title} to keep`}>
          {g.map((t) => (
            <label key={t.id} className={cn('flex cursor-pointer items-center gap-3 px-3 py-2 text-sm hover:bg-raised/60', keep[i] === t.id && 'bg-raised/60')}>
              <input type="radio" name={`keep-${i}`} checked={keep[i] === t.id} onChange={() => setKeep((k) => ({ ...k, [i]: t.id }))} />
              <Cover hash={t.cover} seed={t.albumTitle ?? t.title} className="w-9 shrink-0" />
              <span className="min-w-0 flex-1"><span className="block truncate font-medium">{t.title}</span><span className="block truncate text-xs text-muted">{t.albumTitle ?? 'single'} · {t.comparisons} comparisons{t.file ? ' · has audio' : ''}</span></span>
              {keep[i] === t.id && <span className="chip shrink-0">keep</span>}
            </label>))}
        </div>))}</div>
    </Modal>
  );
}

function MergeOneDialog({ ids, onClose }: { ids: string[]; onClose: () => void }) {
  const lib = useLibraryLive();
  const nav = useNavigate();
  const tracks = ids.flatMap((id) => lib.trackById.get(id) ?? []);
  const [keepId, setKeepId] = useState(() => (tracks.length ? suggestKeeper(tracks).id : ''));
  const raw = (id: string) => useStore.getState().rows.tracks.get(id)?.data as Partial<TrackData> | undefined;
  // two choices (owner, 22 Dec): 'one' = Permanent merge (the tracks become one, the others are deleted); 'pre' = Loose link (reversible: the
  // others are tied to the kept track, keep their own audio and stats, leave lists, shuffle and ranking, and show "[U]" until untied)
  const [mode, setMode] = useState<'one' | 'pre'>('one');
  const [keepSingle, setKeepSingle] = useState(true);
  // titles that differ in capitalisation or spelling (not only in a "feat." part) are a hint that each entry may want to keep its own
  const titleHint = useMemo(() => titlesDiffer(tracks.map((t) => t.title)), [tracks]); // eslint-disable-line react-hooks/exhaustive-deps
  const [entryTitlesPick, setEntryTitlesPick] = useState<boolean | null>(null);
  const entryTitles = entryTitlesPick ?? titleHint;
  const [alias, setAlias] = useState(false); // off unless asked
  const lengthHint = useMemo(() => lengthsDiffer(tracks.map((t) => t.sourceSeconds ?? null)), [tracks]); // eslint-disable-line react-hooks/exhaustive-deps
  // every album any of the copies is on, with its cover: tick the ones the merged song stays on
  const albumList = useMemo(() => {
    const seen = new Set<string>();
    for (const t of tracks) for (const l of t.albums ?? []) if (lib.albumById.get(l.albumId)) seen.add(l.albumId);
    return [...seen].map((id) => lib.albumById.get(id)!);
  }, [lib, ids]); // eslint-disable-line react-hooks/exhaustive-deps
  const [leaveOut, setLeaveOut] = useState<Set<string>>(new Set());
  const albumIds = albumList.filter((a) => !leaveOut.has(a.id)).map((a) => a.id);
  const single = useMemo(() => planMerge(lib, keepId, ids, raw, { keepSingle: true })?.newReleases.length ?? 0, [lib, keepId, ids]); // eslint-disable-line react-hooks/exhaustive-deps
  const plan = useMemo(() => planMerge(lib, keepId, ids, raw, { keepSingle: keepSingle && single > 0, albumIds, entryTitles, alias }), [lib, keepId, ids, keepSingle, single, leaveOut, entryTitles, alias]); // eslint-disable-line react-hooks/exhaustive-deps
  const share = useMemo(() => planPreRelease(lib, keepId, ids), [lib, keepId, ids]);
  if (tracks.length < 2) return null;

  const runShare = () => {
    if (!share) return;
    const { patch } = useStore.getState();
    for (const p of share.patches) patch('tracks', p.id, p.patch);
    const keep = lib.trackById.get(share.keepId)!;
    logJournal('edit', `Loosely linked ${share.patches.length} track${share.patches.length === 1 ? '' : 's'} to ${keep.title}`, keep.artistName);
    onClose();
  };
  const run = () => {
    if (mode !== 'one') { runShare(); return; }
    if (!plan) return;
    const { patch, remove, put } = useStore.getState();
    patch('tracks', plan.keepId, plan.keep);
    for (const p of plan.patches) patch(p.table, p.id, p.patch);
    for (const d of plan.deletes) remove(d.table, d.id);
    for (const r of plan.newReleases) put('releases', r);
    for (const id of plan.removeIds) { remove('tracks', id); leaveRemoved(nav, 'track', id, { to: statsPath('track', plan.keepId), fallback: '/tracks' }); }
    const keep = lib.trackById.get(plan.keepId)!;
    logJournal('edit', `Merged ${plan.removeIds.length + 1} copies of ${keep.title}`, keep.artistName);
    onClose();
  };
  return (
    <Modal title="Merge or link tracks" onClose={onClose} footer={<div className="ml-auto flex gap-2"><button className="btn btn-ghost" onClick={onClose}>Cancel</button>
      <button className="btn btn-accent" disabled={mode === 'one' ? !plan : !share} onClick={run}><GitMerge size={15} />{mode === 'one' ? 'Merge for good' : 'Link them'}</button></div>}>
      <div className="space-y-1" role="radiogroup" aria-label="How the tracks are related">
        <div className="text-xs font-semibold uppercase tracking-wider text-muted">How are these tracks related?</div>
        {([
          ['one', 'Permanent merge', 'The same song entered twice (a single and its album version, a copy under another spelling). ONE track stays: it keeps the audio and the primary links of the copy you pick, takes the others\u2019 votes, ratings, plays, albums, lists and notes, and fills its gaps from them. The other copies are deleted. This cannot be undone.'],
          ['pre', 'Loose link', 'Reversible. The track you pick is the primary; the others are tied to it as secondary versions (a leak, a demo, an unreleased take). A secondary keeps its own info, audio and stats and shows a [U], but it does not play in shuffle or appear in lists, ranking or Rank: the primary stands in for it. Untie it any time in the primary\u2019s editor.'],
        ] as const).map(([m, title, hint]) => (
          <label key={m} className={cn('flex cursor-pointer items-start gap-2 rounded-theme border px-3 py-2 text-sm', mode === m ? 'border-accent bg-raised/60' : 'border-line')}><input type="radio" name="mode" className="mt-1" checked={mode === m} onChange={() => setMode(m)} /><span><span className="font-medium">{title}</span><span className="block text-xs text-muted">{hint}</span></span></label>))}
      </div>
      {mode === 'one' && albumList.length > 1 && <div className="space-y-1"><div className="text-xs font-semibold uppercase tracking-wider text-muted">Keep it on these albums</div>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">{albumList.map((al) => { const on = !leaveOut.has(al.id); return (
          <label key={al.id} className={cn('flex cursor-pointer items-center gap-2 rounded-theme border p-1.5 text-xs', on ? 'border-accent bg-raised/60' : 'border-line opacity-70')}>
            <input type="checkbox" checked={on} onChange={() => setLeaveOut((cur) => { const n = new Set(cur); if (on) n.add(al.id); else n.delete(al.id); return n; })} />
            <Cover hash={al.cover} seed={al.title} className="w-9 shrink-0" /><span className="min-w-0 truncate font-medium">{al.title}</span></label>); })}</div></div>}
      {mode === 'one' && <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5" checked={entryTitles} onChange={(e) => setEntryTitlesPick(e.target.checked)} /><span><span className="font-medium">Keep each entry’s own title</span><span className="block text-xs text-muted">{titleHint ? `The titles differ (${tracks.map((t) => `“${t.title}”`).join(' / ')}). ` : 'The titles are the same apart from feat./ft., so this is off. '}Each album entry that comes from another copy keeps the title it had. Everywhere else the track shows the kept copy’s title.</span></span></label>}
      {mode === 'one' && titleHint && <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5" checked={alias} onChange={(e) => setAlias(e.target.checked)} /><span><span className="font-medium">Keep the other title as an alias</span><span className="block text-xs text-muted">Search and imports (Spotify, play history) still find the song under the other title. Off by default: without it the other title is not kept except on the album entries above.</span></span></label>}
      {mode === 'one' && lengthHint && <p className="text-xs text-warn">These copies come from sources of different lengths ({lengthHint}). That often means a different recording (a live take, a remix, an edit): a permanent merge keeps ONE audio file, so consider a Loose link instead.</p>}
      {mode === 'one' && single > 0 && <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5" checked={keepSingle} onChange={(e) => setKeepSingle(e.target.checked)} /><span><span className="font-medium">Keep the single as a release</span><span className="block text-xs text-muted">Adds a release marked single to the album with the single’s cover and date, so the single stays on the Singles page and keeps its own stats page.</span></span></label>}
      <div className="text-xs font-semibold uppercase tracking-wider text-muted">{mode === 'one' ? 'Pick which song to keep' : 'Pick the primary track'}</div>
      <p className="-mt-1 text-xs text-muted">{mode === 'one' ? 'The copy you pick keeps its title, artist and credits and takes everything the others have; whatever used the others (albums, playlists, eras, votes, plays, notes) uses it instead.' : 'The others are tied to this track and stand behind it.'}</p>
      <div className="divide-y divide-line/60 rounded-theme border border-line" role="radiogroup" aria-label="Track to keep">
        {tracks.map((t) => (
          <label key={t.id} className={cn('flex cursor-pointer items-start gap-3 px-3 py-2.5 text-sm hover:bg-raised/60', keepId === t.id && 'bg-raised/60')}>
            <input type="radio" name="keep" className="mt-1" checked={keepId === t.id} onChange={() => setKeepId(t.id)} />
            <span className="min-w-0 flex-1"><span className="block truncate font-medium">{t.title}</span>
              <EnteredOn track={t} />
              <span className="block truncate text-xs text-muted">{t.artistName} · {t.comparisons} comparisons{t.file ? ' · has audio' : ''} · {allSpotifyUrls(t).length} Spotify link{allSpotifyUrls(t).length === 1 ? '' : 's'}{(t.memories ?? 0) ? ` · ${t.memories} memories` : ''}</span></span>
            {keepId === t.id && <span className="chip shrink-0">keep</span>}
          </label>))}
      </div>
      {mode === 'one' && plan && <AfterMerging lib={lib} keepId={keepId} plan={plan} albumIds={albumIds} keepSingle={keepSingle && single > 0} />}
      {mode === 'pre' && !!share?.warning && <p className="text-xs text-warn">{share.warning}</p>}
      {(mode === 'one' ? plan : share) && <ul className="list-disc space-y-0.5 pl-5 text-xs text-muted">{(mode === 'one' ? plan!.summary : share!.summary).map((s) => <li key={s}>{s}</li>)}</ul>}
    </Modal>
  );
}

/** Everything one copy of a song is entered on: each album with every release (and single) that holds it, or "a single on no album". */
function EnteredOn({ track }: { track: { id: string; albums?: { albumId: string }[]; title: string } }) {
  const lib = useLibraryLive();
  const entries: { key: string; cover: string | null | undefined; album: string; tag?: string }[] = [];
  const seenAlbum = new Set<string>();
  for (const r of [...lib.releases, ...lib.singleReleases]) {
    if (!r.trackIds.includes(track.id)) continue;
    const al = lib.albumById.get(r.albumId); if (!al) continue;
    seenAlbum.add(al.id);
    const single = lib.singleReleases.includes(r);
    entries.push({ key: r.id, cover: r.cover || al.cover, album: al.title, tag: single ? `Single: ${r.title || track.title}` : `Release: ${r.title || 'Standard'}` });
  }
  for (const l of track.albums ?? []) { const al = lib.albumById.get(l.albumId); if (al && !seenAlbum.has(al.id)) entries.push({ key: `a-${al.id}`, cover: al.cover, album: al.title }); }
  return (
    <span className="mt-1 flex flex-wrap items-center gap-1.5 text-xs"><span className="text-muted">Entered on</span>
      {entries.length ? entries.map((e) => <span key={e.key} className="inline-flex max-w-full items-center gap-1.5 rounded-full border border-line py-0.5 pl-0.5 pr-2"><Cover hash={e.cover} seed={e.album} className="w-5 shrink-0" /><span className="truncate">{e.album}{e.tag && <span className="text-muted"> [{e.tag}]</span>}</span></span>)
        : <span className="rounded-full border border-line px-2 py-0.5">no album: a single</span>}</span>);
}

/** One sentence of what the merged track will be (owner's wording, 22 Dec): where it is entered, what it keeps, its rating and plays. */
function AfterMerging({ lib, keepId, plan, albumIds, keepSingle }: { lib: ReturnType<typeof useLibraryLive>; keepId: string; plan: NonNullable<ReturnType<typeof planMerge>>; albumIds: string[]; keepSingle: boolean }) {
  const keep = lib.trackById.get(keepId);
  const f = plan.facts;
  const albums = albumIds.map((id) => lib.albumById.get(id)).flatMap((a) => (a ? [a] : []));
  const where = [...albums.map((a) => a.title), ...(keepSingle ? ['a single'] : [])];
  const parts: string[] = [];
  parts.push(f.lists ? `entered on all ${f.lists} tracklist${f.lists === 1 ? '' : 's'} the separate tracks were on` : 'entered where it already was');
  if (f.spotifyLinks > 1) parts.push(`keeping ${f.spotifyLinks} Spotify links (the first one plays)`);
  parts.push(`keeping its rating of ${keep?.effectiveRating ? keep.effectiveRating.toFixed(1) : 'none yet'} from ${f.keptComparisons} comparison${f.keptComparisons === 1 ? '' : 's'}${f.addedComparisons ? `, to which the ${f.addedComparisons} comparison${f.addedComparisons === 1 ? '' : 's'} of the others are added` : ''}`);
  if (f.playsMoved) parts.push(`adding ${f.playsMoved} play${f.playsMoved === 1 ? '' : 's'} for a total of ${f.playsTotal}`);
  return (
    <div className="rounded-theme border border-accent/50 bg-raised/40 p-2.5 text-sm"><div className="text-xs font-semibold uppercase tracking-wider text-muted">After merging</div>
      <p className="mt-1"><span className="font-medium">{keep?.title}</span> will be one track, {parts.join(', ')}.</p>
      {where.length > 0 && <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-xs"><span className="text-muted">On</span>{albums.map((al) => <span key={al.id} className="inline-flex items-center gap-1.5 rounded-full border border-line py-0.5 pl-0.5 pr-2"><Cover hash={al.cover} seed={al.title} className="w-5 shrink-0" />{al.title}</span>)}{keepSingle && <span className="rounded-full border border-line px-2 py-0.5">and as a single</span>}</div>}
      {!where.length && <p className="mt-1 text-xs text-muted">On no album: a single.</p>}
    </div>
  );
}
