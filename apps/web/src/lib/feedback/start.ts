import { toPng } from 'html-to-image';
import { useStore } from '../store.ts';
import { createFeedback } from './feedback.ts';

/** Starts the feedback toolbar; it shows only while Settings > This app > Feedback toolbar is on. */
export function startFeedback() {
  const fb = createFeedback({
    app: 'TurboMusic',
    settings: () => { const s = useStore.getState().settings; return { enabled: s.feedbackOn, repo: s.feedbackRepo, token: s.feedbackToken }; },
    context: () => { const s = useStore.getState().settings; return { colours: String(s.theme), look: String(s.ui), glass: String(s.glass ?? ''), 'ui scale': String(s.uiScale ?? 1) }; },
    capture: (el) => toPng(el, { pixelRatio: 1, cacheBust: false }),
  });
  let last = '';
  useStore.subscribe((st) => { const k = `${st.settings.feedbackOn}`; if (k !== last) { last = k; fb.refresh(); } });
  window.addEventListener('popstate', () => fb.pageChanged());
  const push = history.pushState.bind(history);
  history.pushState = (...a: Parameters<History['pushState']>) => { push(...a); fb.pageChanged(); };
  fb.refresh();
}
