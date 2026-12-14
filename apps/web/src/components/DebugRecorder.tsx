import { useState } from 'react';
import { useStore } from '../lib/store.ts';
import * as rec from '../lib/feedback/debugRec.ts';
import { usePlugins } from '../plugins/registry.ts';
import { isOn } from '../plugins/pluginsPure.ts';

/** Small chip (shown while the feedback toolbar is on): Record, reproduce the problem, Stop & send. */
export function DebugRecorder() {
  const s = useStore((st) => st.settings);
  const [on, setOn] = useState(false);
  const [msg, setMsg] = useState('');
  const pluginOn = usePlugins((p) => isOn(p.saved, 'feedback', true));
  if (!s.feedbackOn || !pluginOn) return null;
  const toggle = async () => {
    if (!on) { rec.start(); setOn(true); setMsg(''); return; }
    rec.stop(); setOn(false); setMsg('Sending…');
    try { const dir = await rec.send({ repo: s.feedbackRepo, token: s.feedbackToken }, ''); setMsg(`Sent: ${dir}`); }
    catch (e) { setMsg(`Not sent: ${(e as Error).message}`); }
    setTimeout(() => setMsg(''), 6000);
  };
  return (
    <div className="fixed left-2 top-2 z-[60] flex items-center gap-2 text-xs" data-debug-rec>
      <button className="btn !px-2 !py-1" onClick={toggle} aria-pressed={on}>{on ? '■ Stop and send' : '● Record'}</button>
      {msg && <span className="rounded bg-black/70 px-2 py-1 text-white">{msg}</span>}
    </div>
  );
}
