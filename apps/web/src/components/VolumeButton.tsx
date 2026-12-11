import { useRef, useState } from 'react';
import { Volume1, Volume2, VolumeX } from 'lucide-react';
import { usePlayer } from '../lib/player.ts';
import { cn } from '../lib/cn.ts';

/** the level to go back to when a muted button is pressed again (kept for the session) */
let before = 0.7;
/** how far a finger slides, in px, to go from silent to full */
const SWIPE = 112;

/**
 * A volume control for when the player bar is hidden: it sets the same volume as the bar's slider (previews, Rank, other sounds).
 * A mouse resting on it opens a slider to its left, and a press mutes and unmutes. On a touch screen a tap mutes too, and a finger
 * that slides sideways from the button turns it into that slider for as long as it is held.
 */
export function VolumeButton() {
  const volume = usePlayer((s) => s.volume), setVolume = usePlayer((s) => s.setVolume);
  const [hover, setHover] = useState(false);
  const [drag, setDrag] = useState(false);
  const touch = useRef<{ x: number; v: number; moved: boolean } | null>(null);
  const Icon = volume === 0 ? VolumeX : volume < 0.5 ? Volume1 : Volume2;
  const mute = () => { if (volume > 0) { before = volume; setVolume(0); } else setVolume(before || 0.7); };
  const open = hover || drag;
  return (
    <div className="bt-vol relative flex items-center" data-open={open || undefined}
      onPointerEnter={(e) => { if (e.pointerType === 'mouse') setHover(true); }}
      onPointerLeave={(e) => { if (e.pointerType === 'mouse') setHover(false); }}
      onFocus={() => setHover(true)} onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node)) setHover(false); }}>
      <div className={cn('bt-vol-track absolute right-full top-1/2 z-20 flex -translate-y-1/2 items-center overflow-hidden rounded-full bg-raised transition-[width,opacity] duration-200 ease-out', open ? 'w-32 opacity-100' : 'pointer-events-none w-0 opacity-0')}>
        <input type="range" aria-label="Volume" tabIndex={open ? 0 : -1} className="bt-range bt-hit mx-3 w-[6.5rem] shrink-0" style={{ '--p': `${volume * 100}%` } as React.CSSProperties} min={0} max={1} step={0.01} value={volume} onChange={(e) => setVolume(Number(e.target.value))} />
      </div>
      <button type="button" className={cn('btn btn-ghost touch-none !p-2', volume === 0 && 'text-muted')} aria-label={volume === 0 ? 'Unmute' : 'Mute'} title={`Volume ${Math.round(volume * 100)}%`}
        onPointerDown={(e) => { if (e.pointerType === 'mouse') return; touch.current = { x: e.clientX, v: volume, moved: false }; e.currentTarget.setPointerCapture(e.pointerId); }}
        onPointerMove={(e) => {
          const t = touch.current; if (!t) return;
          const dx = e.clientX - t.x;
          if (!t.moved && Math.abs(dx) < 8) return;
          t.moved = true; setDrag(true);
          setVolume(Math.max(0, Math.min(1, t.v + dx / SWIPE)));
        }}
        onPointerUp={() => { const t = touch.current; touch.current = null; setDrag(false); if (t && !t.moved) mute(); }}
        onPointerCancel={() => { touch.current = null; setDrag(false); }}
        // a touch is handled on pointer up (a slide must not also mute); a mouse or the keyboard mutes here
        onClick={(e) => { const type = (e.nativeEvent as PointerEvent).pointerType; if (type === 'touch' || type === 'pen') return; mute(); }}>
        <Icon size={18} /></button>
    </div>);
}
