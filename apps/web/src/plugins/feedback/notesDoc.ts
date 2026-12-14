/**
 * Reads and writes a feedback session's `notes.md` (the file the toolbar uploads and the assistant works from) without losing
 * anything: every line that is not a numbered note is kept as it is, and a note keeps its number, its page and its "(on …)"
 * element. Marks: ✅ done · 🟡 partly done or not confirmed on a real device · ⬜ not done yet · none = not looked at.
 */

export type Mark = '✅' | '🟡' | '⬜' | '';
export const MARKS: { mark: Mark; label: string }[] = [
  { mark: '✅', label: 'Done' }, { mark: '🟡', label: 'Partly / unconfirmed' }, { mark: '⬜', label: 'Not done' }, { mark: '', label: 'Not looked at' },
];

export interface Note {
  /** `<page>#<number>`, stable while nobody renumbers the file. */
  key: string;
  page: string;
  n: number;
  mark: Mark;
  /** The note's words (may hold line breaks), without the mark and without the "(on …)" element. */
  text: string;
  /** The element it was left on, e.g. `button.btn.btn-ghost`. */
  on: string;
}

export interface PageInfo { page: string; context: string; image: string | null }

type Line = { kind: 'raw'; text: string } | { kind: 'note'; note: Note };

export interface NotesDoc { lines: Line[]; notes: Note[]; pages: PageInfo[] }

const NOTE = /^(\d+)\.\s(.*)$/;
const MARK = /^(✅|🟡|⬜)️?\s*/u;

function splitOn(body: string): { text: string; on: string } {
  const t = body.replace(/\s+$/, '');
  const i = t.lastIndexOf(' (on ');
  if (i >= 0 && t.endsWith(')')) return { text: t.slice(0, i), on: t.slice(i + 5, -1) };
  return { text: t, on: '' };
}

export function parseNotes(md: string): NotesDoc {
  const src = md.replace(/\r\n/g, '\n').split('\n');
  const lines: Line[] = [];
  const notes: Note[] = [];
  const pages: PageInfo[] = [];
  let page = '';
  for (let i = 0; i < src.length; i++) {
    const l = src[i];
    const h = /^##\s+(.*)$/.exec(l);
    if (h) { page = h[1].trim(); pages.push({ page, context: '', image: null }); lines.push({ kind: 'raw', text: l }); continue; }
    const cur = pages[pages.length - 1];
    if (cur && /^_.*_$/.test(l.trim()) && !cur.context) cur.context = l.trim().slice(1, -1);
    const img = /^!\[[^\]]*\]\(([^)]+)\)\s*$/.exec(l.trim());
    if (cur && img && !cur.image) cur.image = img[1];
    const m = page ? NOTE.exec(l) : null;
    if (!m) { lines.push({ kind: 'raw', text: l }); continue; }
    // a note runs on over the following lines until a blank line, the next note or a heading
    let body = m[2];
    while (i + 1 < src.length && src[i + 1].trim() !== '' && !NOTE.test(src[i + 1]) && !/^#/.test(src[i + 1])) body += `\n${src[++i]}`;
    const mk = MARK.exec(body);
    const mark = (mk ? mk[1] : '') as Mark;
    if (mk) body = body.slice(mk[0].length);
    const { text, on } = splitOn(body);
    let key = `${page}#${m[1]}`;
    for (let k = 2; notes.some((x) => x.key === key); k++) key = `${page}#${m[1]}~${k}`;
    const note: Note = { key, page, n: Number(m[1]), mark, text, on };
    notes.push(note); lines.push({ kind: 'note', note });
  }
  return { lines, notes, pages };
}

export const noteLine = (n: Note) => `${n.n}. ${n.mark ? `${n.mark} ` : ''}${n.text.trim()}${n.on ? ` (on ${n.on})` : ''}`;

/** The file again, with the notes' current marks and words. Untouched files come back byte for byte (apart from CRLF). */
export function writeNotes(doc: NotesDoc): string {
  return doc.lines.map((l) => (l.kind === 'raw' ? l.text : noteLine(l.note))).join('\n');
}

export interface NoteEdit { mark?: Mark; text?: string }

/** Applies edits by note key; notes that no longer exist are reported back so nothing is lost silently. */
export function applyEdits(doc: NotesDoc, edits: Record<string, NoteEdit>): { doc: NotesDoc; missing: string[] } {
  const byKey = new Map(doc.notes.map((n) => [n.key, n]));
  const missing: string[] = [];
  const changed = new Map<string, Note>();
  for (const [k, e] of Object.entries(edits)) {
    const n = byKey.get(k); if (!n) { missing.push(k); continue; }
    changed.set(k, { ...n, ...(e.mark !== undefined ? { mark: e.mark } : {}), ...(e.text !== undefined ? { text: e.text } : {}) });
  }
  const lines: Line[] = doc.lines.map((l) => (l.kind === 'note' && changed.has(l.note.key) ? { kind: 'note', note: changed.get(l.note.key)! } : l));
  return { doc: { lines, notes: lines.flatMap((l) => (l.kind === 'note' ? [l.note] : [])), pages: doc.pages }, missing };
}

export interface Tally { done: number; part: number; open: number; unmarked: number; total: number }
export function tally(notes: Note[]): Tally {
  const t: Tally = { done: 0, part: 0, open: 0, unmarked: 0, total: notes.length };
  for (const n of notes) { if (n.mark === '✅') t.done++; else if (n.mark === '🟡') t.part++; else if (n.mark === '⬜') t.open++; else t.unmarked++; }
  return t;
}

/** Session folders of one app in the feedback repo, newest first; `done/` ones after the open ones. */
export function sessionFolders(names: { name: string; type: string }[]): string[] {
  return names.filter((e) => e.type === 'dir' && /^\d{4}-\d{2}-\d{2}-\d{4}$/.test(e.name)).map((e) => e.name).sort().reverse();
}
