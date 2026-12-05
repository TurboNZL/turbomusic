import { describe, expect, it } from 'vitest';
import { geniusOptions, geniusUrl } from '../src/lib/genius.ts';

describe('genius links', () => {
  it('builds the address Genius uses', () => {
    expect(geniusUrl('Don Toliver', 'Surreal')).toBe('https://genius.com/Don-toliver-surreal-lyrics');
    expect(geniusUrl('Beyoncé', "Don't Hurt Yourself (feat. Jack White)")).toBe('https://genius.com/Beyonce-dont-hurt-yourself-lyrics');
    expect(geniusUrl('Simon & Garfunkel', 'The Sound of Silence')).toBe('https://genius.com/Simon-and-garfunkel-the-sound-of-silence-lyrics');
  });
  it('offers each name of the artist and a search', () => {
    const o = geniusOptions('Runaway', [['Kanye West', 'Ye']]);
    expect(o.map((x) => x.url)).toEqual(['https://genius.com/Kanye-west-runaway-lyrics', 'https://genius.com/Ye-runaway-lyrics', 'https://genius.com/search?q=Kanye%20West%20Runaway']);
  });
});
