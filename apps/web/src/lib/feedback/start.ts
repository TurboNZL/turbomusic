import { toPng } from 'html-to-image';
import { useStore } from '../store.ts';
import { createFeedback } from './feedback.ts';

let fb: ReturnType<typeof createFeedback> | null = null;
/** True while the Feedback plugin is switched on (Settings > Plugins). The toolbar also needs its own switch on the plugin's page. */
let pluginOn = false;

/** Starts the feedback toolbar (set up once); it shows only while the Feedback plugin is on and its "Show the feedback toolbar" switch is on. */
export function startFeedback() {
  pluginOn = true;
  if (fb) { fb.refresh(); return; }
  const f = createFeedback({
    app: 'TurboMusic',
    settings: () => { const s = useStore.getState().settings; return { enabled: pluginOn && s.feedbackOn, repo: s.feedbackRepo, token: s.feedbackToken }; },
    context: () => { const s = useStore.getState().settings; return { colours: String(s.theme), look: String(s.ui), glass: String(s.glass ?? ''), 'ui scale': String(s.uiScale ?? 1) }; },
    capture: (el) => toPng(el, { pixelRatio: 1, cacheBust: false }),
  });
  fb = f;
  let last = '';
  useStore.subscribe((st) => { const k = `${st.settings.feedbackOn}`; if (k !== last) { last = k; f.refresh(); } });
  window.addEventListener('popstate', () => f.pageChanged());
  const push = history.pushState.bind(history);
  history.pushState = (...a: Parameters<History['pushState']>) => { push(...a); f.pageChanged(); };
  f.refresh();
}

/** Hides the toolbar when the Feedback plugin is switched off (the unsent draft is kept). */
export function stopFeedback() {
  pluginOn = false;
  fb?.refresh();
}
