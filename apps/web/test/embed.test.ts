import { describe, expect, it } from 'vitest';
import { embedUrl } from '../src/plugins/embed.ts';

describe('embed addresses', () => {
  it('carry the look and keep the page query', () => {
    const u = new URL(embedUrl('https://music.example', '/settings?tab=app', { ui: 'expressive', theme: 'lavender', glass: 'real', layout: 'dock', uiScale: 0.8 }));
    expect(u.pathname).toBe('/settings');
    expect(u.searchParams.get('tab')).toBe('app');
    expect(Object.fromEntries([...u.searchParams].filter(([k]) => k.startsWith('turbo-')))).toEqual({
      'turbo-embed': '1', 'turbo-look': 'expressive', 'turbo-theme': 'lavender', 'turbo-glass': 'real', 'turbo-layout': 'dock', 'turbo-scale': '0.8',
    });
  });
  it('leave out what is not known', () => {
    const u = new URL(embedUrl('https://music.example', '/', {}));
    expect([...u.searchParams.keys()]).toEqual(['turbo-embed']);
  });
});
