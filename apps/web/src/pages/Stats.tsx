import { useMemo, useState } from 'react';
import { ThemedSelect } from '../components/ThemedSelect.tsx';
import { Link, useSearchParams } from 'react-router-dom';
import { CalendarDays, Gift, Clock, Download, Flame, History, LayoutGrid, List, Upload, Filter, Users, SkipForward, Shuffle } from 'lucide-react';
import { useLibraryLive } from '../lib/derive.ts';
import { computeStats } from '../lib/stats.ts';
import { buildListens, type Listen } from '../lib/listens.ts';
import { computeListenStats, dayKey, hourLabel, lastMonths, timeSeries, type ListenStats, type Range, type TopRow } from '../lib/listenStats.ts';
import { filterListens, filterRange, applyFilter, loadFilter, saveFilter, type StatsFilter } from '../lib/statsFilter.ts';
import { statsPath } from '../lib/entityStats.ts';
import { usePlayer } from '../lib/player.ts';
import { StatsFilters } from '../components/StatsFilters.tsx';
import { TopGrid } from '../components/TopGrid.tsx';
import { useNearEnd } from '../lib/useChunks.ts';
import { cn } from '../lib/cn.ts';
import { useEntityContext } from '../components/EntityContext.tsx';
import { Area, Bars, Calendar, Donut, fmtHours, Heatgrid, Kpi, Panel, RankList } from '../components/charts.tsx';
import { HistoryManager } from '../components/HistoryManager.tsx';
import { ExportHistoryDialog, ImportHistoryDialog } from '../components/HistoryTools.tsx';

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const HOURS = Array.from({ length: 24 }, (_, h) => hourLabel(h));
const TABS = [{ id: 'overview', label: 'Overview' }, { id: 'top', label: 'Top' }, { id: 'activity', label: 'Activity' }, { id: 'history', label: 'History' }, { id: 'library', label: 'Library' }] as const;
type Tab = (typeof TABS)[number]['id'];



/** the picture of a library artist, album or track (the track's own cover, else its album's) for the lists */
const pic = (lib: ReturnType<typeof useLibraryLive>, kind: 'artist' | 'album' | 'track', id: string | null | undefined, seed: string) => {
  if (!id) return { hash: null, seed, kind: kind === 'artist' ? 'artist' as const : 'album' as const };
  const hash = kind === 'artist' ? lib.artistById.get(id)?.image : kind === 'album' ? lib.albumById.get(id)?.cover : lib.trackById.get(id)?.cover;
  return { hash, seed, kind: kind === 'artist' ? 'artist' as const : 'album' as const };
};

function Overview({ s, lib, range }: { s: ListenStats; lib: ReturnType<typeof useLibraryLive>; range: Range }) {
  const months = lastMonths(s.byMonth, (m) => m.newArtists, 12);
  const { unit, points: series } = useMemo(() => timeSeries(s, range), [s, range]);
  const daily = unit === 'day';
  const feature = s.topArtists[0];
  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Kpi icon={<Clock size={13} />} label="Time listened" value={fmtHours(s.ms)} sub={`${s.plays.toLocaleString()} plays`} />
        <Kpi icon={<Users size={13} />} label="Artists" value={s.distinctArtists.toLocaleString()} sub={`${s.distinctTracks.toLocaleString()} different tracks`} />
        <Kpi icon={<Flame size={13} />} label="Streak" value={`${s.longestStreak.days} d`} sub={s.currentStreak ? `${s.currentStreak} day${s.currentStreak === 1 ? '' : 's'} running` : 'longest, in days in a row'} />
        <Kpi icon={<SkipForward size={13} />} label="Skip rate" value={`${Math.round(s.skipRate * 100)}%`} sub={`${s.skips.toLocaleString()} skips`} />
      </div>
      <Panel title="Listening over time" right={<span className="text-xs text-muted">{daily ? 'time per day' : 'time per month'}</span>}>
        <Area data={series} format={fmtHours} />
        {feature && <p className="text-sm text-muted">Most played: <b className="text-fg">{feature.label}</b> ({feature.plays.toLocaleString()} plays). Longest session {fmtHours(s.sessions.longestMs)}, {s.daysActive.toLocaleString()} active days.</p>}
      </Panel>
      <div className="grid gap-4 lg:grid-cols-3">
        <Panel title="Top artists"><RankList rows={s.topArtists.slice(0, 6).map((r) => ({ key: r.key, label: r.label, value: r.plays, img: pic(lib, 'artist', r.id, r.label), to: r.id ? statsPath('artist', r.id) : undefined }))} unit={(n) => `${n.toLocaleString()}`} /></Panel>
        <Panel title="Top tracks"><RankList rows={s.topTracks.slice(0, 6).map((r) => ({ key: r.key, label: r.label, sub: r.sub, value: r.plays, img: pic(lib, 'track', r.id, r.label), to: r.id ? statsPath('track', r.id) : undefined }))} /></Panel>
        <Panel title="Top albums"><RankList rows={s.topAlbums.slice(0, 6).map((r) => ({ key: r.key, label: r.label, sub: r.sub, value: r.plays, img: pic(lib, 'album', r.id, r.label), to: r.id ? statsPath('album', r.id) : undefined }))} /></Panel>
      </div>
      <div className="grid gap-4 lg:grid-cols-2">
        {s.onThisDay.length > 0 && <Panel title="On this day"><ul className="space-y-1.5 text-sm">{s.onThisDay.map((d) => <li key={d.year} className="flex gap-3"><b className="w-12 shrink-0 tabular-nums">{d.year}</b><span className="min-w-0 truncate text-muted">{d.plays} play{d.plays === 1 ? '' : 's'} that day{d.top ? (d.plays > 1 ? ` · most played: ${d.top} (${d.topPlays}×)` : ` · ${d.top}`) : ''}</span></li>)}</ul></Panel>}
        <Panel title="New artists per month" right={<span className="text-xs text-muted">first time you played them · {months[0].full} to {months[months.length - 1].full}</span>}><Bars data={months.map((m) => ({ label: m.label, full: m.full, value: m.value }))} format={(n) => `${n} new`} height={110} /></Panel>
      </div>
      {lib.logs.length === 0 && <p className="text-sm text-muted">Nothing to show yet. Play music, or import your listening history with the button above.</p>}
    </div>
  );
}

function Top({ s, byTime, lib }: { s: ListenStats; byTime: boolean; lib: ReturnType<typeof useLibraryLive> }) {
  const [view, setView] = useState<'grid' | 'list'>(() => { try { return localStorage.getItem('turbomusic.statsTopView') === 'list' ? 'list' : 'grid'; } catch { return 'grid'; } });
  const choose = (v: 'grid' | 'list') => { setView(v); try { localStorage.setItem('turbomusic.statsTopView', v); } catch { /* private window */ } };
  const rows = (list: TopRow[], kind: 'artist' | 'album' | 'track') => [...list].sort((a, b) => (byTime ? b.ms - a.ms : b.plays - a.plays)).slice(0, 25).map((r) => ({ key: r.key, label: r.label, sub: r.sub, img: pic(lib, kind, r.id, r.label), value: byTime ? r.ms : r.plays, extra: byTime ? `${r.plays.toLocaleString()} plays` : fmtHours(r.ms), to: r.id ? statsPath(kind, r.id) : undefined }));
  const unit = byTime ? fmtHours : (n: number) => n.toLocaleString();
  return (
    <div className="space-y-4">
      <div className="flex justify-end" role="group" aria-label="View">
        <button className={cn('btn !rounded-r-none !py-1 !text-xs', view === 'grid' && 'btn-accent')} aria-pressed={view === 'grid'} onClick={() => choose('grid')}><LayoutGrid size={13} />Grid</button>
        <button className={cn('btn !rounded-l-none !py-1 !text-xs', view === 'list' && 'btn-accent')} aria-pressed={view === 'list'} onClick={() => choose('list')}><List size={13} />List</button>
      </div>
      {view === 'grid'
        ? <TopGrid artists={s.topArtists} albums={s.topAlbums} tracks={s.topTracks} byTime={byTime} />
        : <div className="grid gap-4 xl:grid-cols-3">
            <Panel title="Artists"><RankList rows={rows(s.topArtists, 'artist')} unit={unit} /></Panel>
            <Panel title="Tracks"><RankList rows={rows(s.topTracks, 'track')} unit={unit} /></Panel>
            <Panel title="Albums"><RankList rows={rows(s.topAlbums, 'album')} unit={unit} /></Panel>
          </div>}
      {s.notInLibrary.length > 0 && <Panel title="Played a lot, not in your library" right={<span className="text-xs text-muted">import them: Add › Import from Spotify</span>}>
        <RankList rows={s.notInLibrary.slice(0, 20).map((r) => ({ key: r.key, label: r.label, sub: r.sub, value: r.plays }))} /></Panel>}
    </div>
  );
}

function Activity({ s }: { s: ListenStats }) {
  const peak = s.byHour.indexOf(Math.max(...s.byHour));
  return (
    <div className="space-y-4">
      <Panel title="Listening clock" right={<span className="text-xs text-muted">plays by weekday and hour</span>}><Heatgrid cells={s.clock} rows={WEEKDAYS} cols={HOURS} /></Panel>
      <div className="grid gap-4 lg:grid-cols-2">
        <Panel title="Time of day" right={<span className="text-xs text-muted">busiest hour: {s.plays ? `${peak}:00` : '–'}</span>}><Bars data={s.byHour.map((v, h) => ({ label: h % 3 === 0 ? hourLabel(h) : '', full: hourLabel(h), value: v }))} format={fmtHours} highlight={s.plays ? peak : undefined} /></Panel>
        <Panel title="Day of the week"><Bars data={s.byWeekday.map((v, i) => ({ label: WEEKDAYS[i], value: v }))} format={(n) => `${n.toLocaleString()} plays`} highlight={s.byWeekday.indexOf(Math.max(...s.byWeekday))} /></Panel>
      </div>
      <div className="grid gap-4 lg:grid-cols-2">
        <Panel title="Listening streaks" right={<span className="text-xs text-muted">days in a row with a play</span>}>
          <div className="mb-3 grid grid-cols-2 gap-2 text-sm">
            <div className="rounded-theme bg-raised px-3 py-2"><div className="text-xs text-muted">Current</div><div className="text-xl font-bold tabular-nums">{s.currentStreak} <span className="text-sm font-normal text-muted">day{s.currentStreak === 1 ? '' : 's'}</span></div></div>
            <div className="rounded-theme bg-raised px-3 py-2"><div className="text-xs text-muted">Longest</div><div className="text-xl font-bold tabular-nums">{s.longestStreak.days} <span className="text-sm font-normal text-muted">days</span></div></div>
          </div>
          {s.streaks.length ? <RankList rows={s.streaks.map((r) => ({ key: r.from, label: `${r.days} days${r.running ? ' · running now' : ''}`, sub: r.from === r.to ? r.from : `${r.from} to ${r.to}`, value: r.days }))} unit={(n) => `${n} d`} />
            : <p className="text-sm text-muted">No streak yet: play something on two days in a row.</p>}
        </Panel>
        <Panel title="Skipped most" right={<span className="text-xs text-muted">skip rate by song, 3 plays or more</span>}>
          {s.skipped.length ? <RankList rows={s.skipped.slice(0, 15).map((r) => ({ key: r.key, label: r.label, sub: r.sub, value: r.rate, extra: `${r.skips} of ${r.plays} plays`, to: r.id ? statsPath('track', r.id) : undefined }))} unit={(n) => `${Math.round(n * 100)}%`} />
            : <p className="text-sm text-muted">No song has been skipped three or more times yet.</p>}
        </Panel>
      </div>
      <Panel title="Calendar" right={<span className="text-xs text-muted">the last 12 months, darker = more listening</span>}><Calendar byDay={s.byDay} format={fmtHours} /></Panel>
      <div className="grid gap-4 lg:grid-cols-3">
        <Panel title="Where you listen"><Donut slices={s.platforms.slice(0, 5).map((p) => ({ label: p.name, value: p.plays }))} /></Panel>
        <Panel title="Shuffle and skips"><Donut slices={[{ label: 'Played through', value: s.plays - s.skips }, { label: 'Skipped', value: s.skips }]} />
          {s.shuffleShare !== null && <p className="flex items-center gap-1.5 text-xs text-muted"><Shuffle size={12} />{Math.round(s.shuffleShare * 100)}% of plays were on shuffle</p>}</Panel>
        <Panel title="Sessions"><dl className="space-y-1.5 text-sm"><div className="flex justify-between"><dt className="text-muted">Sessions</dt><dd className="tabular-nums">{s.sessions.count.toLocaleString()}</dd></div>
          <div className="flex justify-between"><dt className="text-muted">Average</dt><dd className="tabular-nums">{fmtHours(s.sessions.avgMs)}</dd></div>
          <div className="flex justify-between"><dt className="text-muted">Longest</dt><dd className="tabular-nums">{fmtHours(s.sessions.longestMs)}</dd></div>
          <div className="flex justify-between"><dt className="text-muted">Active days</dt><dd className="tabular-nums">{s.daysActive.toLocaleString()} of {s.days.toLocaleString()}</dd></div>
          <div className="flex justify-between"><dt className="text-muted">Longest streak</dt><dd className="tabular-nums">{s.longestStreak.days} days</dd></div></dl>
          <p className="text-xs text-muted">A session ends after 30 minutes of silence.</p></Panel>
      </div>
    </div>
  );
}

const PAGE = 200;
/** Every play as a timeline, newest first, grouped by day. */
function Timeline({ listens, lib }: { listens: Listen[]; lib: ReturnType<typeof useLibraryLive> }) {
  const { ctx, element } = useEntityContext();
  const [q, setQ] = useState('');
  const [source, setSource] = useState<'all' | 'turbomusic' | 'spotify'>('all');
  const [skips, setSkips] = useState<'all' | 'played' | 'skipped'>('all');
  const [on, setOn] = useState('');
  const [shown, setShown] = useState(PAGE);
  const nearEnd = useNearEnd(() => setShown((n) => n + PAGE));
  const rows = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const out: Listen[] = [];
    for (let i = listens.length - 1; i >= 0; i--) {
      const l = listens[i];
      if (source !== 'all' && l.source !== source) continue;
      if (skips === 'skipped' ? !l.skipped : skips === 'played' ? l.skipped : false) continue;
      if (on && dayKey(l.ts) !== on) continue;
      if (needle && !`${l.title} ${l.artist} ${l.album}`.toLowerCase().includes(needle)) continue;
      out.push(l);
    }
    return out;
  }, [listens, q, source, skips, on]);
  const groups = useMemo(() => {
    const g: { day: string; items: Listen[] }[] = [];
    for (const l of rows.slice(0, shown)) { const d = dayKey(l.ts); if (g[g.length - 1]?.day !== d) g.push({ day: d, items: [] }); g[g.length - 1].items.push(l); }
    return g;
  }, [rows, shown]);
  const dayMs = (items: Listen[]) => items.reduce((n, l) => n + l.ms, 0);
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <input className="input !w-64 max-w-full" placeholder="Search your history…" value={q} onChange={(e) => { setQ(e.target.value); setShown(PAGE); }} />
        <input className="input !w-auto" type="date" aria-label="Jump to a day" value={on} onChange={(e) => { setOn(e.target.value); setShown(PAGE); }} />
        {on && <button className="btn btn-ghost" onClick={() => setOn('')}>All days</button>}
        <ThemedSelect className="input !w-auto" value={source} onChange={(e) => { setSource(e.target.value as typeof source); setShown(PAGE); }}><option value="all">All sources</option><option value="turbomusic">Played in TurboMusic</option><option value="spotify">From Spotify</option></ThemedSelect>
        <ThemedSelect className="input !w-auto" value={skips} onChange={(e) => { setSkips(e.target.value as typeof skips); setShown(PAGE); }}><option value="all">Plays and skips</option><option value="played">Played through</option><option value="skipped">Skipped only</option></ThemedSelect>
        <span className="ml-auto text-xs text-muted">{rows.length.toLocaleString()} plays</span>
      </div>
      {!rows.length && <div className="card p-6 text-center text-sm text-muted">{listens.length ? 'No plays match.' : 'No plays yet. Play something, or import your Spotify history.'}</div>}
      <div className="relative space-y-5 border-l border-line/70 pl-4">
        {element}
        {groups.map((g) => (
          <section key={g.day}>
            <h3 className="sticky top-14 z-[1] -ml-[1.4rem] mb-1 flex items-center gap-2 bg-bg/85 py-1 pl-1 text-sm font-semibold backdrop-blur">
              <span className="h-2.5 w-2.5 rounded-full bg-accent ring-4 ring-bg" aria-hidden />
              {new Date(g.items[0].ts).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })}
              <span className="text-xs font-normal text-muted">{g.items.length} plays · {fmtHours(dayMs(g.items))}</span>
            </h3>
            <ul className="divide-y divide-line/50">
              {g.items.map((l) => {
                const t = l.trackId ? lib.trackById.get(l.trackId) : undefined;
                const body = <>
                  <span className="block truncate text-sm font-medium">{t ? <Link to={statsPath('track', t.id)} className="hover:underline">{l.title}</Link> : l.title}</span>
                  <span className="block truncate text-xs text-muted">{l.artistId ? <Link to={statsPath('artist', l.artistId)} className="hover:underline">{l.artist}</Link> : l.artist}{l.album && <> · {l.albumId ? <Link to={statsPath('album', l.albumId)} className="hover:underline">{l.album}</Link> : l.album}</>}</span></>;
                return (
                  <li key={l.id} className="flex items-center gap-3 py-1.5" onContextMenu={ctx(t ? { kind: 'track', id: t.id } : null)}>
                    <time className="w-[4.5rem] shrink-0 whitespace-nowrap text-right text-xs tabular-nums text-muted" dateTime={new Date(l.ts).toISOString()}>{new Date(l.ts - l.ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</time>
                    <div className="min-w-0 flex-1">{body}</div>
                    {l.skipped && <span className="chip text-warn">skipped</span>}
                    {l.source === 'spotify' && <span className="chip hidden sm:inline-flex">Spotify</span>}
                    {l.source === 'turbomusic' && <span className="chip hidden sm:inline-flex" title={l.mirrored ? 'Played in TurboMusic; the silent mirror also played it on Spotify, which is counted once, as this play' : 'Played in TurboMusic'}>TurboMusic{l.mirrored ? ' · also on Spotify' : ''}</span>}
                    {!t && <span className="chip hidden text-muted md:inline-flex" title="Not in your library">not in library</span>}
                    <span className="w-14 shrink-0 text-right text-xs tabular-nums text-muted">{Math.floor(l.ms / 60000)}:{String(Math.floor((l.ms % 60000) / 1000)).padStart(2, '0')}</span>
                  </li>);
              })}
            </ul>
          </section>))}
      </div>
      {rows.length > shown && <div ref={nearEnd} className="flex justify-center gap-2"><button className="btn" onClick={() => setShown(shown + PAGE)}>Show {Math.min(PAGE, rows.length - shown)} more</button><button className="btn btn-ghost" onClick={() => setShown(rows.length)}>Show all {rows.length.toLocaleString()}</button></div>}
    </div>
  );
}

const fmtDuration = (s: number) => (s >= 3600 ? `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m` : `${Math.floor(s / 60)}m ${Math.floor(s % 60)}s`);
function LibraryTab() {
  const lib = useLibraryLive();
  const s = computeStats(lib);
  // library-only charts: tracks by release decade, average rating per genre, and who you have ranked most
  const decades = (() => {
    const by = new Map<number, number>(); let dated = 0;
    for (const t of lib.tracks) { const y = Number((t.releaseDate ?? '').slice(0, 4)); if (!y) continue; dated++; const d = Math.floor(y / 10) * 10; by.set(d, (by.get(d) ?? 0) + 1); }
    const ks = [...by.keys()].sort((a, b) => a - b);
    const bars = ks.length ? Array.from({ length: (ks[ks.length - 1] - ks[0]) / 10 + 1 }, (_, i) => { const d = ks[0] + i * 10; return { label: `${d}s`, value: by.get(d) ?? 0 }; }) : [];
    return { dated, bars };
  })();
  const genreAvg = (() => {
    const by = new Map<string, { sum: number; n: number; label: string }>();
    for (const t of lib.tracks) { if (t.effectiveRating <= 0.001) continue; for (const g of t.allGenres) { const e = by.get(g.toLowerCase()) ?? { sum: 0, n: 0, label: g }; e.sum += t.effectiveRating; e.n++; by.set(g.toLowerCase(), e); } }
    return [...by.entries()].filter(([, e]) => e.n >= 5).map(([k, e]) => ({ key: k, label: e.label, value: e.sum / e.n })).sort((a, b) => b.value - a.value).slice(0, 10);
  })();
  const artistRated = (() => {
    const by = new Map<string, { n: number; name: string; id: string }>();
    for (const t of lib.tracks) { if (t.effectiveRating <= 0.001 || t.comparisons < 1) continue; const l = t.leads[0]; if (!l) continue; const e = by.get(l.id) ?? { n: 0, name: l.name, id: l.id }; e.n++; by.set(l.id, e); }
    return [...by.values()].sort((a, b) => b.n - a.n).slice(0, 8).map((e) => ({ key: e.id, label: e.name, value: e.n, img: pic(lib, 'artist', e.id, e.name), to: statsPath('artist', e.id) }));
  })();
  const maxBand = Math.max(1, ...s.ratingBands);
  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Kpi label="Votes" value={lib.votes.length.toLocaleString()} sub={`${s.rated} rated · ${s.unrated} not yet`} />
        <Kpi label="Tracks" value={lib.tracks.length.toLocaleString()} sub={`${s.withAudio} with audio`} />
        <Kpi label="Albums" value={lib.albums.length.toLocaleString()} sub={`${lib.artists.length} artists`} />
        <Kpi label="Time listened" value={fmtDuration(s.secondsListened)} sub={`${s.plays} plays · ${Math.round(s.skipRate * 100)}% skipped`} />
      </div>
      <div className="grid gap-4 lg:grid-cols-2">
        <Panel title="Rating distribution"><Bars height={140} data={s.ratingBands.map((n, i) => ({ label: i === 9 ? '9+' : String(i), value: n }))} format={(n) => `${n} tracks`} highlight={s.ratingBands.indexOf(maxBand)} /></Panel>
        <Panel title="Genres"><RankList rows={s.topGenres.map((g) => ({ key: g.name, label: g.name, value: g.tracks }))} unit={(n) => `${n} tracks`} /></Panel>
        <Panel title="Tracks by decade" right={<span className="text-xs text-muted">{decades.dated} of {lib.tracks.length} have a release date</span>}>
          {decades.bars.length ? <Bars height={140} data={decades.bars} format={(n) => `${n} tracks`} /> : <p className="text-sm text-muted">No release dates yet: Library health can find them.</p>}</Panel>
        <Panel title="Average rating by genre" right={<span className="text-xs text-muted">genres with 5+ rated tracks</span>}>
          {genreAvg.length ? <RankList rows={genreAvg} unit={(n) => n.toFixed(1)} /> : <p className="text-sm text-muted">Rate more tracks to see this.</p>}</Panel>
        <Panel title="Rated tracks per artist" right={<span className="text-xs text-muted">the artists you have ranked most</span>}>
          {artistRated.length ? <RankList rows={artistRated} unit={(n) => `${n} rated`} /> : <p className="text-sm text-muted">Rank some tracks to see this.</p>}</Panel>
      </div>
    </div>
  );
}

export function StatsPage() {
  const lib = useLibraryLive();
  const [params, setParams] = useSearchParams();
  const tab = (TABS.find((t) => t.id === params.get('tab'))?.id ?? 'overview') as Tab;
  const [filter, setFilterState] = useState<StatsFilter>(loadFilter);
  const setFilter = (f: StatsFilter) => { setFilterState(f); saveFilter(f); };
  const [byTime, setByTime] = useState(false);
  const [dialog, setDialog] = useState<'import' | 'export' | 'manage' | null>(null);
  const listens = useMemo(() => buildListens(lib), [lib]);
  // the extras (source, skips, platform, time of day, words, library chips), then the range and the shortest play that counts
  const narrowed = useMemo(() => applyFilter(lib, listens, filter), [lib, listens, filter]);
  const range = useMemo(() => filterRange(filter), [filter]);
  const s = useMemo(() => computeListenStats(narrowed, range, { minMs: filter.minMs, topN: 64 }), [narrowed, range, filter.minMs]);
  const shown = useMemo(() => filterListens(lib, listens, filter), [lib, listens, filter]);
  const imported = listens.filter((l) => l.source === 'spotify').length;
  const nowId = usePlayer((p) => (p.playing ? p.queue.currentId : null));
  const nowTrack = nowId ? lib.trackById.get(nowId) : undefined;
  return (
    <div className="space-y-5">
      {nowTrack && <Link to={statsPath('track', nowTrack.id)} className="flex items-center gap-3 rounded-theme bg-accent/10 px-3 py-2 text-sm" role="status">
        <span className="flex h-3.5 items-end gap-0.5" aria-hidden>{[0, 1, 2].map((i) => <span key={i} className="w-0.5 animate-pulse rounded-full bg-accent" style={{ height: `${60 + i * 20}%`, animationDelay: `${i * 160}ms` }} />)}</span>
        <span className="min-w-0 flex-1 truncate"><span className="text-muted">Listening now · </span><b className="font-semibold">{nowTrack.title}</b><span className="text-muted"> · {nowTrack.artistName}</span></span>
        <span className="shrink-0 text-xs text-accent">Its stats →</span>
      </Link>}
      <div className="flex flex-wrap items-center gap-2">
        <h1 className="mr-auto text-2xl font-bold">Stats</h1>
        <Link to="/recaps" className="btn"><CalendarDays size={15} />Weekly recap</Link>
        <Link to="/wrapped" className="btn"><Gift size={15} />Wrapped</Link>
        <button className="btn" onClick={() => setDialog('import')}><Upload size={15} />Import listening history</button>
        <button className="btn" onClick={() => setDialog('manage')} title="Hide or delete imported plays by artist, album, account or year"><Filter size={15} />Manage imported history</button>
        <button className="btn" onClick={() => setDialog('export')}><Download size={15} />Export listening history</button>
      </div>
      <div role="tablist" className="flex gap-1 overflow-x-auto border-b border-line pb-px">
        {TABS.map((t) => <button key={t.id} role="tab" aria-selected={tab === t.id} onClick={() => setParams({ tab: t.id }, { replace: true })}
          className={cn('-mb-px shrink-0 whitespace-nowrap border-b-2 px-4 py-2 text-sm font-medium transition-colors', tab === t.id ? 'border-accent text-fg' : 'border-transparent text-muted hover:text-fg')}>{t.label}</button>)}
      </div>
      {tab !== 'library' && (
        <div className="space-y-2">
          <StatsFilters value={filter} onChange={setFilter} listens={listens} />
          {tab === 'top' && <label className="flex items-center justify-end gap-1.5 text-xs text-muted"><input type="checkbox" checked={byTime} onChange={(e) => setByTime(e.target.checked)} />Rank by time</label>}
        </div>)}
      {tab === 'overview' && <Overview s={s} lib={lib} range={range} />}
      {tab === 'top' && <Top s={s} byTime={byTime} lib={lib} />}
      {tab === 'activity' && <Activity s={s} />}
      {tab === 'history' && <Timeline listens={shown} lib={lib} />}
      {tab === 'library' && <LibraryTab />}
      <p className="flex items-center gap-1.5 text-xs text-muted"><History size={12} />{listens.length.toLocaleString()} plays in total{imported ? `, ${imported.toLocaleString()} imported from Spotify` : ''}.</p>
      {dialog === 'import' && <ImportHistoryDialog onClose={() => setDialog(null)} />}
      {dialog === 'manage' && <HistoryManager onClose={() => setDialog(null)} />}
      {dialog === 'export' && <ExportHistoryDialog onClose={() => setDialog(null)} />}
    </div>
  );
}
