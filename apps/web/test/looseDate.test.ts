import { describe, expect, it } from 'vitest';
import { parseLooseDate } from '../src/lib/looseDate.ts';

describe('parseLooseDate', () => {
  it('reads common written forms', () => {
    for (const t of ['February 14, 2012', '14 Feb 2012', '14th of February 2012', 'Feb 14th, 2012', '2012-02-14', '2012/2/14', '14.02.2012', '02/14/2012']) expect(parseLooseDate(t)).toBe('2012-02-14');
  });
  it('reads partial dates and refuses guesses', () => {
    expect(parseLooseDate('Feb 2012')).toBe('2012-02');
    expect(parseLooseDate('2012')).toBe('2012');
    expect(parseLooseDate('03/04/2012')).toBeNull(); // day-first or month-first: not guessed
    expect(parseLooseDate('31 Feb 2012')).toBeNull();
    expect(parseLooseDate('hello')).toBeNull();
  });
});
