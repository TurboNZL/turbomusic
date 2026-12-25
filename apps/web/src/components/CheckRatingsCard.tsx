import { useEffect, useRef, useState } from 'react';
import type { AlbumData, ProfileData, SyncRecord, TrackData, VoteData } from '@turbomusic/core';
import type { CheckInput, CheckResult, Score } from '../lib/checkRatings.ts';
import type { CheckAnswer } from '../lib/checkRatings.worker.ts';
import { coreRuns } from '../lib/core.ts';
import { useStore } from '../lib/store.ts';

const n = (x: number, one: string) => `${x.toLocaleString()} ${one}${x === 1 ? '' : 's'}`;
const live = <T,>(m: Map<string, SyncRecord> | undefined) => [...m?.values() ?? []].filter((r) => !r.deleted).map((r) => ({ id: r.id, data: r.data as T }));
const FAILED = {
  core: 'The shared core did not start on this device, so there is nothing to compare. The app is using its built-in rules, and your ratings work as before.',
  check: 'The shared core stopped with an error during the check, so nothing was compared. Your ratings have not changed.',
} as const;
const MOST = 100;

/** Settings > Data: do the shared core and the built-in rules give the same ratings for this library? Reads only, and works beside the page so that nothing freezes. */
export function CheckRatingsCard() {
  const [state, setState] = useState<'idle' | 'busy' | keyof typeof FAILED | { result: CheckResult; names: Map<string, string> }>('idle');
  const worker = useRef<Worker | null>(null);
  const stop = () => { worker.current?.terminate(); worker.current = null; };
  useEffect(() => stop, []);
  const run = () => {
    if (!coreRuns()) return setState('core');
    const { rows } = useStore.getState();
    const tracks = live<TrackData>(rows.tracks), albums = live<AlbumData>(rows.albums), profile = live<ProfileData>(rows.profiles)[0]?.data;
    const q: CheckInput = {
      tracks: tracks.map(({ id, data }) => ({ id, albums: data.albums, versionOf: data.versionOf })), albums: albums.map(({ id }) => ({ id })),
      votes: live<VoteData>(rows.votes).map(({ id, data }) => ({ ...data, id })), model: profile?.settings?.ratingModel === 'elo' ? 'elo' : 'preference',
    };
    const names = new Map([...tracks, ...albums].map(({ id, data }) => [id, data.title]));
    setState('busy');
    try {
      const w = worker.current = new Worker(new URL('../lib/checkRatings.worker.ts', import.meta.url), { type: 'module' });
      w.onmessage = (e: MessageEvent<CheckAnswer>) => { stop(); setState('failed' in e.data ? e.data.failed : { result: e.data.result, names }); };
      w.onerror = () => { stop(); setState('check'); };
      w.postMessage(q);
    } catch { stop(); setState('check'); }
  };
  const score = (s: Score) => `${s.rating === null ? '' : `${s.rating.toFixed(4)}, `}strength ${s.strength.toFixed(3)}, ${n(s.comparisons, 'comparison')}`;
  const done = typeof state === 'object' ? state : null;
  return (
    <div className="space-y-3 text-sm">
      <p className="text-muted">TurboMusic is moving to one shared core for all its apps. This works out every rating twice, with the core and with the older built-in rules, and compares them. Nothing is changed, and nothing leaves this device.</p>
      <button className="btn" disabled={state === 'busy'} onClick={run}>{state === 'busy' ? 'Checking…' : 'Check ratings'}</button>
      <div role="status" className="space-y-2">
        {typeof state === 'string' && state in FAILED && <p className="text-warn">{FAILED[state as keyof typeof FAILED]}</p>}
        {done && !done.result.songs && <p>There are no songs in this library yet, so there was nothing to compare.</p>}
        {done && done.result.songs > 0 && !done.result.differ.length && <p><b>All the same.</b> {n(done.result.songs, 'song')} and {n(done.result.votes, 'vote')} compared.</p>}
        {done && done.result.differ.length > 0 && <>
          <p className="text-warn"><b>{done.result.differ.length.toLocaleString()} differ</b>, out of {n(done.result.songs, 'song')} and {n(done.result.votes, 'vote')}.</p>
          <ul className="max-h-80 space-y-2 overflow-y-auto">
            {done.result.differ.slice(0, MOST).map((d) => <li key={`${d.album}${d.id}`}><b>{done.names.get(d.id)}</b>{d.album && ' (album)'}<br /><span className="text-muted">Built-in rules: {score(d.here)}<br />Shared core: {score(d.core)}</span></li>)}
          </ul>
          {done.result.differ.length > MOST && <p className="text-muted">The first {MOST} are listed.</p>}
        </>}
      </div>
    </div>
  );
}
