import { useEffect, useRef } from 'react';
import { getLibrary } from '../lib/derive.ts';
import { buildListens } from '../lib/listens.ts';
import { historyCandidates } from '../lib/historyEntities.ts';
import { planImport } from '../lib/spotifyImport.ts';
import { createFromPlan } from '../lib/spotifyCreate.ts';
import { useStore } from '../lib/store.ts';

/** Artists you play often that exist only in your listening history become real entities by themselves (hidden until imported), so every stats row has a page, a menu and can be merged. */
const AUTO_MIN_PLAYS = 3;

export function AutoHistoryEntities() {
  const logs = useStore((s) => s.logsRev);
  const synced = useStore((s) => s.sync.pending === 0);
  const busy = useRef(false);
  useEffect(() => {
    if (!synced || busy.current) return;
    const t = setTimeout(() => {
      busy.current = true;
      try {
        const lib = getLibrary();
        if (!lib.logs.length) return;
        const found = historyCandidates(lib, buildListens(lib), AUTO_MIN_PLAYS);
        if (!found.tracks) return;
        const { put, patch } = useStore.getState();
        createFromPlan(lib, planImport(lib, found.list), { put, patch }, { makeAlbums: true });
      } finally { busy.current = false; }
    }, 5000);
    return () => clearTimeout(t);
  }, [logs, synced]);
  return null;
}
