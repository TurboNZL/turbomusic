import { useEffect, useMemo, useRef, useState } from 'react';
import { useLibraryLive, type Track } from '../lib/derive.ts';
import { buildListens } from '../lib/listens.ts';
import { heardTrackIds, onlyHeard } from '../lib/heard.ts';
import { useStore } from '../lib/store.ts';
import { loveQueue, makeQuestion, votesFor, type Question } from '../lib/questions.ts';
import { RankBoard } from './RankBoard.tsx';

export type QuestionMode = 'triple' | 'quad' | 'odd' | 'love';
const idsOf = (q: Question | null | undefined): string[] => (!q ? [] : q.kind === 'triple' || q.kind === 'quad' || q.kind === 'odd' ? q.ids : q.kind === 'love' ? [q.id] : []);
const needs = (k: QuestionMode) => (k === 'love' ? 1 : k === 'quad' ? 4 : 3);
/** The questions per mode, this one and the ones after it: leaving the page and coming back shows the same one. */
const kept = new Map<QuestionMode, Question[]>();

/** Best of three, best of four, odd one out and gut check: a line of questions (lib/questions.ts) on the board every mode shares. */
export function QuestionRank({ kind }: { kind: string }) {
  const mode = kind as QuestionMode;
  const lib = useLibraryLive();
  const put = useStore((s) => s.put);
  const removeRow = useStore((s) => s.remove);
  const pool = useMemo(() => onlyHeard(lib.tracks.filter((t) => t.file && !t.versionOf), heardTrackIds(buildListens(lib))).pool.map((t) => ({ id: t.id, elo: t.elo, comparisons: t.comparisons, rating: t.rating })), [lib]);
  const [line, setLine] = useState<Question[]>(() => kept.get(mode) ?? []);
  useEffect(() => { kept.set(mode, line); }, [line, mode]);
  /** `qs` with songs that are still there, topped up to this question and the next ones */
  const fill = (qs: Question[], done?: Question): Question[] => {
    const out = qs.filter((q) => q.kind === mode && idsOf(q).every((id) => pool.some((t) => t.id === id)));
    if (mode === 'love') return [...out, ...loveQueue(pool, [...out, ...(done ? [done] : [])].flatMap(idsOf), 3 - out.length)];
    for (let tries = 0; out.length < 2 && tries < 8; tries++) {
      const q = makeQuestion(pool, mode);
      // a question of another kind means there are too few songs for this one; the same songs twice running teach nothing
      const before = out[0] ?? done;
      if (q?.kind === mode && !(before && idsOf(before).every((id) => idsOf(q).includes(id)) && tries < 6)) out.push(q);
    }
    return out;
  };
  useEffect(() => { if (line.length < 2 && pool.length >= needs(mode)) setLine((l) => fill(l)); }, [line.length, pool]); // eslint-disable-line react-hooks/exhaustive-deps
  const last = useRef<{ votes: string[]; q: Question } | null>(null);
  const T = (ids: string[]) => ids.map((id) => lib.trackById.get(id)).filter((t): t is Track => !!t);
  const q = line[0];
  const tracks = T(idsOf(q));
  if (pool.length < needs(mode)) return <p className="text-sm text-muted">This needs at least {needs(mode)} songs with audio that you have played.</p>;
  if (!q || !tracks.length) return null;
  const next = () => setLine((l) => fill(l.slice(1), l[0]));
  const save = (a: string) => { last.current = { q, votes: votesFor(q, a).map((v) => put('votes', v)) }; };
  return <RankBoard items={tracks.map((t) => ({ id: t.id, track: t }))} ahead={T(line.slice(1).flatMap(idsOf))} behind={mode === 'love' ? T(line.slice(1).flatMap(idsOf)) : []}
    ask={mode === 'odd' ? 'cut' : mode === 'love' ? { yes: 'Love', no: 'Meh' } : 'pick'}
    onAnswer={(id, yes) => { const t = lib.trackById.get(id)?.title; save(mode === 'love' ? (yes ? 'yes' : 'no') : id); return mode === 'odd' ? `Cut ${t}` : mode === 'love' ? `${yes ? 'Love' : 'Meh'}: ${t}` : `Voted for ${t}`; }}
    onNext={next} onSkip={next}
    onUndo={() => { const l = last.current; if (!l) return false; last.current = null; for (const id of l.votes) removeRow('votes', id); setLine((x) => [l.q, ...x]); return true; }} />;
}
