import { describe, expect, it } from 'vitest';
import { rankHint, rankKey } from '../src/lib/rankKeys.ts';

describe('the keys of every Rank mode', () => {
  it('left and right are the first and the last card', () => {
    for (const n of [2, 3, 4]) { expect(rankKey('ArrowLeft', n)).toEqual({ do: 'card', index: 0 }); expect(rankKey('ArrowRight', n)).toEqual({ do: 'card', index: n - 1 }); }
  });
  it('one card: right is yes, left is no', () => {
    expect(rankKey('ArrowRight', 1)).toEqual({ do: 'card', index: 0, yes: true }); expect(rankKey('ArrowLeft', 1)).toEqual({ do: 'card', index: 0, yes: false });
    expect(rankKey('1', 1)).toBeNull(); expect(rankKey('ArrowDown', 1)).toBeNull();
  });
  it('down is a draw between two, the middle of three, nothing of four', () => {
    expect(rankKey('ArrowDown', 2)).toEqual({ do: 'equal' }); expect(rankKey('ArrowDown', 3)).toEqual({ do: 'card', index: 1 }); expect(rankKey('ArrowDown', 4)).toBeNull();
  });
  it('numbers reach every card, and no further; up skips; z takes back; other keys are left alone', () => {
    expect(rankKey('4', 4)).toEqual({ do: 'card', index: 3 }); expect(rankKey('4', 3)).toBeNull(); expect(rankKey('0', 3)).toBeNull();
    expect(rankKey('ArrowUp', 1)).toEqual({ do: 'skip' }); expect(rankKey('Z', 2)).toEqual({ do: 'undo' }); expect(rankKey('Enter', 2)).toBeNull(); expect(rankKey(' ', 2)).toBeNull();
  });
  it('says what a swipe means', () => {
    expect(rankHint(1, true, { yes: 'A 10', no: 'Not a 10' })).toContain('right for A 10, left for Not a 10'); expect(rankHint(3, true, undefined, true)).toContain('cut');
    for (const n of [2, 3, 4]) expect(rankHint(n, true)).not.toMatch(/left|right/); // with several cards it is which one, not which way
  });
});
