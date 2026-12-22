import { useEffect, useMemo, useState } from 'react';
import { fmtDate } from '../components/SingleCard.tsx';
import { canPlay } from '../lib/spotifyPlayer.ts';
import { Link, useParams, useSearchParams } from 'react-router-dom';
import { Layers, ListOrdered, ListPlus, MoreHorizontal, Loader2, Pencil, Play, Plus, Shuffle } from 'lucide-react';
import { shuffleWithRules } from '@turbomusic/core';
import { useLibrary } from '../lib/derive.ts';
import { useEditor } from '../lib/editor.ts';
import { useStore } from '../lib/store.ts';
import { usePlayer } from '../lib/player.ts';
import { initialView, viewTrackIds, type AlbumView } from '../lib/albumOps.ts';
import { plural } from '../lib/cn.ts';
import { statsPath } from '../lib/entityStats.ts';
import { Cover } from '../components/Cover.tsx';
import { Notes } from '../components/Notes.tsx';
import { KeepOffline } from '../components/KeepOffline.tsx';
import { AvgChip } from '../components/AvgChip.tsx';
import { OrderEditor } from '../components/OrderEditor.tsx';
import { TracklistEditor } from '../components/TracklistEditor.tsx';
import { TrackTable } from '../components/TrackTable.tsx';
import { DetailLayout } from '../components/DetailLayout.tsx';
import { ArtistLinks } from '../components/ArtistLinks.tsx';
import { useMenu, type MenuItem } from '../components/Menu.tsx';
import { useImportSearching } from '../lib/openImport.ts';
import { useAlbumMenuItems } from '../components/entityMenus.tsx';
import { PlayControls } from '../components/PlayControls.tsx';
import { useReleaseMenuItems } from '../components/releaseMenu.tsx';
import { useTrackMenuItems } from '../components/TrackMenu.tsx';

export function AlbumPage() {
  const { id } = useParams();
  const lib = useLibrary();
  const play = usePlayer((s) => s.play);
  const edit = useEditor((s) => s.open);
  const menu = useMenu();
  const itemsFor = useAlbumMenuItems();
  const releaseItems = useReleaseMenuItems();
  const trackItems = useTrackMenuItems();
  const searchingImport = useImportSearching((st) => !!id && st.ids.has(id)); // a hook: it stays above the early return for a missing album
  const [params, setParams] = useSearchParams();
  const [arranging, setArranging] = useState(() => params.get('arrange') === '1');
  const wantsArrange = params.get('arrange') === '1';
  useEffect(() => { if (wantsArrange) { setArranging(true); setParams((p) => { p.delete('arrange'); return p; }, { replace: true }); } }, [wantsArrange, setParams]);
  const ordering = params.get('order') === '1';
  const album = id ? lib.albumById.get(id) : undefined;
  const releases = useMemo(() => (album ? lib.releases.filter((r) => r.albumId === album.id).sort((a, b) => (a.releaseDate ?? '9').localeCompare(b.releaseDate ?? '9') || a.title.localeCompare(b.title)) : []), [lib, album]);
  const singleReleases = useMemo(() => (album ? lib.singleReleases.filter((r) => r.albumId === album.id && lib.trackById.has(r.trackIds[0])) : []), [lib, album]);
  if (!album) return <div className="text-muted">Album not found.</div>;

  // which tracks to show: the release picked in the side panel (kept in the link, ?release=), else the default release or all tracks
  const asked = params.get('release');
  const view: AlbumView = asked === 'all' ? { kind: 'all' } : asked && releases.some((r) => r.id === asked) ? { kind: 'release', id: asked } : initialView(lib, album);
  const release = view.kind === 'release' ? releases.find((r) => r.id === view.id) : undefined;
  const choose = (v: AlbumView) => { setArranging(false); setParams(v.kind === 'all' ? { release: 'all' } : { release: v.id }, { replace: true }); };

  const ids = viewTrackIds(lib, album, view);
  // a copy merged in with its own title keeps that title on this album's entry; everywhere else the track has one title
  const tracks = ids.map((t) => { const x = lib.trackById.get(t)!; const own = album ? x.entryTitles[album.id] : undefined; return own ? { ...x, title: own } : x; });
  const playable = tracks.filter(canPlay).map((t) => t.id);
  // disc dividers belong to a release (set in "Edit tracks" while it is shown); "All tracks" has none. The header carries the name exactly as typed.
  const discs = release ? ((useStore.getState().rows.releases.get(release.id)?.data as { discs?: { trackId: string; name?: string }[] } | undefined)?.discs ?? []) : [];
  const discHeader = (t: { id: string }, i: number) => {
    const d = discs.find((x) => x.trackId === t.id);
    if (!d) return null;
    const n = tracks.slice(0, i + 1).filter((x) => discs.some((y) => y.trackId === x.id)).length + (discs.some((y) => y.trackId === tracks[0]?.id) ? 0 : 1);
    return <div className="border-b border-line/60 bg-raised/40 px-4 py-1 text-xs font-semibold uppercase tracking-wider text-muted">{d.name?.trim() || `Disc ${n}`}</div>;
  };
  const cover = release?.cover || album.cover;
  // the header keeps only what you do while listening; everything that edits or imports is in this menu (the ⋯ button and a right-click)
  const fullMenu: MenuItem[] = [
    // the album's menu is the album's: it never changes with the release shown (a release has its own right-click menu in the side panel)
    ...itemsFor(album, album.trackIds, true), { separator: true },
    { label: arranging ? 'Done editing tracks' : view.kind === 'all' ? 'Edit the album’s tracks (order, add, remove)' : 'Edit this release’s tracks (order, discs, add, remove)', icon: <ListOrdered size={15} />, run: () => { setArranging(!arranging); } },
  ];

  return (
    <DetailLayout
      left={<><section className="space-y-2" aria-label="Releases">
        <div className="flex items-center gap-2"><h2 className="text-lg font-semibold">Releases</h2>
          <button className="btn btn-ghost !p-1.5" aria-label="New release" onClick={() => edit({ kind: 'new-release', id: album.id })}><Plus size={16} /></button></div>
        {!releases.length && <p className="text-sm text-muted">No releases. A release is an edition of the album (deluxe, streaming, vinyl) with its own date, cover and tracklist.</p>}
        <div className="space-y-1.5" role="radiogroup" aria-label="Release to show">
          {releases.length > 0 && (
            <button role="radio" aria-checked={view.kind === 'all'} data-selected={view.kind === 'all' || undefined} className="card bt-sel flex w-full items-center gap-3 px-3 py-2 text-left text-sm" onClick={() => choose({ kind: 'all' })}
              onContextMenu={menu.onContextMenu([
                { label: 'Show all tracks', icon: <Layers size={15} />, run: () => choose({ kind: 'all' }) },
                album.defaultReleaseId === 'all' ? { label: 'Open on the default release again', icon: <Layers size={15} />, run: () => useStore.getState().patch('albums', album.id, { defaultReleaseId: null }) } : { label: 'Make All tracks the default', icon: <Layers size={15} />, run: () => useStore.getState().patch('albums', album.id, { defaultReleaseId: 'all' }) },
              ], 'Actions for All tracks', 'release:all')}>
              <Layers size={18} className="shrink-0 text-muted" /><span className="min-w-0 flex-1"><span className="block font-medium">All tracks{album.defaultReleaseId === 'all' && <span className="chip ml-2 !py-0">default</span>}</span><span className="block text-xs text-muted">{plural(album.trackIds.length, 'track')}</span></span></button>)}
          {releases.map((r) => {
            const on = view.kind === 'release' && view.id === r.id;
            const reuse = r.title === album.title; // a release called after its album has no name of its own to show
            const isDefault = album.defaultReleaseId === 'all' ? false : album.defaultReleaseId ? album.defaultReleaseId === r.id : releases.length > 0 && r.id === [...releases].sort((a, b) => b.trackIds.length - a.trackIds.length)[0].id;
            return (
              <div key={r.id} data-selected={on || undefined} className="card bt-sel group flex items-center gap-2 py-2 pl-2 pr-1"
                onContextMenu={menu.onContextMenu(releaseItems(r, { choose: () => choose({ kind: 'release', id: r.id }), isDefault }), `Actions for ${r.title}`, `release:${r.id}`)}>
                <button role="radio" aria-checked={on} className="flex min-w-0 flex-1 items-center gap-3 text-left text-sm" onClick={() => choose({ kind: 'release', id: r.id })}>
                  <Cover hash={r.cover || album.cover} seed={r.title} className="h-11 w-11 shrink-0" radius="max(calc(var(--radius, .75rem) - .5rem), 4px)" />
                  {/* the name has the whole first line; the labels sit on the second line in front of the date, which is what gives way when it is tight */}
                  <span className="min-w-0 flex-1"><span className="block truncate font-medium">{reuse ? (r.releaseDate ? fmtDate(r.releaseDate) : 'Undated') : r.title}</span>
                    <span className="flex items-center gap-1.5 text-xs text-muted">
                      <span className="shrink-0">{plural(r.trackIds.length, 'track')}</span>
                      {isDefault && <span className="chip shrink-0 !py-0">default</span>}{(r as { vault?: boolean }).vault && <span className="chip shrink-0 !py-0">vault</span>}
                      {!reuse && <span className="min-w-0 truncate">· {r.releaseDate ? fmtDate(r.releaseDate) : 'undated'}</span>}</span></span>
                </button>
                <button className="-my-2 flex shrink-0 items-center self-stretch px-2.5 text-muted hover:text-fg" aria-label={`Edit ${r.title}`} title="Edit release" onClick={() => edit({ kind: 'release', id: r.id })}><Pencil size={14} /></button>
                <button className="-my-2 flex shrink-0 items-center self-stretch px-2.5 text-muted hover:text-fg" aria-label={`Add ${r.title} to an album playlist`} title="Add this release to an album playlist" onClick={() => edit({ kind: 'add-album-to-playlist', id: r.id })}><ListPlus size={14} /></button>
              </div>);
          })}
        </div>
      </section>
      {singleReleases.length > 0 && <section className="mt-5 space-y-2" aria-label="Singles">
        <h2 className="text-lg font-semibold">Singles</h2>
        <div className="space-y-1.5">
          {singleReleases.map((r) => { const t = lib.trackById.get(r.trackIds[0]); return t && (
            <div key={r.id} className="card group flex items-center gap-2 py-2 pl-2 pr-1"
              onContextMenu={menu.onContextMenu([...trackItems(lib.trackById.get(r.trackIds[0])!, () => usePlayer.getState().play(t.id, [t.id], { type: 'album', id: album.id })), { separator: true }, ...releaseItems(r, { choose: () => undefined, isDefault: true }).slice(1)], `Actions for ${t.title}`, r.id)}>
              <Link to={statsPath('track', t.id)} className="flex min-w-0 flex-1 items-center gap-3 text-sm" title="Open this single’s stats page">
                <Cover hash={r.cover || t.cover || album.cover} seed={t.title} className="h-11 w-11 shrink-0" radius="max(calc(var(--radius, .75rem) - .5rem), 4px)" />
                <span className="min-w-0 flex-1"><span className="block truncate font-medium">{t.title}</span><span className="block text-xs text-muted">{r.releaseDate ?? 'undated'} · single</span></span></Link>
              <button className="-my-2 flex shrink-0 items-center self-stretch px-2.5 text-muted hover:text-fg" aria-label={`Edit the single ${t.title}`} title="Edit single" onClick={() => edit({ kind: 'release', id: r.id })}><Pencil size={14} /></button>
            </div>); })}
        </div>
      </section>}</>}
      right={<Notes lib={lib} type="album" id={album.id} />}>

      <div className="flex flex-col gap-5 sm:flex-row sm:items-end" onContextMenu={menu.onContextMenu(fullMenu, `Actions for ${album.title}`, 'album')}>
        <Cover hash={cover} seed={album.title} className="w-48 shrink-0 sm:w-56" />
        <div className="min-w-0 space-y-2">
          <div className="flex flex-wrap items-center gap-2 text-xs uppercase tracking-wider text-muted">{release ? 'Release' : 'Album'}{((album as { noYoutube?: boolean }).noYoutube || (album as { complete?: boolean }).complete) && <span className="chip !normal-case">Not on YouTube Music</span>}{(album as { hidden?: boolean }).hidden && <span className="chip !normal-case">Hidden</span>}</div>
          <h1 title={album.title} className="line-clamp-3 max-w-full text-3xl font-bold leading-tight [overflow-wrap:anywhere]" style={album.title.length > 12 ? { fontSize: `clamp(1.5rem, ${album.title.length > 24 ? 2.4 : 3.4}vw, ${album.title.length > 24 ? '2.2rem' : '3rem'})` } : undefined}>{album.title}</h1>
          {release && release.title !== album.title && <div className="text-sm font-medium">{release.title}{release.releaseDate && <span className="text-muted"> · {fmtDate(release.releaseDate)}</span>}</div>}
          <div className="text-sm">
            <span className="font-medium"><ArtistLinks leads={album.leads} className="hover:underline" /></span>
            <span className="text-muted"> · {plural(tracks.length, 'track')}</span><AvgChip value={album.rating ?? null} className="ml-2 align-middle" />
            {album.eraIds.map((e) => lib.eraById.get(e) && <span key={e}> · <Link to={`/eras/${e}`} className="text-muted hover:text-fg hover:underline">{lib.eraById.get(e)!.name}</Link></span>)}
          </div>
          <div className="flex flex-wrap gap-1.5">{album.genres.map((g) => <Link key={g} to={`/tracks?genre=${encodeURIComponent(g)}`} className="chip hover:brightness-125" title={`Tracks in ${g}`}>{g}</Link>)}</div>
          <div className="flex flex-wrap items-center gap-2 pt-2">
            <PlayControls ids={playable} source={{ type: 'album', id: album.id }} />
            <KeepOffline iconOnly hashes={tracks.flatMap((t) => (t.file ? [t.file] : []))} />
            <button data-menu-trigger className="btn btn-ghost !p-2" aria-label="More actions" aria-haspopup="menu" title="Stats, edit, add files, import, merge…" onClick={(e) => menu.toggle(e.currentTarget, 'album', fullMenu, `Actions for ${album.title}`)}><MoreHorizontal size={16} /></button>
            {searchingImport && <span className="flex items-center gap-1.5 text-xs text-muted" role="status"><Loader2 size={14} className="animate-spin" />Searching YouTube Music…</span>}
          </div>
          {!playable.length && <div className="text-xs text-muted">No audio on the server yet. Use Library health → Download missing audio.</div>}
        </div>
      </div>

      {ordering ? <OrderEditor album={album} lib={lib} onDone={() => setParams((p) => { p.delete('order'); return p; }, { replace: true })} />
        : arranging ? <TracklistEditor key={release?.id ?? 'all'} album={album} lib={lib} release={release ? { id: release.id, trackIds: ids } : undefined} onDone={() => setArranging(false)} />
        : <div className="card overflow-hidden"><TrackTable tracks={tracks} source="album" sourceId={album.id} numbered showAlbum={false} above={discHeader} />{!tracks.length && <div className="px-4 pb-4 text-center text-xs text-muted">Use “Edit tracks” to add some.</div>}</div>}
      {menu.element}
    </DetailLayout>
  );
}
