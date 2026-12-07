import { useStore } from './store.ts';

/**
 * Saving a vote, a thumb or a memory changes the data that every rating is worked out from, so the whole derived library is rebuilt (about a
 * tenth of a second on a big library, several times that on a phone) and every list on screen redraws. Done on each press it froze the screen
 * right when the next press, tap or swipe came. So these writes are saved at once but QUIET (see `store.put`), and the screens hear about them
 * here, once, after the user pauses (or at the latest `max` ms after the first waiting change, or when the page is left or hidden).
 * Anything that shows the change in the meantime does so from its own pending counters, and registers a `settled` callback to drop them.
 */
const settled: Array<() => void> = [];
let timer: ReturnType<typeof setTimeout> | undefined;
let firstAt = 0;

export function flushRefresh() {
  clearTimeout(timer); timer = undefined; firstAt = 0;
  const done = settled.splice(0);
  const refresh = useStore.getState().refresh;
  // the rebuild happens in a render after this; the pending counters are cleared in the same batch so the numbers never go backwards
  refresh();
  for (const f of done) f();
}

export function scheduleRefresh(delay: number, settledFn?: () => void, max = 10_000) {
  if (settledFn) settled.push(settledFn);
  const now = Date.now();
  if (!firstAt) firstAt = now;
  clearTimeout(timer);
  const wait = Math.max(0, Math.min(delay, firstAt + max - now));
  const idle = (window as unknown as { requestIdleCallback?: (f: () => void, o?: { timeout: number }) => void }).requestIdleCallback;
  timer = setTimeout(() => { if (idle) idle(flushRefresh, { timeout: 1500 }); else flushRefresh(); }, wait);
}

if (typeof window !== 'undefined') {
  // nothing may be left unannounced when the app goes to the background
  window.addEventListener('pagehide', flushRefresh);
  document.addEventListener('visibilitychange', () => { if (document.hidden) flushRefresh(); });
}
