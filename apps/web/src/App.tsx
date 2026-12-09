import { lazy, Suspense, useEffect, useState } from 'react';
import { Route, Routes, Navigate } from 'react-router-dom';
import { Onboarding } from './components/Onboarding.tsx';
import { Layout } from './components/Layout.tsx';
import { useStore } from './lib/store.ts';
import { HomePage } from './pages/Home.tsx';
import { AlbumsPage } from './pages/Albums.tsx';
import { AlbumPage } from './pages/Album.tsx';
import { SinglesPage } from './pages/Singles.tsx';
import { ErasPage, EraPage } from './pages/Eras.tsx';
import { ArtistsPage } from './pages/Artists.tsx';
import { ArtistPage } from './pages/Artist.tsx';
import { TracksPage } from './pages/Tracks.tsx';
import { QueuePage } from './pages/Queue.tsx';
import { PlaylistsPage } from './pages/Playlists.tsx';
import { SearchPage } from './pages/Search.tsx';


// rarely-first pages load when first opened, so the app starts with less to parse
const HealthPage = lazy(() => import('./pages/Health.tsx').then((m) => ({ default: m.HealthPage })));
const NotesPage = lazy(() => import('./pages/NotesPage.tsx').then((m) => ({ default: m.NotesPage })));
const NotePage = lazy(() => import('./pages/NotePage.tsx').then((m) => ({ default: m.NotePage })));
const DiscoverPage = lazy(() => import('./pages/Discover.tsx').then((m) => ({ default: m.DiscoverPage })));
const EntityStatsPage = lazy(() => import('./pages/EntityStats.tsx').then((m) => ({ default: m.EntityStatsPage })));
const RecapsPage = lazy(() => import('./pages/Recaps.tsx').then((m) => ({ default: m.RecapsPage })));
const WrappedPage = lazy(() => import('./pages/Wrapped.tsx').then((m) => ({ default: m.WrappedPage })));
const StatsPage = lazy(() => import('./pages/Stats.tsx').then((m) => ({ default: m.StatsPage })));
const SettingsPage = lazy(() => import('./pages/Settings.tsx').then((m) => ({ default: m.SettingsPage })));
const VotePage = lazy(() => import('./pages/Vote.tsx').then((m) => ({ default: m.VotePage })));

/** Shown while the library is read from this device. Drawn from the look's own tokens (background, accent, radius), so it belongs to whichever theme is on; the words only appear if it takes a while. */
function BootSplash() {
  const [late, setLate] = useState(false);
  useEffect(() => { const t = setTimeout(() => setLate(true), 900); return () => clearTimeout(t); }, []);
  return (
    <div className="bt-boot fixed inset-0 grid place-items-center overflow-hidden bg-bg text-fg" role="status" aria-live="polite">
      <span className="ob-orb ob-orb-a" /><span className="ob-orb ob-orb-b" /><span className="ob-orb ob-orb-c" />
      <div className="flex flex-col items-center gap-6">
        <div className="bt-boot-mark relative grid h-24 w-24 place-items-center">
          <svg className="bt-boot-ring absolute inset-0 h-full w-full" viewBox="0 0 96 96" aria-hidden="true" style={{ willChange: "transform" }}>
            <circle cx="48" cy="48" r="44" fill="none" stroke="hsl(var(--accent) / .18)" strokeWidth="4" />
            <circle className="bt-boot-arc" cx="48" cy="48" r="44" fill="none" stroke="hsl(var(--accent))" strokeWidth="4" strokeLinecap="round" strokeDasharray="70 210" />
          </svg>
          <img src="/icon.svg" alt="" className="bt-boot-logo h-14 w-14 rounded-2xl" draggable={false} />
        </div>
        <div className="bt-boot-bar h-1 w-40 overflow-hidden rounded-full bg-accent/20"><i className="block h-full w-1/3 rounded-full bg-accent" /></div>
        <div className="h-5 text-sm text-muted transition-opacity duration-500" style={{ opacity: late ? 1 : 0 }}>Loading your library…</div>
      </div>
    </div>
  );
}

export function App() {
  const init = useStore((s) => s.init);
  const ready = useStore((s) => s.ready);
  useEffect(() => { void init(); }, [init]);
  if (!ready) return <BootSplash />;
  return (<>
    <Onboarding />
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<HomePage />} />
        <Route path="health" element={<HealthPage />} />
        <Route path="notes" element={<NotesPage />} />
        <Route path="notes/:id" element={<NotePage />} />
        <Route path="bios" element={<Navigate to="/notes" replace />} />
        <Route path="albums" element={<AlbumsPage />} />
        <Route path="albums/:id" element={<AlbumPage />} />
        <Route path="singles" element={<SinglesPage />} />
        <Route path="eras" element={<ErasPage />} />
        <Route path="eras/:id" element={<EraPage />} />
        <Route path="artists" element={<ArtistsPage />} />
        <Route path="artists/:id" element={<ArtistPage />} />
        <Route path="tracks" element={<TracksPage />} />
        <Route path="vote" element={<VotePage />} />
        <Route path="queue" element={<QueuePage />} />
        <Route path="playlists" element={<PlaylistsPage />} />
        <Route path="playlists/:playlistId" element={<PlaylistsPage />} />
        <Route path="search" element={<SearchPage />} />
        <Route path="discover" element={<DiscoverPage />} />
        <Route path="stats" element={<StatsPage />} />
        <Route path="stats/:kind/:id" element={<EntityStatsPage />} />
        <Route path="recaps" element={<RecapsPage />} />
        <Route path="wrapped" element={<WrappedPage />} />
        <Route path="settings" element={<SettingsPage />} />
        <Route path="*" element={<div className="p-8 text-muted">Nothing here.</div>} />
      </Route>
    </Routes></>
  );
}
