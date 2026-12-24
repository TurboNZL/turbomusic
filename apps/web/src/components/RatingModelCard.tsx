import { useNavigate } from 'react-router-dom';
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
 * "Stretched rating": a second way of reading the same ratings. The lowest-rated song called a 10/10 in Rank > "Is it a 10?" reads exactly 10 and the
 * rest are scaled up with it (see `bend` in lib/library.ts). It means nothing before a song has been called a 10, so it cannot be switched on until then.
 */
export function StretchedRatingCard() {
  const lib = useLibrary(true);
  const navigate = useNavigate();
  const on = lib.profile?.settings?.ratingView === 'stretched';
  const tens = Object.entries((lib.profile?.settings?.tenCalls ?? {}) as Record<string, boolean>).filter(([id, v]) => v && (lib.trackById.get(id)?.comparisons ?? 0) > 0).length;
  const save = (patch: Record<string, unknown>) => updateProfile(lib, (p) => ({ ...p, settings: { ...p.settings, ...patch } }));
  const play = () => { try { localStorage.setItem('turbomusic.rankMode', 'tens'); } catch { /* private mode */ } navigate('/vote'); };
  return (
    <div className="space-y-3 text-sm">
      <p className="text-muted">The ordinary rating keeps one 10 and lets the rest follow your votes, which can leave favourites in the eights. The <b>stretched rating</b> scales everything up so that the lowest song you called a 10/10 reads exactly 10. Your votes and the ordinary rating are not changed; turn this off and they are back.</p>
      <label className={`flex items-center gap-2 ${tens || on ? '' : 'opacity-50'}`}><input type="checkbox" checked={on} disabled={!tens && !on} onChange={(e) => save({ ratingView: e.target.checked ? 'stretched' : 'standard' })} />Show the stretched rating everywhere</label>
      {tens
        ? <p className="text-muted">Set by {tens === 1 ? 'the one song' : `the ${tens} songs`} you called a 10. <button type="button" className="text-accent underline" onClick={play}>Call more</button></p>
        : <p>First vote in <button type="button" className="font-medium text-accent underline" onClick={play}>Is it a 10?</button> and call at least one song a 10{on ? ': until then the ratings are the ordinary ones' : ''}.</p>}
    </div>
  );
}
