import { useLibrary } from '../lib/derive.ts';
import { updateProfile } from '../lib/profile.ts';

const MODELS = [
  { id: 'preference', label: 'Preference fit (new)', text: 'Every vote you ever cast is weighed together. The order you voted in does not matter, an old “this beats that” keeps its weight, contradictions are settled by the evidence, and a song with few votes stays near the middle until its votes say otherwise. Thumbs add a small bonus behind the scenes. Ratings follow a bell curve with your best song as the 10.' },
  { id: 'elo', label: 'Classic Elo', text: 'Votes are replayed one at a time, each moving the two songs a little. Simple and familiar, but the top of the list moves with every vote and an old vote fades as new ones stack on it. Ratings are stretched between your worst (0) and best (10) song.' },
] as const;

/** Settings > Library: which maths turns your votes into ratings. Saved with the library, so it holds on every device. */
export function RatingModelCard() {
  const lib = useLibrary();
  const now = lib.profile?.settings?.ratingModel === 'elo' ? 'elo' : 'preference';
  return (
    <div className="space-y-3 text-sm">
      <p className="text-muted">Your votes are never changed, only how they become ratings. You can switch back and forth: nothing is lost.</p>
      {MODELS.map((m) => (
        <label key={m.id} className="flex items-start gap-2">
          <input type="radio" name="rating-model" className="mt-0.5" checked={now === m.id} onChange={() => updateProfile(lib, (p) => ({ ...p, settings: { ...p.settings, ratingModel: m.id } }))} />
          <span><b>{m.label}</b><br /><span className="text-muted">{m.text}</span></span>
        </label>))}
    </div>
  );
}

/**
 * "Stretched rating": a second way of reading the same ratings. The top few percent of your compared songs read 10 and the rest are scaled
 * up with them (see `bend` in lib/library.ts). Saved with the library; off by default; the ordinary rating comes back when it is off.
 */
export function StretchedRatingCard() {
  const lib = useLibrary(true);
  const on = lib.profile?.settings?.ratingView === 'stretched';
  const top = typeof lib.profile?.settings?.stretchTop === 'number' ? lib.profile.settings.stretchTop : 5;
  const save = (patch: Record<string, unknown>) => updateProfile(lib, (p) => ({ ...p, settings: { ...p.settings, ...patch } }));
  return (
    <div className="space-y-3 text-sm">
      <p className="text-muted">The ordinary rating keeps one 10 and lets the rest follow your votes, which can leave favourites in the eights. The <b>stretched rating</b> is a curve on top of it: everything is scaled up so the lowest song you called a 10/10 in Rank › “Is it a 10?” reads exactly 10 (until you have called any, the best few percent do). Your votes and the ordinary rating are not changed; turn this off and they are back.</p>
      <label className="flex items-center gap-2"><input type="checkbox" checked={on} onChange={(e) => save({ ratingView: e.target.checked ? 'stretched' : 'standard' })} />Show the stretched rating everywhere</label>
      <label className={`flex flex-wrap items-center gap-x-3 gap-y-1 ${on ? '' : 'opacity-50'}`}>
        <span className="min-w-0">Before any calls: top songs that read 10</span>
        <input type="range" min={1} max={20} step={1} disabled={!on} value={top} onChange={(e) => save({ stretchTop: Number(e.target.value) })} className="w-48 max-w-full" />
        <span className="tabular-nums">{top}%</span>
      </label>
    </div>
  );
}
