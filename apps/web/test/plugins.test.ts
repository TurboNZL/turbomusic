import { describe, expect, it } from 'vitest';
import { PLUGIN_API } from '../src/plugins/api.ts';
import { incompatibility, isOn, manifestProblems, parseSource, parseStore, sourceLabel, trustedSource } from '../src/plugins/pluginsPure.ts';
import { applyEdits, parseNotes, sessionFolders, tally, writeNotes } from '../src/plugins/feedback/notesDoc.ts';

describe('plugin sources', () => {
  it('reads Author/Repo/Folder, @ref and GitHub tree links', () => {
    expect(parseSource('TurboNZL/turboengine-extras/plugins/discord')).toEqual({ owner: 'TurboNZL', repo: 'turboengine-extras', dir: 'plugins/discord', ref: 'main' });
    expect(parseSource('a/b@v2')).toEqual({ owner: 'a', repo: 'b', dir: '', ref: 'v2' });
    expect(parseSource('https://github.com/a/b/tree/dev/x/y')).toEqual({ owner: 'a', repo: 'b', dir: 'x/y', ref: 'dev' });
    expect(parseSource('just-one')).toBeNull();
    expect(parseSource('a/b/../c')).toBeNull();
    expect(sourceLabel(parseSource('a/b/c@v1')!)).toBe('a/b/c@v1');
  });
  it('trusts only TurboNZL', () => {
    expect(trustedSource(parseSource('turbonzl/x')!)).toBe(true);
    expect(trustedSource(parseSource('someone/x')!)).toBe(false);
  });
  it('checks manifests and the API version', () => {
    expect(manifestProblems({ id: 'discord', name: 'Discord', description: 'd', version: '1.0.0', api: PLUGIN_API })).toEqual([]);
    expect(manifestProblems({ id: 'Bad Id', name: 'x', description: 'd', version: '1', api: 1 })).toHaveLength(1);
    expect(manifestProblems({ id: 'x', name: 'x', description: 'd', version: '1', api: 1, entry: '../evil.js' })).toHaveLength(1);
    expect(manifestProblems(null)).toHaveLength(1);
    expect(incompatibility(PLUGIN_API)).toBeNull();
    expect(incompatibility(PLUGIN_API - 1)).toMatch(/older/);
    expect(incompatibility(PLUGIN_API + 1)).toMatch(/newer/);
  });
  it('keeps only usable store entries', () => {
    expect(parseStore({ plugins: [{ id: 'a', name: 'A', description: 'd', source: 'TurboNZL/x/y' }, { id: 'b' }, { id: 'c', name: 'C', description: 'd', source: 'nope' }] }).map((e) => e.id)).toEqual(['a']);
    expect(parseStore('junk')).toEqual([]);
  });
  it('switch state: saved choice wins over the default', () => {
    expect(isOn({}, 'feedback', true)).toBe(true);
    expect(isOn({ feedback: false }, 'feedback', true)).toBe(false);
    expect(isOn({}, 'x', undefined)).toBe(false);
  });
});

const SAMPLE = `# Feedback for TurboMusic

Started 2026-12-11T10:07:11.562Z

## /settings?tab=app

_look: expressive · glass: real_

![/settings?tab=app](settings-tab-app.png)

1. right so you still haven't fixed this bar. (on input.bt-range.bt-hit)
2. ✅ Oh and second note (on input.min-w-[3.5rem].flex-1)
3. 🟡 This menu is so dumb.
When merging, I want to pick (and see covers). (on h2.font-semibold)

## /
4. no element here
1. ⬜ first`;

describe('feedback notes', () => {
  it('reads marks, multi-line notes, elements, pages and screenshots', () => {
    const d = parseNotes(SAMPLE);
    expect(d.notes.map((n) => [n.key, n.mark, n.on])).toEqual([
      ['/settings?tab=app#1', '', 'input.bt-range.bt-hit'],
      ['/settings?tab=app#2', '✅', 'input.min-w-[3.5rem].flex-1'],
      ['/settings?tab=app#3', '🟡', 'h2.font-semibold'],
      ['/#4', '', ''],
      ['/#1', '⬜', ''],
    ]);
    expect(d.notes[2].text).toBe('This menu is so dumb.\nWhen merging, I want to pick (and see covers).');
    expect(d.pages[0]).toEqual({ page: '/settings?tab=app', context: 'look: expressive · glass: real', image: 'settings-tab-app.png' });
    expect(tally(d.notes)).toEqual({ done: 1, part: 1, open: 1, unmarked: 2, total: 5 });
  });
  it('writes an untouched file back unchanged', () => {
    expect(writeNotes(parseNotes(SAMPLE))).toBe(SAMPLE);
  });
  it('applies marks and words, and reports notes that are gone', () => {
    const { doc, missing } = applyEdits(parseNotes(SAMPLE), { '/settings?tab=app#1': { mark: '✅' }, '/settings?tab=app#2': { mark: '' }, '/#1': { text: 'first, edited' }, '/gone#9': { mark: '✅' } });
    const out = writeNotes(doc);
    expect(out).toContain("1. ✅ right so you still haven't fixed this bar. (on input.bt-range.bt-hit)");
    expect(out).toContain('2. Oh and second note (on input.min-w-[3.5rem].flex-1)');
    expect(out).toContain('1. ⬜ first, edited');
    expect(missing).toEqual(['/gone#9']);
    // a second read of the written file gives the same notes
    expect(parseNotes(out).notes.map((n) => n.mark)).toEqual(['✅', '', '🟡', '', '⬜']);
  });
  it('lists session folders newest first', () => {
    expect(sessionFolders([{ name: '2026-12-10-2354', type: 'dir' }, { name: 'done', type: 'dir' }, { name: '2026-12-14-2103', type: 'dir' }, { name: 'README.md', type: 'file' }, { name: 'debug-2026-12-10-190534', type: 'dir' }]))
      .toEqual(['2026-12-14-2103', '2026-12-10-2354']);
  });
});
