import { AvgChip } from '../components/AvgChip.tsx';
import { HiddenToggle } from '../components/HiddenToggle.tsx';
import { isHiddenAlbum } from '../lib/unimported.ts';
import { ListToolbar } from '../components/ListToolbar.tsx';
import { EntityList } from '../components/EntityList.tsx';
import { albumSubject, matchesAll, splitTyped, type Chip } from '../lib/filters.ts';
import { ALBUM_SORTS, sortAlbums } from '../lib/listSort.ts';
import { usePageState } from '../lib/pageState.ts';
import { useMemo, useState } from 'react';
import { useChunks } from '../lib/useChunks.ts';
import { Download, Eye, EyeOff, Plus, Shuffle } from 'lucide-react';
import { shuffleWithRules } from '@turbomusic/core';
import { usePlayer } from '../lib/player.ts';
import { canPlay } from '../lib/spotifyPlayer.ts';
import { Link } from 'react-router-dom';
import { useEditor } from '../lib/editor.ts';
import { useLibrary } from '../lib/derive.ts';
import { useStore } from '../lib/store.ts';
import { Cover } from '../components/Cover.tsx';
import { useMenu } from '../components/Menu.tsx';
import { PlayControls } from '../components/PlayControls.tsx';
import { useAlbumMenuItems } from '../components/entityMenus.tsx';
import { ArtistLinks } from '../components/ArtistLinks.tsx';
import { plural } from '../lib/cn.ts';

export function AlbumsPage() {
  const lib = useLibrary(true); // the Hidden switch below decides about what is not imported yet
  const edit = useEditor((s) => s.open);
  const menu = useMenu();
  const itemsFor = useAlbumMenuItems();
  const play = usePlayer((s) => s.play);
  const [q, setQ] = useState('');
  const [chips, setChips] = useState<Chip[]>([]);
  // albums marked hidden stay out of the list unless this is ticked
  const [showHidden, setShowHidden] = useState(false);
  const hideVault = useStore((s) => s.settings.hideVault);
  const hiddenCount = useMemo(() => lib.albums.filter((a) => isHiddenAlbum(lib, a, hideVault)).length, [lib, hideVault]);
  const page = usePageState('albums', ALBUM_SORTS, { sort: 'title' });
  const albums = useMemo(() => {
    const needle = splitTyped(q, 'albums') ? '' : q.toLowerCase();
    const f = lib.albums.filter((a) => (showHidden || !isHiddenAlbum(lib, a, hideVault)) && `${a.title} ${a.artistName}`.toLowerCase().includes(needle) && matchesAll(chips, albumSubject(lib, a)));
    return sortAlbums(lib, f, page.sort, page.dir);
  }, [lib, q, chips, page.sort, page.dir, showHidden, hideVault]);

  /** every playable track of the albums shown (filters apply), shuffled by the playback rules */
  const playable = useMemo(() => [...new Set(albums.flatMap((a) => a.trackIds))].filter((id) => { const t = lib.trackById.get(id); return !!t && canPlay(t); }), [albums, lib]);

  const CH = useChunks(albums.length, 48, `${q}|${chips.length}|${page.sort}|${page.dir}`); // drawn a screenful at a time
  const shownAlbums = albums.slice(0, CH.shown);
  return (
    <div>
      <div className="mb-4 flex flex-wrap items-center gap-3">
        <h1 className="mr-auto text-2xl font-bold">Albums <span className="text-base font-normal text-muted">{albums.length}</span></h1>
      </div>
      <ListToolbar actions={<><HiddenToggle count={hiddenCount} on={showHidden} onChange={setShowHidden} noun="albums" /><PlayControls ids={playable} source={{ type: 'search', id: 'Albums' }} /></>} scope="albums" chips={chips} onChips={setChips} text={q} onText={setQ} sorts={ALBUM_SORTS} sort={page.sort} dir={page.dir} onSort={page.setSort} onFlip={page.flip} view={page.view} onView={page.setView} />
      {page.view === 'list'
        ? <EntityList play={(id) => { const ids = (lib.albumById.get(id)?.trackIds ?? []).filter((t) => { const x = lib.trackById.get(t); return !!x && canPlay(x); }); if (ids.length) play(ids[0], ids, { type: 'album', id }); }} allIds={albums.map((a) => a.id)} trackIdsOf={(id) => lib.albumById.get(id)?.trackIds ?? []} hide={{ hidden: (id) => !!(lib.albumById.get(id) as { hidden?: boolean } | undefined)?.hidden, set: (id, v) => useStore.getState().patch('albums', id, { hidden: v }) }} rows={shownAlbums.map((a) => ({ id: a.id, to: `/albums/${a.id}`, cover: a.cover, seed: a.title, title: a.title, sub: <ArtistLinks leads={a.leads} />,
            meta: <span className="inline-flex items-center gap-2">{a.releaseDate?.slice(0, 4)}{a.releaseDate ? ' · ' : ''}{plural(a.trackIds.length, 'track')}{a.rating != null && <AvgChip value={a.rating} size="sm" />}</span>, menu: menu.onContextMenu(itemsFor(a), `Actions for ${a.title}`, a.id) }))} />
        : <div className="grid gap-4" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(var(--grid-min), 1fr))' }}>
            {shownAlbums.map((a) => (
              <div key={a.id} className="bt-tile group" onContextMenu={(e) => menu.onContextMenu(itemsFor(a), `Actions for ${a.title}`, a.id)(e)}>
                <Link to={`/albums/${a.id}`} className="block">
                  <Cover hash={a.cover} seed={a.title} className="transition-transform group-hover:scale-[1.02]" />
                  <div className="bt-cap-t mt-2 truncate text-sm font-medium">{a.title}</div>
                </Link>
                <div className="bt-cap flex justify-between text-xs text-muted"><span className="truncate"><ArtistLinks leads={a.leads} /></span>{a.rating != null && <AvgChip value={a.rating} size="sm" />}</div>
              </div>
            ))}
          </div>}
      {CH.left > 0 && <div ref={CH.sentinel} className="mt-4 text-center"><button className="btn" onClick={CH.more}>Show more ({CH.left} left)</button></div>}
      {!albums.length && <p className="text-sm text-muted">{lib.albums.length ? 'No albums match.' : 'No albums yet.'}</p>}
      {menu.element}
    </div>
  );
}
