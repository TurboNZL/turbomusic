import { useMemo, useState } from 'react';
import { GitMerge } from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { leaveRemoved } from '../lib/leave.ts';
import { statsPath } from '../lib/entityStats.ts';
import type { TrackData } from '@turbomusic/core';
import { useLibraryLive } from '../lib/derive.ts';
import { useStore } from '../lib/store.ts';
import { logJournal } from '../lib/journal.ts';
import { planMerge, planPreRelease, planShareVersions, suggestKeeper } from '../lib/mergeTracks.ts';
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
  // 'one': the tracks become one (same song, different entry); 'both': same song, different title (they stay, share audio and rating);
  // 'versions': other recordings of the song (remix, remaster, live): they stay with their own audio, only the votes and rating are pooled;
  // 'pre': leaks and demos tied to the released track
  const [mode, setMode] = useState<'one' | 'both' | 'versions' | 'pre'>('one');
  const [keepSingle, setKeepSingle] = useState(true);
  // every album any of the copies is on, with its cover: tick the ones the merged song stays on
  const albumList = useMemo(() => {
    const seen = new Set<string>();
    for (const t of tracks) for (const l of t.albums ?? []) if (lib.albumById.get(l.albumId)) seen.add(l.albumId);
    return [...seen].map((id) => lib.albumById.get(id)!);
  }, [lib, ids]); // eslint-disable-line react-hooks/exhaustive-deps
  const [leaveOut, setLeaveOut] = useState<Set<string>>(new Set());
  const albumIds = albumList.filter((a) => !leaveOut.has(a.id)).map((a) => a.id);
  const single = useMemo(() => planMerge(lib, keepId, ids, raw, { keepSingle: true })?.newReleases.length ?? 0, [lib, keepId, ids]); // eslint-disable-line react-hooks/exhaustive-deps
  const plan = useMemo(() => planMerge(lib, keepId, ids, raw, { keepSingle: keepSingle && single > 0, albumIds }), [lib, keepId, ids, keepSingle, single, leaveOut]); // eslint-disable-line react-hooks/exhaustive-deps
  const share = useMemo(() => (mode === 'pre' ? planPreRelease(lib, keepId, ids) : planShareVersions(lib, keepId, ids, { shareAudio: mode === 'both' })), [lib, keepId, ids, mode]);
  if (tracks.length < 2) return null;

  const runShare = () => {
    if (!share) return;
    const { patch } = useStore.getState();
    for (const p of share.patches) patch('tracks', p.id, p.patch);
    const keep = lib.trackById.get(share.keepId)!;
    logJournal('edit', mode === 'pre' ? `Tied ${share.patches.length} pre-release version${share.patches.length === 1 ? '' : 's'} to ${keep.title}` : `Linked ${share.patches.length + 1} recordings of ${keep.title}`, keep.artistName);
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
    <Modal title="Merge duplicate tracks" onClose={onClose} footer={<div className="ml-auto flex gap-2"><button className="btn btn-ghost" onClick={onClose}>Cancel</button>
      <button className="btn btn-accent" disabled={mode === 'one' ? !plan : !share} onClick={run}><GitMerge size={15} />{mode === 'one' ? 'Merge into one' : mode === 'pre' ? 'Tie them' : 'Link them'}</button></div>}>
      <div className="space-y-1" role="radiogroup" aria-label="How the tracks are related">
        <div className="text-xs font-semibold uppercase tracking-wider text-muted">How are these tracks related?</div>
        {([
          ['one', 'Same song, different entry', 'These tracks become ONE track that is entered everywhere they were: one audio file, one rating, one set of votes and plays. Pick which copy to keep in the next step; where it has gaps, the others fill them in (links, cover, genres, audio), and the other copies are deleted. Best for a single that is exactly the same as its album track.'],
          ['both', 'Same song, different title', 'These tracks share one audio file, one rating and one set of votes, like the option above, but stay separate entries: each keeps its own title, album, page, credits, links and play history, and nothing is deleted. Best when one recording sits under another title or on another album. The audio file of the others is replaced by the kept copy\u2019s (their old file stays in storage).'],
          ['versions', 'Same song, different recording', 'These tracks ONLY merge their rating: votes, thumbs and rating are counted on the main recording you pick, and they are not asked about twice in Rank. Each keeps its own audio, title and album, and nothing is deleted. Best for a remix, remaster, live take or edit that is not different enough to deserve its own rating.'],
          ['pre', 'Pre-release version', 'Is a copy a leak, a demo or another unreleased version of a song that has come out? Pick the released track in the next step; the others are tied to it. They keep their own info, audio and stats but leave lists, shuffle and ranking until you untie them in the released track\u2019s editor.'],
        ] as const).map(([m, title, hint]) => (
          <label key={m} className={cn('flex cursor-pointer items-start gap-2 rounded-theme border px-3 py-2 text-sm', mode === m ? 'border-accent bg-raised/60' : 'border-line')}><input type="radio" name="mode" className="mt-1" checked={mode === m} onChange={() => setMode(m)} /><span><span className="font-medium">{title}</span><span className="block text-xs text-muted">{hint}</span></span></label>))}
      </div>
      {mode === 'one' && albumList.length > 1 && <div className="space-y-1"><div className="text-xs font-semibold uppercase tracking-wider text-muted">Keep it on these albums</div>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">{albumList.map((al) => { const on = !leaveOut.has(al.id); return (
          <label key={al.id} className={cn('flex cursor-pointer items-center gap-2 rounded-theme border p-1.5 text-xs', on ? 'border-accent bg-raised/60' : 'border-line opacity-70')}>
            <input type="checkbox" checked={on} onChange={() => setLeaveOut((cur) => { const n = new Set(cur); if (on) n.add(al.id); else n.delete(al.id); return n; })} />
            <Cover hash={al.cover} seed={al.title} className="w-9 shrink-0" /><span className="min-w-0 truncate font-medium">{al.title}</span></label>); })}</div></div>}
      {mode === 'one' && single > 0 && <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5" checked={keepSingle} onChange={(e) => setKeepSingle(e.target.checked)} /><span><span className="font-medium">Keep the single as a release</span><span className="block text-xs text-muted">Adds a release marked single to the album with the single’s cover and date, so the single stays on the Singles page and keeps its own stats page.</span></span></label>}
      <div className="text-xs font-semibold uppercase tracking-wider text-muted">{mode === 'one' ? 'Pick which song to keep' : mode === 'both' ? 'Pick which audio file and rating to keep' : mode === 'pre' ? 'Pick the released track' : 'Pick which recording is the main one'}</div>
      <p className="-mt-1 text-xs text-muted">{mode === 'one' ? 'The copy you pick keeps its title, artist and credits and takes everything the others have; whatever used the others (albums, playlists, eras, votes, plays, notes) uses it instead.' : mode === 'both' ? 'The others will play this copy\u2019s audio and use its rating; each keeps its own title and album.' : mode === 'pre' ? 'The others are tied to this track.' : 'Votes, thumbs and rating of the others are counted on this one; each keeps its own audio.'}</p>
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
      {mode === 'pre' && !!(share as { warning?: string | null } | null)?.warning && <p className="text-xs text-warn">{(share as { warning?: string | null } | null)?.warning}</p>}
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
