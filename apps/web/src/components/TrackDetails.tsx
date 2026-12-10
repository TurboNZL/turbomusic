import type { ReactNode } from 'react';
import { fmtDate } from './SingleCard.tsx';
import { BarChart3, CalendarDays, Clock, Headphones, Pencil, Play, SkipForward, StickyNote, Trophy, Zap } from 'lucide-react';
import { Cover } from './Cover.tsx';
import { useNavigate } from 'react-router-dom';
import { useLibraryLive } from '../lib/derive.ts';
import { useEditor } from '../lib/editor.ts';
import { trackInfo } from '../lib/trackinfo.ts';
import { statsPath } from '../lib/entityStats.ts';
import { Rating } from './Rating.tsx';
import { Modal } from './forms.tsx';
import { canPlay } from '../lib/spotifyPlayer.ts';
import { usePlayer } from '../lib/player.ts';
import { fmtListened } from './TrackHistory.tsx';

/** The small track-info popup: the headline numbers. Everything else (history, votes, charts, editing) is on the track's stats page. */
export function TrackDetails({ id, onClose }: { id: string; onClose: () => void }) {
  const lib = useLibraryLive();
  const edit = useEditor((s) => s.open);
  const nav = useNavigate();
  const t = lib.trackById.get(id);
  if (!t) return null;
  const info = trackInfo(lib, id);
  const tone = { accent: 'bg-accent/15 text-accent', good: 'bg-good/15 text-good', warn: 'bg-warn/15 text-warn', bad: 'bg-bad/15 text-bad', top: 'bg-top/15 text-top' } as const;
  const stat = (label: string, value: string, icon: ReactNode, t: keyof typeof tone) => (
    <div className="flex items-center gap-2.5 rounded-theme border border-line bg-surface px-2.5 py-2">
      <span className={`grid h-8 w-8 shrink-0 place-items-center rounded-full ${tone[t]}`}>{icon}</span>
      <span className="min-w-0"><span className="block text-[10px] uppercase tracking-wider text-muted">{label}</span><span className="block truncate text-sm font-bold tabular-nums">{value}</span></span>
    </div>);
  return (
    <Modal title="Track info" onClose={onClose} footer={<div className="flex w-full flex-wrap gap-2">
      {canPlay(t) && <button className="btn btn-accent" onClick={() => { usePlayer.getState().play(id, [id]); onClose(); }}><Play size={15} />Play</button>}
      <button className="btn" onClick={() => { onClose(); nav(statsPath('track', id)); }}><BarChart3 size={15} />Full stats</button>
      <button className="btn ml-auto" onClick={() => edit({ kind: 'new-note', id: `track:${id}` })}><StickyNote size={15} />Note</button>
      <button className="btn" onClick={() => edit({ kind: 'track', id })}><Pencil size={15} />Edit</button></div>}>
      <div className="relative -mx-1 overflow-hidden rounded-theme border border-line p-3" style={{ background: 'linear-gradient(135deg, hsl(var(--accent) / 0.22), hsl(var(--top) / 0.12) 60%, transparent)' }}>
        <div className="flex items-center gap-3">
          <Cover hash={t.cover} seed={t.albumTitle ?? t.title} className="h-20 w-20 shrink-0 shadow-lg" />
          <div className="min-w-0 flex-1 space-y-1"><div className="truncate text-lg font-bold">{t.title}</div><div className="truncate text-sm text-muted">{t.artistName}{t.albumTitle && ` · ${t.albumTitle}`}</div><Rating track={t} size="md" /></div>
        </div>
      </div>
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
        {stat('Elo', Math.round(t.elo).toString(), <Zap size={15} />, 'top')}{stat('Plays', String(info.plays), <Headphones size={15} />, 'accent')}{stat('Skips', String(info.skips), <SkipForward size={15} />, info.skips ? 'warn' : 'good')}
        {stat('Won / lost', `${info.wins} / ${info.losses}`, <Trophy size={15} />, 'good')}{stat('Listened', fmtListened(info.secondsListened), <Clock size={15} />, 'accent')}{stat(t.albumId ? 'First released' : 'Released', t.releaseDate ? fmtDate(t.releaseDate) : '—', <CalendarDays size={15} />, 'top')}
      </div>
      <div className="text-xs text-muted">{info.lastPlayed ? `Last played ${new Date(info.lastPlayed).toLocaleString()}` : 'Never played here'}</div>
    </Modal>
  );
}
