/**
 * Feedback: the first plugin. While it is on, the feedback toolbar (draw, notes, debug recorder) can be shown, and its page holds
 * the toolbar's settings and the to-do board: every feedback note in the feedback repo with its mark, editable, sent back with
 * "Send marks".
 */
import { Section } from '../../components/Section.tsx';
import { FeedbackCard } from '../../components/FeedbackCard.tsx';
import { startFeedback, stopFeedback } from '../../lib/feedback/start.ts';
import { PLUGIN_API, type PluginPageProps, type TurboPlugin } from '../api.ts';
import { TodoBoard } from './TodoBoard.tsx';

function FeedbackPage({ ctx }: PluginPageProps) {
  return <>
    <Section title="Feedback toolbar"><FeedbackCard /></Section>
    <Section title="Notes and marks">
      <p className="text-sm text-muted">These are the notes exactly as the assistant reads them in the feedback repository, with their marks: ✅ done, 🟡 partly done or not confirmed on a real device, ⬜ not done, no mark = not looked at yet. Open a page to check a fix, change the mark or the words, then Send marks to save them back to the repository.</p>
      <TodoBoard ctx={ctx} />
    </Section>
  </>;
}

export const feedbackPlugin: TurboPlugin = {
  id: 'feedback',
  name: 'Feedback',
  description: 'The feedback toolbar, and the notes the assistant works from, with marks you can change and send back.',
  version: '1.0.0',
  api: PLUGIN_API,
  author: 'TurboNZL',
  builtIn: true,
  defaultOn: true,
  activate() { startFeedback(); return stopFeedback; },
  Page: FeedbackPage,
};
