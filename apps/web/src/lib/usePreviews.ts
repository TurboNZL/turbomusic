import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Track } from './derive.ts';
import { fadeOut, loadPreview, middle, release, SNIPPET_MS, type Preview } from './preview.ts';
import { usePlayer } from './player.ts';

type Song = Pick<Track, 'id' | 'file' | 'title'>;

/**
 * 15-second previews (from the middle of a track) for the tracks on screen: every track is buffered as soon as it appears so a tap starts at
 * once, the music player is paused while one plays, and the volume follows the player's slider. Used by every Rank mode and by the home page's
 * ranking questions. `ahead` are the tracks of the question after this one: they are loaded a moment later, and taken over (not loaded again)
 * when that question comes up.
 */
export function usePreviews(tracks: Song[], enabled = true, ahead: Song[] = []) {
  const key = enabled ? tracks.map((t) => t.id).join('|') : '';
  const aheadKey = enabled ? ahead.map((t) => t.id).join('|') : '';
  const map = useRef(new Map<string, Promise<Preview | null>>());
  const seq = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [ready, setReady] = useState<ReadonlySet<string>>(new Set());
  const [playing, setPlaying] = useState<string | null>(null);
  /** a word about the preview that is loading or was refused, for the line under the cards */
  const [note, setNote] = useState<string | null>(null);
  const volume = usePlayer((s) => s.volume);
  const playerPlaying = usePlayer((s) => s.playing);
  const live = useRef(true);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);

  const stop = useCallback(() => {
    clearTimeout(timer.current);
    seq.current++; // a preview still resolving its source must not start after this
    map.current.forEach((p) => void p.then((v) => { if (v) void fadeOut(v.el); }));
    setPlaying(null); setNote(null);
  }, []);
  const load = useCallback((t: Song) => {
    const have = map.current.get(t.id);
    if (have || !t.file) return have;
    const p = loadPreview(t.file, usePlayer.getState().volume);
    map.current.set(t.id, p);
    void p.then((v) => { if (v && live.current && map.current.get(t.id) === p) setReady((r) => new Set(r).add(t.id)); });
    return p;
  }, []);

  // a layout effect: the loads are registered before the first paint of a question, so a tap that lands at once finds them
  useLayoutEffect(() => {
    clearTimeout(timer.current); seq.current++; setPlaying(null); setNote(null);
    const keep = new Set([...tracks, ...ahead].map((t) => t.id));
    const m = map.current;
    m.forEach((p, id) => { if (!enabled || !keep.has(id)) { m.delete(id); void p.then(release); } });
    setReady((r) => new Set([...r].filter((id) => m.has(id))));
    if (key) for (const t of tracks) load(t);
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!aheadKey) return;
    const t = setTimeout(() => { for (const x of ahead) load(x); }, 900); // once the songs on screen are on their way
    return () => clearTimeout(t);
  }, [aheadKey, key]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { const m = map.current; return () => { clearTimeout(timer.current); seq.current++; m.forEach((p) => void p.then(release)); m.clear(); }; }, []);

  useEffect(() => { map.current.forEach((p) => void p.then((v) => { if (v) v.el.volume = volume; })); }, [volume]);
  useEffect(() => { if (playerPlaying) stop(); }, [playerPlaying, stop]);
  // a preview must not keep playing once the app is left (the phone's home button, another app, a locked screen)
  useEffect(() => { const f = () => { if (document.hidden) stop(); }; document.addEventListener('visibilitychange', f); window.addEventListener('pagehide', stop); return () => { document.removeEventListener('visibilitychange', f); window.removeEventListener('pagehide', stop); }; }, [stop]);

  const start = useCallback((t: Song) => {
    const loading = load(t);
    if (!loading) return;
    stop();
    usePlayer.getState().pause();
    setPlaying(t.id);
    const mine = ++seq.current;
    // the tap is registered: the sound starts as soon as the middle of the song has arrived
    const slow = setTimeout(() => { if (mine === seq.current) setNote(`Loading ${t.title}…`); }, 250);
    const fail = (why: string) => { setPlaying(null); map.current.delete(t.id); setNote(why); };
    void loading.then((p) => {
      clearTimeout(slow);
      if (mine !== seq.current) return;
      if (!p) return fail(`Couldn't load a preview of ${t.title}`);
      setNote(null);
      p.el.volume = usePlayer.getState().volume;
      p.el.currentTime = middle(p.el);
      // a refused play (autoplay rules, an element another load took over) says so, and the next tap loads it afresh
      p.el.play().catch((err: unknown) => { if (mine === seq.current) fail(`Preview refused: ${(err as Error)?.name ?? 'error'}. Tap again.`); });
      timer.current = setTimeout(stop, SNIPPET_MS);
      p.el.addEventListener('ended', () => { if (mine === seq.current) stop(); }, { once: true }); // a short track must deselect its card when it ends
    });
  }, [load, stop]);
  /** play this track's preview, or stop it if it is the one playing */
  const toggle = useCallback((t: Song) => { if (playing === t.id) stop(); else start(t); }, [playing, start, stop]);

  return { ready, playing, note, start, toggle, stop };
}
export type PreviewState = ReturnType<typeof usePreviews>;
