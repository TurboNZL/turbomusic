import { create } from 'zustand';

/**
 * Thumbs are saved a moment after the press (see RateBlock), and the song's comparison count comes from the saved votes, so the badge would
 * lag behind the press. This counts the presses that are not saved yet so the badge can show them at once.
 */
export const usePendingThumbs = create<{ n: Record<string, number> }>(() => ({ n: {} }));
export const addPendingThumb = (id: string) => usePendingThumbs.setState((s) => ({ n: { ...s.n, [id]: (s.n[id] ?? 0) + 1 } }));
export const clearPendingThumb = (id: string, count = 1) => usePendingThumbs.setState((s) => {
  const left = (s.n[id] ?? 0) - count;
  const n = { ...s.n };
  if (left > 0) n[id] = left; else delete n[id];
  return { n };
});
