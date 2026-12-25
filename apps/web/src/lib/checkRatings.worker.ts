import { checkRatings, type CheckInput, type CheckResult } from './checkRatings.ts';
import { loadCore } from './core.ts';

export type CheckAnswer = { result: CheckResult } | { failed: 'core' | 'check' };
const page = self as unknown as { onmessage: ((e: MessageEvent<CheckInput>) => void) | null; postMessage(a: CheckAnswer): void };
page.onmessage = async (e) => {
  if (!await loadCore()) return page.postMessage({ failed: 'core' });
  try { page.postMessage({ result: checkRatings(e.data) }); } catch { page.postMessage({ failed: 'check' }); }
};
