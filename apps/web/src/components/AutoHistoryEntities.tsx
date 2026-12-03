import { useEffect, useRef, useState } from 'react';
import { getLibrary } from '../lib/derive.ts';
import { buildListens } from '../lib/listens.ts';
import { historyCandidates } from '../lib/historyEntities.ts';
import { planImport } from '../lib/spotifyImport.ts';
import { createFromPlan } from '../lib/spotifyCreate.ts';
import { useStore } from '../lib/store.ts';

/**
 * Every artist (and their songs) that exists only in your listening history becomes a real entity by itself (hidden until imported), so every stats row
 * has a page and a menu and can be merged with the real artist it duplicates. Made in chunks so a long history never stalls the app.
 */
const AUTO_MIN_PLAYS = 1;
const CHUNK = 400;

export function AutoHistoryEntities() {
  const logs = useStore((s) => s.logsRev);
  const synced = useStore((s) => s.sync.pending === 0);
  const busy = useRef(false);
  const [again, setAgain] = useState(0);
  useEffect(() => {
    if (!synced || busy.current) return;
    const t = setTimeout(() => {
      busy.current = true;
      try {
        const lib = getLibrary();
        if (!lib.logs.length) return;
        const found = historyCandidates(lib, buildListens(lib), AUTO_MIN_PLAYS);
        if (!found.tracks) return;
        const more = found.list.tracks.length > CHUNK;
        if (more) found.list = { ...found.list, tracks: found.list.tracks.slice(0, CHUNK) };
        const { put, patch } = useStore.getState();
        createFromPlan(lib, planImport(lib, found.list), { put, patch }, { makeAlbums: true });
        if (more) setTimeout(() => setAgain((n) => n + 1), 3000); // the next chunk, once the first has been taken in
      } finally { busy.current = false; }
    }, 5000);
    return () => clearTimeout(t);
  }, [logs, synced, again]);
  return null;
}
