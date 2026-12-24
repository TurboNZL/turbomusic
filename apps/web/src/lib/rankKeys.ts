/** What a key does on a Rank board of `n` cards. Pure, so every mode answers to the same keys (tested). */
export type RankKey = { do: 'card'; index: number; yes?: boolean } | { do: 'skip' } | { do: 'equal' } | { do: 'undo' } | null;

/**
 * ← and → are the first and the last card (once to listen, the same key again to pick it); with three cards ↓ is the one in the middle, and
 * the number keys reach every card. With one card → means yes and ← means no. ↑ skips. With two cards ↓ saves a draw. Z takes the last answer back.
 */
export function rankKey(key: string, n: number): RankKey {
  if (key === 'ArrowUp') return { do: 'skip' };
  if (key.toLowerCase() === 'z') return { do: 'undo' };
  if (key === 'ArrowLeft') return n === 1 ? { do: 'card', index: 0, yes: false } : { do: 'card', index: 0 };
  if (key === 'ArrowRight') return n === 1 ? { do: 'card', index: 0, yes: true } : { do: 'card', index: n - 1 };
  if (key === 'ArrowDown') return n === 2 ? { do: 'equal' } : n === 3 ? { do: 'card', index: 1 } : null;
  const i = Number(key) - 1;
  return n > 1 && Number.isInteger(i) && i >= 0 && i < n ? { do: 'card', index: i } : null;
}

/** The line under the cards that says how it works. */
export const rankHint = (n: number, touch: boolean, yesNo?: { yes: string; no: string }, cut = false): string => {
  const pick = cut ? 'cut' : 'pick';
  if (yesNo) return touch ? `Tap to listen. Swipe right for ${yesNo.yes}, left for ${yesNo.no}.` : `Click or press ← → to listen. Swipe, or press → twice for ${yesNo.yes}, ← twice for ${yesNo.no}.`;
  // (no left or right here: with several cards the answer is WHICH one you swipe, not where to)
  if (touch) return `Tap to listen, flick a card away to ${pick} it.`;
  return `Click or press ${n === 2 ? '← or →' : n === 3 ? '←, ↓ or →' : `1 to ${n}`} to listen. Flick a card away, or press twice, to ${pick} it.`;
};
