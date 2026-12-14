import { useEffect, useRef, useState } from 'react';
import { PlayControls } from '../components/PlayControls.tsx';
import { readSession, takeCutShortPlay } from '../lib/session.ts';
import { useStore } from '../lib/store.ts';
import { canPlay } from '../lib/spotifyPlayer.ts';
import { Link } from 'react-router-dom';
import { HeartPulse, Play, Shuffle, Sparkles, Swords } from 'lucide-react';
import { useMemo } from 'react';
import { usePlayer } from '../lib/player.ts';
import { buildListens } from '../lib/listens.ts';
import { heardTrackIds, tasteScorer, tryNewPlaylist } from '../lib/heard.ts';
import { computeListenStats, dayKey } from '../lib/listenStats.ts';
import { Bars, fmtHours } from '../components/charts.tsx';
import { healthScore, pct as healthPct } from '../components/HealthHero.tsx';
import { Cover } from '../components/Cover.tsx';
import type { Library, Track } from '../lib/derive.ts';
import { useLibraryLive } from '../lib/derive.ts';
import { cn } from '../lib/cn.ts';
import { EloQuestions } from '../components/EloQuestions.tsx';
import { useMenu } from '../components/Menu.tsx';
import { useAlbumMenuItems } from '../components/entityMenus.tsx';
import { useTrackMenuItems } from '../components/TrackMenu.tsx';
import { RecapPrompt } from '../components/RecapPrompt.tsx';
import { addedTimes } from '../lib/addedAt.ts';
import { Journal } from '../components/Journal.tsx';

const ago = (ts: number) => { const m = Math.max(1, Math.round((Date.now() - ts) / 60000)); return m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`; };

function AlbumTile({ album, onMenu }: { album: Library['albums'][number]; onMenu: (a: Library['albums'][number]) => (e: React.MouseEvent) => void }) {
  return <Link to={`/albums/${album.id}`} onContextMenu={onMenu(album)} className="group w-36 shrink-0 space-y-1.5"><Cover hash={album.cover} seed={album.title} className="w-36 transition-transform group-hover:-translate-y-0.5" /><div className="truncate text-sm font-medium">{album.title}</div><div className="truncate text-xs text-muted">{album.artistName}</div></Link>;
}

function Tile({ label, value, to }: { label: string; value: string; to?: string }) {
  const body = <><div className="text-xs uppercase tracking-wider text-muted">{label}</div><div className="mt-1 text-2xl font-bold tabular-nums">{value}</div></>;
  return to ? <Link to={to} className="card block p-4 hover:bg-raised/50">{body}</Link> : <div className="card p-4">{body}</div>;
}

function Shelf({ title, to, children }: { title: string; to?: string; children: React.ReactNode }) {
  return <section className="space-y-2"><div className="flex items-baseline justify-between"><h2 className="text-lg font-semibold">{title}</h2>{to && <Link to={to} className="text-xs text-muted hover:text-fg">See all</Link>}</div>{children}</section>;
}

export function HomePage() {
  const lib = useLibraryLive();
  const play = usePlayer((s) => s.play);
  const menu = useMenu();
  const albumItems = useAlbumMenuItems();
  const trackItems = useTrackMenuItems();
  const albumMenu = (a: Library['albums'][number]) => menu.onContextMenu(albumItems(a), `Actions for ${a.title}`, a.id);
  const listens = useMemo(() => buildListens(lib), [lib]);

  const rated = lib.tracks.filter((t) => t.effectiveRating > 0.001);
  const avg = rated.length ? rated.reduce((s, t) => s + t.effectiveRating, 0) / rated.length : 0;
  // "complete" = enough votes to trust the rating, or a manual rating
  const done = lib.tracks.filter((t) => t.comparisons >= 3 || (t.initialRating ?? 0) > 0).length;
  const pct = lib.tracks.length ? Math.round((done / lib.tracks.length) * 100) : 0;

  // pick up where you left off: only when the LAST thing you played here was cut short (skipped, or stopped before ~90% of the track)
  const last = useMemo(() => {
    for (let i = listens.length - 1; i >= 0; i--) {
      const l = listens[i];
      if (l.source !== 'turbomusic') continue;
      const t = l.trackId ? lib.trackById.get(l.trackId) : undefined;
      if (!t || !canPlay(t)) continue; // the last play that can be played again; anything older is not "where you left off"
      const heard = l.ms / 1000;
      const finished = l.length ? heard >= 0.9 * l.length : !l.skipped;
      return finished || heard < 1 ? null : { t, at: l.ts, pos: heard };
    }
    return null;
  }, [listens, lib]);
  // the player's own saved state (kept every few seconds, so it survives a crash or a killed tab): it brings the queue back too
  const nowId = usePlayer((st) => st.queue.currentId);
  const saved = useMemo(() => {
    const sv = readSession();
    const t = sv?.snap.trackId ? lib.trackById.get(sv.snap.trackId) : undefined;
    return sv && t && canPlay(t) ? { sv, t } : null;
  }, [lib, nowId]); // eslint-disable-line react-hooks/exhaustive-deps
  const restore = usePlayer((st) => st.restore);
  const hereNow = !!saved && saved.t.id === nowId;
  const sn = saved?.sv.snap;
  const reachedEnd = !!sn && sn.duration > 0 && sn.position >= 0.9 * sn.duration; // a song that played to its end is not "left off", even as the last of the queue
  const cutShort = !!saved && !reachedEnd && (!!saved.sv.interrupted || (sn!.duration > 0 && sn!.position > 1));
  const last2 = saved && !hereNow && cutShort ? { t: saved.t, at: saved.sv.at, pos: saved.sv.snap.position, interrupted: !!saved.sv.interrupted, queued: saved.sv.snap.queue.user.length + saved.sv.snap.queue.active.length } : null;
  const resume = () => {
    if (saved && !hereNow) { restore(saved.sv.snap, { play: true }); return; }
    if (!last) return;
    const album = last.t.albumId ? lib.albumById.get(last.t.albumId) : undefined;
    const ids = album ? album.trackIds.filter((id) => canPlay(lib.trackById.get(id))) : [last.t.id];
    play(last.t.id, ids.length ? ids : [last.t.id], album ? { type: 'album', id: album.id } : { type: 'track', id: last.t.id }, last.pos);
  };
  const resumeInfo = last2 ?? (last ? { ...last, interrupted: false, queued: 0 } : null);
  // albums heard lately, newest first
  const recentAlbums = useMemo(() => {
    const seen = new Set<string>(), out: typeof lib.albums = [];
    for (let i = listens.length - 1; i >= 0 && out.length < 12; i--) { const t = listens[i].trackId ? lib.trackById.get(listens[i].trackId!) : undefined; const a = t?.albumId ? lib.albumById.get(t.albumId) : undefined; if (a && !seen.has(a.id)) { seen.add(a.id); out.push(a); } }
    return out;
  }, [listens, lib]);
  // loved tracks that have not been heard for a while
  const comeback = useMemo(() => {
    const lastHeard = new Map<string, number>();
    for (const l of listens) if (l.trackId) lastHeard.set(l.trackId, l.ts);
    const cutoff = Date.now() - 30 * 86_400_000;
    return lib.tracks.filter((t) => t.file && t.effectiveRating >= 8 && (lastHeard.get(t.id) ?? 0) < cutoff).sort((a, b) => b.effectiveRating - a.effectiveRating).slice(0, 6);
  }, [listens, lib]);
  // never-played tracks, a few per album: a premade playlist to get to know the rest of the library (they are kept out of the ranking until heard)
  const [shuffleSeed, setShuffleSeed] = useState(0);
  const unheardCount = useMemo(() => { const h = heardTrackIds(listens); return lib.tracks.filter((t) => !h.has(t.id) && canPlay(t)).length; }, [listens, lib]);
  // the random set is rolled once per "New mix" press, not every time the library refreshes under it
  const tryRef = useRef<{ seed: number; ids: string[] }>({ seed: -1, ids: [] });
  const tryNew = useMemo(() => {
    if (tryRef.current.seed === shuffleSeed && tryRef.current.ids.length) return tryRef.current.ids.map((id) => lib.trackById.get(id)).filter((t): t is Track => !!t);
    const f = tryNewPlaylist(lib.tracks, heardTrackIds(listens), canPlay, 25, 2, Math.random, tasteScorer(lib.tracks));
    tryRef.current = { seed: shuffleSeed, ids: f.map((t) => t.id) };
    return f;
  }, [listens, lib, shuffleSeed]); // eslint-disable-line react-hooks/exhaustive-deps
  const pickList = useMemo(() => (tryNew.length ? tryNew : [...lib.tracks].filter(canPlay).sort((x, y) => y.effectiveRating - x.effectiveRating).slice(0, 40)).map((t) => t.id), [tryNew, lib]);
  const pick = lib.trackById.get(pickList[0] ?? '');
  const newest = useMemo(() => { const at = addedTimes(lib.albums, lib.timeline); return [...lib.albums].sort((a, b) => (at.get(b.id) ?? 0) - (at.get(a.id) ?? 0)).slice(0, 12); }, [lib]);
  const month = useMemo(() => computeListenStats(listens, { from: Date.now() - 30 * 86_400_000 }), [listens]);
  const days = useMemo(() => Array.from({ length: 30 }, (_, i) => { const d = new Date(Date.now() - (29 - i) * 86_400_000); return { label: i % 5 === 0 || i === 29 ? d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' }) : '', full: d.toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' }), value: month.byDay.get(dayKey(d.getTime())) ?? 0 }; }), [month]);
  const allLib = useLibraryLive(true); // the same library the Health page scores (hidden and not imported things count there)
  const score = healthScore(allLib);

  return (
    <div className="min-w-0 space-y-8">
      {menu.element}
      <RecapPrompt lib={lib} />
      <section className="card relative overflow-hidden p-5 sm:p-6">
        <div className="pointer-events-none absolute -right-20 -top-24 h-72 w-72 rounded-full bg-accent/20 blur-3xl" aria-hidden />
        {resumeInfo && <div className="pointer-events-none absolute inset-0 -z-0 scale-125 opacity-30 blur-3xl saturate-150 [&>*]:!h-full [&>*]:!w-full [&>*]:!rounded-none" aria-hidden><Cover hash={resumeInfo.t.cover} seed={resumeInfo.t.albumTitle ?? resumeInfo.t.title} /></div>}
        <div className="pointer-events-none absolute -bottom-24 -left-16 h-64 w-64 rounded-full bg-accent/10 blur-3xl" aria-hidden />
        <div className="relative grid grid-cols-[6rem_minmax(0,1fr)] items-center gap-x-4 gap-y-3 sm:grid-cols-[7rem_minmax(0,1fr)] sm:gap-x-5" onContextMenu={resumeInfo ? menu.onContextMenu(trackItems(resumeInfo.t, resume), `Actions for ${resumeInfo.t.title}`, 'resume') : undefined}>
          {resumeInfo ? <>
            <Cover hash={resumeInfo.t.cover} seed={resumeInfo.t.albumTitle ?? resumeInfo.t.title} className="h-24 w-24 sm:row-span-2 sm:h-28 sm:w-28" />
            <div className="min-w-0 space-y-0.5 sm:self-end">
              <div className="text-xs uppercase tracking-wider text-muted">{resumeInfo?.interrupted ? 'Playback was interrupted: pick up where you left off' : 'Pick up where you left off'}</div>
              <div className="truncate text-2xl font-bold">{resumeInfo.t.title}</div>
              <div className="truncate text-sm text-muted">{resumeInfo.t.artistName}{resumeInfo.t.albumTitle ? ` · ${resumeInfo.t.albumTitle}` : ''} · {ago(resumeInfo.at)}</div>
              </div>
              <div className="col-span-2 flex flex-wrap gap-2 sm:col-span-1 sm:col-start-2 sm:self-start sm:pt-1 max-sm:[&>*]:flex-1"><button className="btn btn-accent max-w-full min-w-0 overflow-hidden whitespace-nowrap [&>span]:truncate" title={resumeInfo.queued > 0 ? `${resumeInfo.queued} more queued after it` : undefined} onClick={resume}><Play size={16} fill="currentColor" className="shrink-0" /><span>Resume at {Math.floor(resumeInfo.pos / 60)}:{String(Math.floor(resumeInfo.pos % 60)).padStart(2, '0')}</span></button>
                <Link to="/vote" className="btn whitespace-nowrap"><Swords size={16} />Keep ranking<span className="text-muted max-sm:hidden"> · {lib.tracks.length - done} to go</span></Link></div></>
          : pick ? <>
            <Cover hash={pick.cover} seed={pick.albumTitle ?? pick.title} className="h-24 w-24 sm:row-span-2 sm:h-28 sm:w-28" />
            <div className="min-w-0 space-y-0.5 sm:self-end">
              <div className="text-xs uppercase tracking-wider text-muted">{tryNew.length ? 'Something you have not heard' : 'One of your best'}</div>
              <div className="truncate text-2xl font-bold">{pick.title}</div>
              <div className="truncate text-sm text-muted">{pick.artistName}{pick.albumTitle ? ` · ${pick.albumTitle}` : ''}</div>
              </div>
              <div className="col-span-2 flex flex-wrap gap-2 sm:col-span-1 sm:col-start-2 sm:self-start sm:pt-1 max-sm:[&>*]:flex-1"><button className="btn btn-accent" onClick={() => play(pick.id, pickList, { type: 'search', id: tryNew.length ? 'Try something new' : 'Your best tracks' })}><Play size={16} fill="currentColor" />Play</button>
                <Link to="/vote" className="btn whitespace-nowrap"><Swords size={16} />Keep ranking<span className="text-muted max-sm:hidden"> · {lib.tracks.length - done} to go</span></Link></div></>
          : <div className="min-w-0 flex-1"><Link to="/albums" className="btn">Browse albums</Link></div>}
        </div>
      </section>
      {lib.tracks.filter((t) => t.file).length >= 3 && <EloQuestions />}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Tile label="Library" value={`${lib.tracks.length} tracks`} to="/tracks" />
        <Tile label="Avg. rating" value={avg.toFixed(2)} to="/stats?tab=library" />
        <Tile label="Ranked" value={`${pct}%`} to="/vote" />
        <Link to="/health" className="card flex items-center gap-3 p-4 hover:bg-raised/50"><div><div className="text-xs uppercase tracking-wider text-muted">Library health</div><div className={cn('mt-1 text-2xl font-bold tabular-nums', score >= 0.9 ? 'text-good' : score >= 0.6 ? 'text-warn' : 'text-bad')}>{healthPct(score)}</div></div><HeartPulse size={22} className="ml-auto text-muted" /></Link>
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-4 lg:grid-cols-3">
        <section className="card min-w-0 space-y-2 overflow-hidden p-5 lg:col-span-2">
          <div className="flex items-baseline justify-between"><h2 className="font-semibold">The last 30 days</h2><Link to="/stats" className="text-xs text-muted hover:text-fg">All stats</Link></div>
          {month.plays ? <><Bars data={days} format={fmtHours} height={110} /><p className="text-sm text-muted"><b className="text-fg">{fmtHours(month.ms)}</b> across {month.plays.toLocaleString()} plays{month.currentStreak ? ` · ${month.currentStreak}-day streak` : ''}{month.topArtists[0] ? ` · most played ${month.topArtists[0].label}` : ''}</p></>
            : <p className="py-6 text-sm text-muted">No listening in the last 30 days. <Link to="/stats" className="underline">Import your Spotify history</Link> to fill this in.</p>}
        </section>
        {comeback.length > 0 && <section className="card min-w-0 space-y-2 overflow-hidden p-5"><div><h2 className="font-semibold">Rediscover</h2><p className="text-xs text-muted">Songs you rated 8 or higher that you have not played for a month.</p></div>
          <ul className="space-y-1">{comeback.map((t) => <li key={t.id}><button className="flex w-full items-center gap-2 rounded-theme px-1 py-1 text-left text-sm hover:bg-raised" onContextMenu={menu.onContextMenu(trackItems(t, () => play(t.id, comeback.map((x) => x.id), { type: 'search', id: 'Rediscover' })), `Actions for ${t.title}`, t.id)} onClick={() => play(t.id, comeback.map((x) => x.id), { type: 'search', id: 'Rediscover' })}><Play size={12} className="shrink-0 text-muted" /><span className="min-w-0 flex-1 truncate">{t.title}<span className="text-muted"> · {t.artistName}</span></span><span className="text-xs tabular-nums text-muted">{t.effectiveRating.toFixed(1)}</span></button></li>)}</ul>
        </section>}
      </div>
      {tryNew.length > 0 && <section className="card space-y-3 p-5">
        <div className="flex flex-wrap items-center gap-2">
          <div className="mr-auto"><h2 className="flex items-center gap-2 font-semibold"><Sparkles size={16} className="text-accent" />Try something new</h2>
            <p className="text-xs text-muted">{tryNew.length} tracks you have never played{unheardCount > tryNew.length ? `, picked from ${unheardCount}` : ''}. Ranking only uses tracks you have heard.</p></div>
          <div className="flex items-center gap-2"><button className="btn" title="A different mix" onClick={() => setShuffleSeed((n) => n + 1)}><Shuffle size={16} />New mix</button>
          <PlayControls ids={tryNew.map((t) => t.id)} source={{ type: 'search', id: 'Try something new' }} /></div>
        </div>
        <div className="flex gap-3 overflow-x-auto pb-1">{tryNew.slice(0, 12).map((t) => <button key={t.id} className="group w-28 shrink-0 space-y-1 text-left" title={`${t.title} · ${t.artistName}`} onContextMenu={menu.onContextMenu(trackItems(t, () => play(t.id, tryNew.map((x) => x.id), { type: 'search', id: 'Try something new' })), `Actions for ${t.title}`, t.id)} onClick={() => play(t.id, tryNew.map((x) => x.id), { type: 'search', id: 'Try something new' })}>
          <Cover hash={t.cover} seed={t.albumTitle ?? t.title} className="w-28 transition-transform group-hover:-translate-y-0.5" /><div className="truncate text-sm font-medium">{t.title}</div><div className="truncate text-xs text-muted">{t.artistName}</div></button>)}</div>
      </section>}
      {recentAlbums.length > 0 && <Shelf title="Recently played" to="/albums"><div className="flex gap-3 overflow-x-auto pb-2">{recentAlbums.map((a) => <AlbumTile key={a.id} album={a} onMenu={albumMenu} />)}</div></Shelf>}
      {newest.length > 0 && <Shelf title="Latest additions" to="/albums"><div className="flex gap-3 overflow-x-auto pb-2">{newest.map((a) => <AlbumTile key={a.id} album={a} onMenu={albumMenu} />)}</div></Shelf>}
      <Journal lib={lib} />
    </div>
  );
}
