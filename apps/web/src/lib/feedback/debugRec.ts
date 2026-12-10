import { toBase64, parseRepo } from './feedbackPure.ts';

/**
 * Low-quality debug recorder: a ring buffer of what the page did behind the scenes (pointer/touch events with a hit test,
 * state of the Rank cards, breadcrumbs from the app via dbg(), errors). No video; small enough to send as one JSON file.
 * Off until start(); the app calls dbg() freely (it is a no-op while not recording).
 */
interface Ev { t: number; k: string; d?: unknown }
const MAX = 4000;
let buf: Ev[] = [];
let on = false;
let t0 = 0;
let cleanup: Array<() => void> = [];
let snapTimer = 0;

const r1 = (n: number) => Math.round(n * 10) / 10;
function desc(el: Element | null): string {
  if (!el) return 'null';
  let s = el.tagName.toLowerCase();
  if (el.id) s += '#' + el.id;
  const c = typeof el.className === 'string' ? el.className.trim().split(/\s+/).slice(0, 3).join('.') : '';
  if (c) s += '.' + c;
  return s;
}

export function recording() { return on; }

export function dbg(k: string, d?: unknown) {
  if (!on) return;
  buf.push({ t: Math.round(performance.now() - t0), k, d });
  if (buf.length > MAX) buf.splice(0, buf.length - MAX);
}

function cards() {
  return Array.from(document.querySelectorAll<HTMLElement>('.vote-card')).map((c) => {
    const cs = getComputedStyle(c); const b = c.getBoundingClientRect();
    return { r: [r1(b.x), r1(b.y), r1(b.width), r1(b.height)], pe: cs.pointerEvents, op: cs.opacity, tf: cs.transform === 'none' ? '' : cs.transform.slice(0, 60), z: cs.zIndex, flung: c.dataset.flung ?? '', anim: cs.animationName };
  });
}

function pointer(e: PointerEvent | MouseEvent | Touch, k: string, extra?: Record<string, unknown>) {
  const x = 'clientX' in e ? e.clientX : 0; const y = 'clientY' in e ? e.clientY : 0;
  const hit = document.elementFromPoint(x, y);
  const card = hit?.closest('.vote-card');
  dbg(k, { x: r1(x), y: r1(y), hit: desc(hit), inCard: !!card, hitPe: hit ? getComputedStyle(hit).pointerEvents : '', ...extra });
}

export function start() {
  if (on) return;
  buf = []; t0 = performance.now(); on = true;
  dbg('start', { url: location.pathname + location.search, ua: navigator.userAgent, size: [innerWidth, innerHeight], dpr: devicePixelRatio, rank: document.documentElement.dataset.rankPlay ?? '' });
  const add = <T extends Event>(t: EventTarget, name: string, fn: (e: T) => void) => {
    t.addEventListener(name, fn as EventListener, true); cleanup.push(() => t.removeEventListener(name, fn as EventListener, true));
  };
  let lastMove = 0;
  add<PointerEvent>(document, 'pointerdown', (e) => { pointer(e, 'pdown', { type: e.pointerType, id: e.pointerId, cards: cards() }); });
  add<PointerEvent>(document, 'pointermove', (e) => { if (e.buttons === 0 && e.pointerType === 'mouse') return; const n = performance.now(); if (n - lastMove < 60) return; lastMove = n; pointer(e, 'pmove', { type: e.pointerType }); });
  add<PointerEvent>(document, 'pointerup', (e) => { pointer(e, 'pup', { type: e.pointerType, cards: cards() }); });
  add<PointerEvent>(document, 'pointercancel', (e) => { pointer(e, 'pcancel', { type: e.pointerType }); });
  add<MouseEvent>(document, 'click', (e) => { pointer(e, 'click', { cards: cards() }); });
  add<TouchEvent>(document, 'touchstart', (e) => { const t = e.touches[0]; if (t) pointer(t, 'tstart', { n: e.touches.length }); });
  add<TouchEvent>(document, 'touchend', (e) => { const t = e.changedTouches[0]; if (t) pointer(t, 'tend'); });
  add<TouchEvent>(document, 'touchcancel', () => dbg('tcancel'));
  add<Event>(document, 'visibilitychange', () => dbg('visibility', document.visibilityState));
  add<ErrorEvent>(window, 'error', (e) => dbg('error', { msg: e.message, at: `${e.filename}:${e.lineno}` }));
  add<PromiseRejectionEvent>(window, 'unhandledrejection', (e) => dbg('rejection', String(e.reason).slice(0, 300)));
  add<Event>(window, 'popstate', () => dbg('nav', location.pathname));
  const ce = console.error.bind(console); console.error = (...a: unknown[]) => { dbg('console.error', a.map((x) => String(x)).join(' ').slice(0, 300)); ce(...a); };
  cleanup.push(() => { console.error = ce; });
  // a slow heartbeat: what the cards look like when nothing is happening
  snapTimer = window.setInterval(() => { if (document.querySelector('.vote-card')) dbg('snap', { cards: cards(), rank: document.documentElement.dataset.rankPlay ?? '' }); }, 1000);
  cleanup.push(() => clearInterval(snapTimer));
}

export function stop() {
  if (!on) return;
  dbg('stop');
  on = false; cleanup.forEach((f) => f()); cleanup = [];
}

export function dump() { return { startedAt: new Date(Date.now() - (performance.now() - t0)).toISOString(), events: buf }; }

export async function send(settings: { repo: string; token: string }, note: string): Promise<string> {
  const r = parseRepo(settings.repo);
  if (!r || !settings.token) throw new Error('Set the feedback repository and token in Settings first.');
  const d = new Date(); const p = (n: number) => String(n).padStart(2, '0');
  const dir = `turbomusic/debug-${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
  const body = JSON.stringify({ note, ...dump() });
  const res = await fetch(`https://api.github.com/repos/${r.owner}/${r.repo}/contents/${dir}/recording.json`, {
    method: 'PUT', headers: { Authorization: `Bearer ${settings.token}`, Accept: 'application/vnd.github+json', 'Content-Type': 'application/json' },
    body: JSON.stringify({ message: `debug recording: TurboMusic ${dir}`, content: toBase64(body) }),
  });
  if (!res.ok) throw new Error(`GitHub says ${res.status}. ${(await res.text()).slice(0, 120)}`);
  return dir;
}
