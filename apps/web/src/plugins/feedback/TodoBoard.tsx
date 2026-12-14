/**
 * The assistant's to-do list, as it really is: the numbered notes of each feedback session in the feedback repo, with their marks.
 * You can change a mark or the words of a note, look at the page (or its screenshot) to judge a fix, and "Send marks" writes the
 * notes.md files straight back to the repo. Edits wait on this device until they are sent.
 */
import { useCallback, useEffect, useMemo, useState } from 'react';
import { ExternalLink, Image as ImageIcon, RefreshCw, Send } from 'lucide-react';
import { useStore } from '../../lib/store.ts';
import { cn } from '../../lib/cn.ts';
import { Select } from '../../components/Select.tsx';
import { parseRepo } from '../../lib/feedback/feedbackPure.ts';
import type { PluginContext } from '../api.ts';
import { getBlob, getText, listDir, putText, GitHubError } from '../github.ts';
import { applyEdits, MARKS, parseNotes, sessionFolders, tally, writeNotes, type Mark, type Note, type NoteEdit, type NotesDoc } from './notesDoc.ts';

const APP_DIR = 'turbomusic';

interface SessionRef { path: string; name: string; done: boolean }
interface Loaded { doc: NotesDoc; sha: string }
type Filter = 'open' | 'all' | '✅' | '🟡' | '⬜' | 'none';
type Edits = Record<string, Record<string, NoteEdit>>;

const FILTERS: { value: Filter; label: string }[] = [
  { value: 'open', label: 'Not done yet (everything but ✅)' }, { value: 'all', label: 'Every note' },
  { value: '⬜', label: '⬜ Not done' }, { value: '🟡', label: '🟡 Partly / unconfirmed' }, { value: '✅', label: '✅ Done' }, { value: 'none', label: 'Not looked at (no mark)' },
];
const passes = (f: Filter, m: Mark) => (f === 'all' ? true : f === 'open' ? m !== '✅' : f === 'none' ? m === '' : m === f);

export function TodoBoard({ ctx }: { ctx: PluginContext }) {
  const { feedbackRepo, feedbackToken } = useStore((s) => s.settings);
  const repo = parseRepo(feedbackRepo);
  const [sessions, setSessions] = useState<SessionRef[] | null>(null);
  const [loaded, setLoaded] = useState<Record<string, Loaded>>({});
  const [which, setWhich] = useState<string>(() => ctx.storage.get('session', '*'));
  const [filter, setFilter] = useState<Filter>(() => ctx.storage.get('filter', 'open'));
  const [edits, setEditsState] = useState<Edits>(() => ctx.storage.get('edits', {}));
  const [busy, setBusy] = useState<'load' | 'send' | null>(null);
  const [msg, setMsg] = useState<string | null>(null);

  const setEdits = (fn: (e: Edits) => Edits) => setEditsState((prev) => { const next = fn(prev); ctx.storage.set('edits', next); return next; });
  useEffect(() => ctx.storage.set('session', which), [which, ctx]);
  useEffect(() => ctx.storage.set('filter', filter), [filter, ctx]);

  const load = useCallback(async () => {
    if (!repo || !feedbackToken) return;
    setBusy('load'); setMsg(null);
    try {
      const top = await listDir(repo.owner, repo.repo, APP_DIR, feedbackToken);
      const open = sessionFolders(top).map((name) => ({ path: `${APP_DIR}/${name}`, name, done: false }));
      let done: SessionRef[] = [];
      if (top.some((e) => e.name === 'done' && e.type === 'dir')) done = sessionFolders(await listDir(repo.owner, repo.repo, `${APP_DIR}/done`, feedbackToken)).map((name) => ({ path: `${APP_DIR}/done/${name}`, name, done: true }));
      const all = [...open, ...done];
      const got: Record<string, Loaded> = {};
      await Promise.all(all.map(async (s) => {
        try { const f = await getText(repo.owner, repo.repo, `${s.path}/notes.md`, feedbackToken); got[s.path] = { doc: parseNotes(f.text), sha: f.sha }; }
        catch (e) { if (!(e instanceof GitHubError && e.status === 404)) throw e; }
      }));
      setSessions(all.filter((s) => got[s.path])); setLoaded(got);
    } catch (e) { setMsg((e as Error).message); }
    finally { setBusy(null); }
  }, [repo?.owner, repo?.repo, feedbackToken]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => { void load(); }, [load]);

  const changeCount = Object.values(edits).reduce((n, e) => n + Object.keys(e).length, 0);

  async function send() {
    if (!repo || !feedbackToken) return;
    setBusy('send'); setMsg(null);
    const done: string[] = []; const problems: string[] = [];
    for (const [path, e] of Object.entries(edits)) {
      if (!Object.keys(e).length) continue;
      const name = path.split('/').pop()!;
      try {
        // always start from what is on GitHub now, so marks the assistant set meanwhile are kept
        for (let attempt = 0; ; attempt++) {
          const cur = await getText(repo.owner, repo.repo, `${path}/notes.md`, feedbackToken);
          const remote = parseNotes(cur.text);
          const { doc, missing } = applyEdits(remote, e);
          const text = writeNotes(doc);
          if (missing.length) problems.push(`${name}: ${missing.length} note${missing.length === 1 ? '' : 's'} no longer in the file (${missing.join(', ')}), not sent`);
          try {
            const sha = text === cur.text.replace(/\r\n/g, '\n') ? cur.sha : await putText(repo.owner, repo.repo, `${path}/notes.md`, text, cur.sha, `feedback: TurboMusic marks for ${name}`, feedbackToken);
            setLoaded((l) => ({ ...l, [path]: { doc, sha } }));
            setEdits((all) => { const n = { ...all }; delete n[path]; return n; });
            done.push(name); break;
          } catch (err) { if (err instanceof GitHubError && err.status === 409 && attempt < 2) continue; throw err; }
        }
      } catch (err) { problems.push(`${name}: ${(err as Error).message}`); }
    }
    setBusy(null);
    const text = [done.length ? `Sent the marks for ${done.join(', ')}.` : '', ...problems].filter(Boolean).join(' ');
    setMsg(text || 'Nothing to send.');
    if (done.length && !problems.length) ctx.toast('Marks sent to the feedback repo.');
  }

  const view = useMemo(() => {
    if (!sessions) return [];
    const list = which === '*' ? sessions : sessions.filter((s) => s.path === which);
    return list.map((s) => {
      const doc = loaded[s.path].doc; const e = edits[s.path] ?? {};
      const notes = doc.notes.map((n) => ({ ...n, ...e[n.key], edited: !!e[n.key] }));
      // a note you just changed stays in view even when it no longer matches the filter, until it is sent
      return { s, doc, notes: notes.filter((n) => passes(filter, n.mark) || n.edited), all: notes };
    }).filter((v) => v.notes.length > 0 || which !== '*');
  }, [sessions, loaded, edits, which, filter]);

  if (!repo || !feedbackToken) return <p className="text-sm text-muted">Fill in the repository and a GitHub token above (Contents: read and write on that repository) to see the notes and send marks.</p>;

  const options = [{ value: '*', label: 'Every session' }, ...(sessions ?? []).map((s) => {
    const t = tally(loaded[s.path].doc.notes);
    return { value: s.path, label: `${s.name}${s.done ? ' (done folder)' : ''} · ${t.total - t.done} of ${t.total} not done` };
  })];

  const edit = (path: string, original: Note, patch: NoteEdit) => setEdits((all) => {
    const cur = { ...(all[path]?.[original.key] ?? {}), ...patch };
    // an edit that puts a note back as it is on GitHub is no edit
    if (cur.mark === original.mark) delete cur.mark;
    if (cur.text === original.text) delete cur.text;
    const forPath = { ...(all[path] ?? {}) };
    if (Object.keys(cur).length) forPath[original.key] = cur; else delete forPath[original.key];
    const n = { ...all, [path]: forPath }; if (!Object.keys(forPath).length) delete n[path];
    return n;
  });

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end gap-2">
        <label className="min-w-[14rem] flex-1 space-y-1 text-sm"><span className="text-muted">Session</span><Select value={which} onChange={setWhich} options={options} /></label>
        <label className="min-w-[14rem] flex-1 space-y-1 text-sm"><span className="text-muted">Show</span><Select value={filter} onChange={(v) => setFilter(v as Filter)} options={FILTERS} /></label>
        <button className="btn" onClick={() => void load()} disabled={busy !== null} title="Read the notes from GitHub again"><RefreshCw size={15} className={cn(busy === 'load' && 'animate-spin')} />Reload</button>
        <button className="btn btn-accent" onClick={() => void send()} disabled={busy !== null || !changeCount}><Send size={15} />{busy === 'send' ? 'Sending…' : `Send marks${changeCount ? ` (${changeCount})` : ''}`}</button>
      </div>
      {msg && <p className="text-sm text-muted" role="status" aria-live="polite">{msg}</p>}
      {busy === 'load' && !sessions && <p className="text-sm text-muted">Reading the notes…</p>}
      {sessions && !view.length && <p className="text-sm text-muted">No notes match.</p>}
      {view.map(({ s, doc, notes, all }) => (
        <div key={s.path} className="space-y-3">
          {which === '*' && <h3 className="text-sm font-semibold">{s.name}{s.done && <span className="font-normal text-muted"> · done folder</span>} <span className="font-normal text-muted">· {all.filter((n) => n.mark !== '✅').length} of {all.length} not done</span></h3>}
          {doc.pages.filter((p) => notes.some((n) => n.page === p.page)).map((p) => (
            <PageNotes key={p.page} repo={repo} token={feedbackToken} sessionPath={s.path} page={p.page} context={p.context} image={p.image} ctx={ctx}
              notes={notes.filter((n) => n.page === p.page)} originals={doc.notes} onEdit={(orig, patch) => edit(s.path, orig, patch)} />))}
        </div>))}
    </div>
  );
}

function PageNotes({ repo, token, sessionPath, page, context, image, notes, originals, onEdit, ctx }: {
  repo: { owner: string; repo: string }; token: string; sessionPath: string; page: string; context: string; image: string | null; ctx: PluginContext;
  notes: (Note & { edited: boolean })[]; originals: Note[]; onEdit: (original: Note, patch: NoteEdit) => void;
}) {
  const [shot, setShot] = useState<string | 'loading' | null>(null);
  useEffect(() => () => { if (shot && shot !== 'loading') URL.revokeObjectURL(shot); }, [shot]);
  async function showShot() {
    if (shot) { setShot(null); return; }
    if (!image) return;
    setShot('loading');
    try { setShot(URL.createObjectURL(await getBlob(repo.owner, repo.repo, `${sessionPath}/${image}`, token))); }
    catch (e) { setShot(null); ctx.toast((e as Error).message); }
  }
  // feedback pages are app paths; anything else (a full address) is not opened from here
  const canOpen = page.startsWith('/') && !page.startsWith('//');
  return (
    <section className="rounded-theme border border-line p-3">
      <div className="flex flex-wrap items-center gap-2">
        <h4 className="min-w-0 flex-1 truncate font-mono text-sm">{page}</h4>
        {canOpen && <button className="btn btn-ghost !px-2 !py-1 text-xs" onClick={() => ctx.navigate(page)} title="Go to this page to check it"><ExternalLink size={14} />Open page</button>}
        {image && <button className="btn btn-ghost !px-2 !py-1 text-xs" onClick={() => void showShot()} aria-pressed={!!shot}><ImageIcon size={14} />{shot ? 'Hide screenshot' : 'Screenshot'}</button>}
      </div>
      {context && <p className="mt-1 text-xs text-muted">{context}</p>}
      {shot === 'loading' && <p className="mt-2 text-xs text-muted">Loading the screenshot…</p>}
      {shot && shot !== 'loading' && <img src={shot} alt={`Screenshot of ${page} when the notes were made`} className="mt-2 w-full rounded-theme border border-line" />}
      <ol className="mt-3 space-y-3">
        {notes.map((n) => {
          const orig = originals.find((o) => o.key === n.key)!;
          return (
            <li key={n.key} className="space-y-1.5" data-edited={n.edited || undefined}>
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="w-7 shrink-0 text-sm font-semibold tabular-nums text-muted">{n.n}.</span>
                <div role="radiogroup" aria-label={`Mark for note ${n.n}`} className="flex flex-wrap gap-1">
                  {MARKS.map((m) => (
                    <button key={m.label} role="radio" aria-checked={n.mark === m.mark} data-selected={n.mark === m.mark || undefined} title={m.label}
                      className={cn('btn !px-2 !py-0.5 text-xs', n.mark === m.mark && 'btn-accent')} onClick={() => onEdit(orig, { mark: m.mark })}>
                      {m.mark ? `${m.mark} ` : ''}{m.label}</button>))}
                </div>
                {n.edited && <span className="text-xs text-muted">changed, not sent</span>}
              </div>
              <textarea className="input w-full text-sm [field-sizing:content]" rows={2} value={n.text} aria-label={`Note ${n.n}`}
                onChange={(e) => onEdit(orig, { text: e.target.value })} />
              {n.on && <p className="font-mono text-xs text-muted">on {n.on}</p>}
            </li>);
        })}
      </ol>
    </section>
  );
}
