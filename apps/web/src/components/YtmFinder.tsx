import { useEffect, useRef, useState } from 'react';
import { ExternalLink, Loader2, Search } from 'lucide-react';
import { Field } from './forms.tsx';
import { CandidateArt } from './CandidateArt.tsx';
import { api, useStore } from '../lib/store.ts';
import { cacheMatches, cachedMatches, forgetMatches } from '../lib/matchCache.ts';
import type { MatchCandidate } from '../lib/api.ts';

const isLink = (v: string) => /^https?:\/\/\S+$/i.test(v.trim());

/**
 * The one YouTube Music box the import flow uses: type words to search or paste a link. It searches by itself for `title`/`artist` when it
 * opens (answers are cached), lists the results with their art, and calls `onPick(link)` for a result or a pasted link.
 */
export function YtmFinder({ cacheId, title, artist, trackCount, pickLabel = 'Use', onPick, label = 'Search YouTube Music, or paste a link', hint }: {
  cacheId: string; title: string; artist: string; trackCount: number; pickLabel?: string; onPick: (url: string) => void; label?: string; hint?: string;
}) {
  const configured = useStore((s) => !!s.settings.token);
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hits, setHits] = useState<MatchCandidate[] | null>(null);
  const running = useRef(false);

  async function search(words = '', fresh = false) {
    if (running.current) return;
    running.current = true; setError(null);
    if (!words && !fresh) { const hit = cachedMatches(cacheId); if (hit) { setHits(hit); running.current = false; return; } }
    if (!words && fresh) forgetMatches(cacheId);
    setBusy(true); setHits(null);
    try {
      const { results } = await api().matchAlbums([{ id: cacheId, title: words || title, artist: words ? '' : artist, trackCount: words ? 0 : trackCount }]);
      const r = results[0];
      if (r?.error) setError(r.error);
      if (!words && r && !r.error && r.candidates.length) cacheMatches(cacheId, r.candidates);
      setHits(r?.candidates ?? []);
    } catch (e) { setError((e as Error).message === 'Failed to fetch' ? 'Cannot reach the server.' : (e as Error).message); }
    finally { setBusy(false); running.current = false; }
  }
  const go = () => { const v = text.trim(); if (isLink(v)) onPick(v); else void search(v, !v); };
  useEffect(() => { if (configured) void search(); }, []); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <div className="space-y-3">
      <Field label={label} hint={hint}>
        <div className="flex gap-2"><input className="input" placeholder={`${artist} ${title}  ·  or  https://music.youtube.com/playlist?list=…`} value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && !busy && go()} />
          <button className="btn btn-accent shrink-0" disabled={busy || (!configured && !isLink(text))} title={text.trim() ? (isLink(text) ? 'Use this link' : 'Search YouTube Music for what you typed') : 'Search again'} onClick={go}>{busy ? <Loader2 size={15} className="animate-spin" /> : <Search size={15} />}{isLink(text) ? 'Use link' : 'Search'}</button></div></Field>
      {!configured && <div className="rounded-theme bg-warn/15 p-3 text-sm text-warn">Searching runs on your server (it needs yt-dlp). Connect one in Settings, or paste a link.</div>}
      {busy && <div className="flex items-center gap-2 text-sm text-muted"><Loader2 size={15} className="animate-spin" />Searching YouTube Music…</div>}
      {error && <p className="text-sm text-bad" role="alert">{error}</p>}
      {hits && !hits.length && !error && <div className="rounded-theme bg-warn/15 p-3 text-sm text-warn">Nothing found. Try other words, or paste its link.</div>}
      {hits && hits.length > 0 && <div className="space-y-1.5" aria-label="Search results">{hits.map((x) => (
        <div key={x.url} className="card flex items-center gap-2 px-3 py-2 text-sm">
          <button className="flex min-w-0 flex-1 items-center gap-3 text-left" onClick={() => onPick(x.url)}>
            {x.thumbnail || x.coverHash ? <CandidateArt c={x} className="h-12 w-12 shrink-0 rounded-theme bg-raised object-cover" /> : <span className="h-12 w-12 shrink-0 rounded-theme bg-raised" aria-hidden />}
            <span className="min-w-0 flex-1"><span className="block truncate font-medium">{x.title || 'Album'}{x.edition && <span className="chip ml-2 !text-[10px]">{x.edition}</span>}</span>
              <span className="block truncate text-xs text-muted">{[x.owner, x.channel && x.channel !== x.owner ? x.channel : '', x.count ? `${x.count} tracks` : ''].filter(Boolean).join(' · ')} · {Math.round(Math.min(1, x.score) * 100)}% match</span></span>
            <span className="btn btn-accent !py-1 text-xs">{pickLabel}</span>
          </button>
          <a className="p-1 text-muted hover:text-fg" href={x.url} target="_blank" rel="noreferrer" aria-label="Open on YouTube Music"><ExternalLink size={14} /></a>
        </div>))}</div>}
    </div>
  );
}
