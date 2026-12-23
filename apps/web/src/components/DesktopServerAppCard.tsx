import { useEffect, useRef, useState } from 'react';
import { Loader2 } from 'lucide-react';
import { desktop } from '../lib/settings.ts';
import { isNewer } from '../lib/versions.ts';

type Info = Awaited<ReturnType<NonNullable<NonNullable<ReturnType<typeof desktop>>['serverApp']>['info']>>;
type State = Awaited<ReturnType<NonNullable<NonNullable<ReturnType<typeof desktop>>['serverApp']>['state']>>;

/**
 * Settings > This app > Desktop app: TurboMusic Server as a second app on this computer. This app downloads it from the release, installs it
 * (the system asks for the password), starts, stops and updates it, like the Android app does with its server apk; the desktop app itself is
 * then only a client and connects to it by itself.
 */
export function DesktopServerAppCard() {
  const api = desktop()?.serverApp;
  const [info, setInfo] = useState<Info | null>(null);
  const [state, setState] = useState<State>({ phase: 'idle' });
  const [note, setNote] = useState<string | null>(null);
  const [acting, setActing] = useState<'start' | 'stop' | 'restart' | null>(null);
  const looked = useRef(false);
  const refresh = () => { void api?.info().then(setInfo); };
  useEffect(() => {
    if (!api) return;
    refresh(); void api.state().then(setState);
    const off = api.onState((s) => { setState(s); if (s.phase === 'done' || s.phase === 'idle') window.setTimeout(refresh, 800); });
    const t = window.setInterval(refresh, 4000);
    if (!looked.current) { looked.current = true; void api.check().then(setInfo); }
    return () => { off(); window.clearInterval(t); };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  if (!api || !info) return null;
  if (!info.supported) return <div className="rounded-theme border border-line p-3 text-sm"><div className="font-medium">TurboMusic Server</div><p className="text-muted">There is no server package for this system. Run the server on another computer (or a Raspberry Pi) and connect to it under Server.</p></div>;

  const installed = !!info.installed || info.running;
  // for a .deb the service's own state is the truth; a server that answers while the service is stopped is another one
  const svcStopped = info.canControl && !!info.service && info.service !== 'active' && info.service !== 'activating';
  const running = svcStopped ? false : info.running;
  const stray = svcStopped && info.running;
  const update = !!info.installed && !!info.latest && isNewer(info.latest, info.installed);
  const busy = state.phase === 'checking' || state.phase === 'downloading' || state.phase === 'installing';
  const control = async (a: 'start' | 'stop' | 'restart') => { setActing(a); setNote(null); const r = await api.control(a); if (!r.ok) setNote(r.message); setActing(null); window.setTimeout(refresh, 1200); };
  const what = update ? `Update to ${info.latest}` : 'Get the server app';
  return (
    <div className="space-y-2 rounded-theme border border-line p-3 text-sm">
      <div className="font-medium">TurboMusic Server</div>
      <p className="text-muted">The server is its own small app, so this window stays a plain client. Install it here and this app connects to it by itself (no address or token to type); your phones and other computers on the same Wi-Fi can use it too.</p>
      <div className="flex flex-wrap items-center gap-2">
        <span className={running ? 'chip !text-good' : 'chip !text-warn'}>{running ? 'Running' : info.service === 'failed' ? 'Failed' : installed ? 'Stopped' : 'Not installed'}</span>
        {info.installed && <span className="text-xs text-muted">server app {info.installed}{info.latest && !update ? ' (up to date)' : ''}</span>}
        {info.canControl && (running
          ? <><button className="btn" disabled={acting !== null} onClick={() => void control('stop')}>{acting === 'stop' ? 'Waiting…' : 'Stop'}</button><button className="btn btn-ghost" disabled={acting !== null} onClick={() => void control('restart')}>{acting === 'restart' ? 'Waiting…' : 'Restart'}</button></>
          : installed && <button className="btn btn-accent" disabled={acting !== null} onClick={() => void control('start')}>{acting === 'start' ? 'Waiting…' : 'Start'}</button>)}
      </div>
      {(!installed || update) && (state.phase === 'ready'
        ? <div className="space-y-1"><button className="btn btn-accent" onClick={() => void api.install()}>{update ? 'Install the update' : 'Install'} TurboMusic Server {state.version}</button>
          <p className="text-xs text-muted">{info.kind === 'deb' ? 'Your system asks for your password.' : info.kind === 'exe' ? 'The installer opens and asks for permission.' : 'The file is copied to your Applications folder.'}</p></div>
        : <button className="btn btn-accent" disabled={busy} onClick={() => void api.fetch()}>{busy ? <Loader2 size={15} className="animate-spin" /> : null}{state.phase === 'downloading' ? `Downloading… ${state.percent ?? 0}%` : state.phase === 'checking' ? 'Looking for it…' : state.phase === 'installing' ? (state.message ?? 'Installing…') : what}</button>)}
      {state.phase === 'installing' && <p className="text-xs text-muted">{state.message}</p>}
      {state.phase === 'done' && <p className="text-good">{state.message}</p>}
      {state.phase === 'error' && <div role="alert" className="space-y-1 rounded-theme bg-bad/15 p-3 text-bad"><p>{state.message}</p>{state.command && <code className="block select-all break-all rounded-theme bg-raised px-2 py-1 text-fg">{state.command}</code>}</div>}
      {note && <div role="alert" className="rounded-theme bg-bad/15 p-3 text-bad">{note}</div>}
      {stray && <p className="text-xs text-warn">The service is stopped, but another TurboMusic server still answers on this computer, so this app stays connected to that one.</p>}
      {info.installed && running && <p className="text-xs text-muted">The service keeps running in the background and starts with the computer. Stopping it here stops it until you start it again or restart the computer.</p>}
    </div>
  );
}
