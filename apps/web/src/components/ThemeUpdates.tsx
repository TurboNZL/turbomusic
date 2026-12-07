import { useState } from 'react';
import { Plus, RefreshCw, Trash2, Undo2 } from 'lucide-react';
import { OFFICIAL_PACKS } from 'turbothemes';
import { Section } from './Section.tsx';
import { useStore } from '../lib/store.ts';
import { themeEngine } from '../lib/appearance.ts';
import { useCatalog } from '../lib/useCatalog.ts';

/** Where the look comes from, and the button that fetches newer themes. The themes live in their own repository, so they can change without an app update. */
export function ThemeUpdates() {
  useCatalog();
  const { settings, updateSettings } = useStore();
  const engine = themeEngine(settings);
  const v = engine.version();
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [repo, setRepo] = useState('');
  const [packMsg, setPackMsg] = useState<string | null>(null);
  const [packBusy, setPackBusy] = useState(false);
  const packs = engine.packs.list();
  async function addPack(input: string) {
    setPackBusy(true); setPackMsg(null);
    try { const r = await engine.packs.add(input); setPackMsg(r.message); if (r.ok) setRepo(''); } finally { setPackBusy(false); }
  }

  async function check() {
    setBusy(true); setMsg(null);
    try { setMsg((await engine.update()).message); } finally { setBusy(false); }
  }

  return (
    <Section title="Themes">
      <p className="text-sm text-muted">
        The colours, UI styles and layouts come from the turbothemes repository, not from this app, so they can improve without an app update.
        {' '}Now using: <span className="font-medium text-fg">{v.origin === 'downloaded' ? 'downloaded themes' : 'the themes built into this app'}</span> <span className="tabular-nums">({v.hash})</span>
        {v.checkedAt ? <>, last checked {new Date(v.checkedAt).toLocaleString()}</> : null}.
      </p>
      <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={settings.themeUpdates} onChange={(e) => updateSettings({ themeUpdates: e.target.checked })} />Look for newer themes automatically</label>
      <label className="block text-sm"><span className="mb-1 block font-medium">GitHub access token <span className="font-normal text-muted">(only if the themes repository is private)</span></span>
        <input type="password" autoComplete="off" className="input" value={settings.themesToken} onChange={(e) => updateSettings({ themesToken: e.target.value.trim() })} placeholder="github_pat_…" />
        <span className="text-xs text-muted">Needs read access to the repository's contents. Kept on this device only. From {v.source}.</span></label>
      <div className="flex flex-wrap items-center gap-2">
        <button className="btn" disabled={busy} onClick={() => void check()}><RefreshCw size={15} className={busy ? 'animate-spin' : ''} />Check for newer themes</button>
        {v.origin === 'downloaded' && <button className="btn" onClick={() => { engine.resetToBuiltin(); setMsg('Back to the themes built into this app.'); }}><Undo2 size={15} />Use the built-in themes</button>}
        {msg && <span className="text-sm text-muted" aria-live="polite">{msg}</span>}
      </div>
      <div className="space-y-2 border-t border-line pt-3">
        <h3 className="text-sm font-medium">Theme packs</h3>
        <p className="text-xs text-muted">Extra looks from a GitHub repository. Packs only add looks; they never change what you have. Our own pack (<span className="font-medium text-fg">TurboNZL</span>) is trusted; anyone else's pack is limited to a restricted set of CSS.</p>
        <div className="flex flex-wrap gap-2">
          {OFFICIAL_PACKS.filter((o) => !packs.some((p) => p.repo === o.repo && p.dir === o.dir)).map((o) => (
            <button key={o.dir} className="btn" disabled={packBusy} title={o.description} onClick={() => void addPack(`${o.repo}/${o.dir}`)}><Plus size={15} />{o.label} (ours)</button>))}
        </div>
        <div className="flex flex-wrap gap-2">
          <input className="input min-w-0 flex-1" value={repo} onChange={(e) => setRepo(e.target.value)} placeholder="owner/repo or owner/repo/folder" aria-label="Theme pack repository" />
          <button className="btn" disabled={packBusy || !repo.trim()} onClick={() => void addPack(repo)}><Plus size={15} />Add pack</button>
        </div>
        {packs.map((p) => (
          <div key={p.repo + p.dir} className="flex items-center gap-2 rounded-theme bg-raised/50 px-3 py-1.5 text-sm">
            <span className="min-w-0 flex-1 truncate">{p.repo}/{p.dir} <span className="text-xs text-muted">· {p.styles.length} looks, {p.palettes.length} colours{p.trusted ? ' · trusted' : ''}</span></span>
            <button className="btn btn-ghost !p-1.5" aria-label={`Remove ${p.repo}`} onClick={() => { engine.packs.remove(p.repo); setPackMsg(`Removed ${p.repo}.`); }}><Trash2 size={14} /></button>
          </div>))}
        {packMsg && <p className="text-sm text-muted" aria-live="polite">{packMsg}</p>}
      </div>
    </Section>
  );
}
