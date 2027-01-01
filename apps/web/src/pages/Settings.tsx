import { getLibrary } from '../lib/derive.ts';
import { speedTest, type SpeedLine } from '../lib/speedTest.ts';
import { Select } from '../components/Select.tsx';
import { haptic } from '../lib/haptics.ts';
import { EqualizerCard } from '../components/EqualizerCard.tsx';
import { CrossfadeCard } from '../components/CrossfadeCard.tsx';
import { guessDeviceName } from '../lib/connect.ts';
import { desktop } from '../lib/settings.ts';
import { useEffect, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { RefreshCw } from 'lucide-react';
import { useEditor } from '../lib/editor.ts';
import { Api, type ServerStatus } from '../lib/api.ts';
import { api, useStore } from '../lib/store.ts';
import { cn, fmtBytes } from '../lib/cn.ts';
import { cacheBytes, removeAudio } from '../lib/files.ts';
import { AliasesManager, DefaultImages, PlaybackRules, ReleaseNamesManager, Vocabulary } from '../components/SettingsExtras.tsx';
import { AppearanceLayout } from '../components/AppearanceCard.tsx';
import { Section } from '../components/Section.tsx';
import { ServerAppCard } from '../components/ServerAppCard.tsx';
import { CarPlayerCard } from '../components/CarPlayerCard.tsx';
import { DesktopServerAppCard } from '../components/DesktopServerAppCard.tsx';
import { SpotifyCard } from '../components/SpotifyCard.tsx';
import { CheckRatingsCard } from '../components/CheckRatingsCard.tsx';
import { BackupCard } from '../components/BackupCard.tsx';
import { MenuDefaultsCard } from '../components/MenuDefaultsCard.tsx';
import { RatingModelCard, StretchedRatingCard } from '../components/RatingModelCard.tsx';
import { RecapDismissals } from '../components/RecapDismissals.tsx';
import { LibraryFilesCard } from '../components/LibraryFilesCard.tsx';
import { WidgetCard } from '../components/WidgetCard.tsx';
import { UiScaleCard, WindowButtonsSetting, NowPlayingSettings, RankSettings } from '../components/ViewSettings.tsx';
import { NavOrderCard } from '../components/NavOrderCard.tsx';
import { GuidesTab } from '../components/GuidesTab.tsx';
import { ServerUpdateCard } from '../components/ServerUpdate.tsx';
import { replayOnboarding } from '../components/Onboarding.tsx';
import { RelayCard } from '../components/RelayCard.tsx';
import { isEmbedded } from '../plugins/embed.ts';
import { PluginsTab } from '../components/PluginsTab.tsx';
import { ConnectionTokens, PairDevice, ServerHealthCard } from '../components/ServerHealthCard.tsx';
import { AppUpdatesCard, DiscordCard, GraphicsLine, MigrateCard } from '../components/AppSettings.tsx';


export function SettingsPage() {
  const { settings, updateSettings, sync, syncNow } = useStore();
  const [url, setUrl] = useState(settings.serverUrl);
  const [token, setToken] = useState(settings.token);
  const [cfId, setCfId] = useState(settings.cfAccessId);
  const [cfSecret, setCfSecret] = useState(settings.cfAccessSecret);
  const [status, setStatus] = useState<ServerStatus | string | null>(null);
  const [usage, setUsage] = useState<{ usage: number; quota: number } | null>(null);
  const [acq, setAcq] = useState<string | null>(null);
  const [speed, setSpeed] = useState<SpeedLine[] | 'running' | null>(null);

  useEffect(() => { void navigator.storage?.estimate?.().then((e) => setUsage({ usage: e.usage ?? 0, quota: e.quota ?? 0 })); }, []);

  async function test() {
    setStatus('Checking…');
    const a = new Api({ serverUrl: url, token, cfAccessId: cfId, cfAccessSecret: cfSecret });
    try { await a.health(); setStatus(await a.status()); }
    catch (e) {
      const m = (e as Error).message;
      setStatus(m === 'Wrong token' ? 'Server found, but the token is wrong.'
        : /^(401|403)$|Server said 40[13]/.test(m) ? 'Cloudflare Access turned the request away: check the service token (and that the Access policy action is Service Auth).'
        : `Cannot reach the server.${cfId ? ' With Cloudflare Access in front, also check the service token and the CORS setting described below.' : ''}`);
    }
  }
  async function runSpeed() {
    setSpeed('running');
    const lib = getLibrary();
    const withFile = lib.tracks.find((t) => t.file);
    const withCover = lib.albums.find((a) => a.cover);
    setSpeed(await speedTest(new Api({ serverUrl: url, token, cfAccessId: cfId, cfAccessSecret: cfSecret }), { audio: withFile?.file ?? undefined, cover: withCover?.cover ?? undefined }));
  }
  // the Access token is kept as soon as a field is left: it is often typed only to make a pairing code, and was gone the next time
  const keepAccess = () => { const next = { cfAccessId: cfId.trim(), cfAccessSecret: cfSecret.trim() }; if (next.cfAccessId !== settings.cfAccessId || next.cfAccessSecret !== settings.cfAccessSecret) updateSettings(next); };
  const save = () => { updateSettings({ serverUrl: url.trim(), token: token.trim(), cfAccessId: cfId.trim(), cfAccessSecret: cfSecret.trim() }); };

  const limitBytes = settings.storageLimitMb * 1024 * 1024;
  const audioCache = useStore((s) => s.audioCache);
  const audioBytes = cacheBytes(audioCache);
  const [params, setParams] = useSearchParams();
  const tabs = [{ id: 'look', label: 'Appearance' }, { id: 'server', label: 'Server' }, { id: 'library', label: 'Library' }, { id: 'data', label: 'Data' }, { id: 'playback', label: 'Playback & storage' }, { id: 'spotify', label: 'Spotify' }, { id: 'plugins', label: 'Plugins' }, { id: 'guides', label: 'Guides' }, { id: 'app', label: 'This app' }];
  const tab = tabs.some((t) => t.id === params.get('tab')) ? params.get('tab')! : 'look';

  return (
    <div className="mx-auto max-w-5xl space-y-5">
      <h1 className="text-2xl font-bold">Settings</h1>
      <div role="tablist" aria-label="Settings sections" className="flex flex-wrap gap-x-1 border-b border-line pb-px">
        {tabs.map((t) => (
          <button key={t.id} role="tab" aria-selected={tab === t.id} data-selected={tab === t.id || undefined} onClick={() => setParams({ tab: t.id }, { replace: true })}
            className={cn('-mb-px shrink-0 whitespace-nowrap border-b-2 px-4 py-2 text-sm font-medium transition-colors', tab === t.id ? 'border-accent text-fg' : 'border-transparent text-muted hover:text-fg')}>{t.label}</button>))}
      </div>

      {tab === 'look' && <>
      <AppearanceLayout />
      <Section title="Pages: order and phone tabs"><NavOrderCard /></Section>

      <Section title="Interface size"><UiScaleCard /></Section>
      {desktop()?.customFrame && <Section title="Window"><WindowButtonsSetting /></Section>}

      </>}

      {tab === 'server' && <>
      <ServerUpdateCard />

      <Section title="Server">
        <p className="text-sm text-muted">Optional. Everything works offline; with a server this device syncs your library, votes and audio. Leave the URL empty if this app is served by the server itself.</p>
        <label className="block space-y-1 text-sm">URL<input className="input" placeholder="http://raspberrypi.local:47813" value={url} onChange={(e) => setUrl(e.target.value)} /></label>
        <label className="block space-y-1 text-sm">Token<input className="input font-mono" type="password" placeholder="contents of <data dir>/token" value={token} onChange={(e) => setToken(e.target.value)} /></label>
        <details className="rounded-theme border border-line p-3 text-sm" open={!!(cfId || cfSecret)}>
          <summary className="cursor-pointer">Cloudflare Access service token{cfId && cfSecret ? ' (set)' : ''}</summary>
          <div className="mt-3 space-y-2">
            <p className="text-xs text-muted">Only if the server is behind Cloudflare Access with a Service Auth policy. Create a service token in Zero Trust (Access › Service credentials), add it to the policy, and paste the two halves here; they are kept on this device as soon as you leave a box. They are sent as <code>CF-Access-Client-Id</code> and <code>CF-Access-Client-Secret</code> on every request. This is separate from the access token above, which TurboMusic itself checks.</p>
            <label className="block space-y-1">Client ID<input className="input font-mono" autoComplete="off" placeholder="xxxxxxxx.access" value={cfId} onChange={(e) => setCfId(e.target.value)} onBlur={keepAccess} /></label>
            <label className="block space-y-1">Client secret<input className="input font-mono" type="password" autoComplete="new-password" value={cfSecret} onChange={(e) => setCfSecret(e.target.value)} onBlur={keepAccess} /></label>
            <p className="text-xs text-muted">From the web client on the server&apos;s own address nothing else is needed. From another origin (the Android or desktop app) the browser first sends a preflight request that Access must let through: in the Access application&apos;s CORS settings turn on <em>Bypass options requests to origin</em>, and turn the <em>binding cookie</em> off. Live audio from Soloist (beaming) and file downloads cannot carry the headers.</p>
          </div>
        </details>
        <div className="flex flex-wrap items-center gap-2"><button className="btn" onClick={test}>Test connection</button><button className="btn" onClick={() => void runSpeed()} disabled={speed === 'running' || !url.trim() && !token.trim()} title="Times the server, the start of a song and a cover, and tells whether Cloudflare Access accepts the token">Speed test</button><button className="btn btn-accent" onClick={save}>Save &amp; sync</button>
        {speed && <div className="rounded-theme border border-line p-3 text-sm" role="status" aria-live="polite">
          {speed === 'running' ? 'Measuring…' : <ul className="space-y-1">{speed.map((l) => <li key={l.label} className="flex flex-wrap items-baseline gap-x-3"><span className="w-64 shrink-0">{l.label}</span><b className="w-20 shrink-0 tabular-nums">{l.ms === null ? '—' : `${l.ms} ms`}</b><span className="text-xs text-muted">{l.note}</span></li>)}</ul>}
        </div>}
          <button className="btn btn-ghost" onClick={() => void syncNow()} disabled={sync.state === 'syncing'}><RefreshCw size={15} className={cn(sync.state === 'syncing' && 'animate-spin')} />Sync now</button></div>
        <ConnectionTokens />
        <PairDevice draft={{ token, cfAccessId: cfId, cfAccessSecret: cfSecret }} />
        {status && <div className="rounded-theme bg-raised p-3 text-sm">{typeof status === 'string' ? status : <>Connected · {status.files.count} files ({fmtBytes(status.files.bytes)}) · cursor {status.cursor}
          {status.tools && <div className={status.tools.ytdlp && status.tools.ffmpeg ? 'text-good' : 'text-warn'}>yt-dlp: {status.tools.ytdlp ?? 'NOT FOUND'} · ffmpeg: {status.tools.ffmpeg ?? 'NOT FOUND'} · cookies: {status.tools.cookies ? 'set' : 'not set'}{!(status.tools.ytdlp && status.tools.ffmpeg) && ' — YouTube import and downloads will not work until both are installed on the server.'}</div>}</>}</div>}
        <div className="text-xs text-muted">Status: {sync.state}{sync.error && ` — ${sync.error}`} · {sync.pending} changes waiting · last sync {sync.lastSync ? new Date(sync.lastSync).toLocaleTimeString() : 'never'}</div>
      </Section>

      <ServerHealthCard />


      <Section title="Now playing widget (OBS, second screen)"><WidgetCard /></Section>

      </>}

      {tab === 'library' && <>
      <Section title="From the vault"><label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5 shrink-0" checked={settings.hideVault} onChange={(e) => updateSettings({ hideVault: e.target.checked })} /><span>Leave vault albums, singles and songs out of the Albums, Singles and Tracks lists <span className="text-muted">(the Hidden switch on each list still shows them; artist pages keep their own “From the vault” section)</span></span></label></Section>
      <Section title="How votes become ratings"><RatingModelCard /></Section>
      <Section title="Stretched rating"><StretchedRatingCard /></Section>
      <Section title="Recap announcements on Home"><RecapDismissals /></Section>
      <Section title="Genres and roles"><Vocabulary /></Section>

      <Section title="Release names"><ReleaseNamesManager /></Section>

      <Section title="Artist aliases"><AliasesManager /></Section>


      <Section title="Default images"><p className="text-sm text-muted">Shown for albums and artists that have no image of their own. Synced with your library.</p><DefaultImages /></Section>
      </>}

      {tab === 'data' && <>
      <Section title="Backup and library files">
        <p className="mb-3 text-sm text-muted">Everything about keeping your library safe or taking it with you: a backup of the database and files, a folder of Artist/Album/Title files you can browse, and downloads that leave nothing behind.</p>
        <BackupCard />
        <div className="my-4 border-t border-line" />
        <LibraryFilesCard />
      </Section>
      <Section title="Clean up loose singles"><p className="mb-2 text-sm text-muted">Songs that are on no album pile up when an album is removed. Pick a group (for example the ones that were never imported), check the list, and delete them together.</p><button className="btn" onClick={() => useEditor.getState().open({ kind: 'clean-singles', id: '' })}>Clean up singles…</button></Section>
      <Section title="Check ratings"><CheckRatingsCard /></Section>
      </>}

      {tab === 'spotify' && <SpotifyCard />}

      {tab === 'plugins' && <PluginsTab />}

      {tab === 'guides' && <GuidesTab />}

      {tab === 'app' && <>
      <AppUpdatesCard />
      <Section title="This device (Play on a device)">
        <p className="text-sm text-muted">Every device that uses your server appears in the player's device list, so you can play on another device or use this one as its remote. This is the name it shows.</p>
        <label className="block space-y-1 text-sm">Device name<input className="input" placeholder={guessDeviceName()} value={settings.deviceName} onChange={(e) => updateSettings({ deviceName: e.target.value })} /></label>
        <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5 shrink-0" checked={settings.haptics} onChange={(e) => { updateSettings({ haptics: e.target.checked }); if (e.target.checked) haptic('confirm'); }} /><span>Haptic feedback <span className="text-muted">(a small vibration on presses, sliders and votes; phones only, and the Android app follows the system touch-feedback setting)</span></span></label>
      </Section>
      {desktop() && <Section title="Desktop app">
        {!desktop()!.serverModule
          ? <><p className="text-sm text-muted">This app is a client: it has no library of its own. It uses a server: the TurboMusic Server app on this computer (install it below), or one you choose under Server (a home server, a Raspberry Pi). Until then it works as a local copy in this window.</p>
            {!desktop()!.serverApp && desktop()!.findLocalServer && <LocalServerLine />}</>
          : <>
            <p className="text-sm text-muted">This app runs its own server and keeps your library in a folder. Put it on a big drive: audio you keep offline lives there too. To use your home server instead, fill in its address and token under Server.</p>
            <div className="flex flex-wrap items-center gap-2 text-sm"><code className="rounded-theme bg-raised px-2 py-1">{desktop()!.dataDir}</code>
              <button className="btn" onClick={() => void desktop()!.showLibraryFolder()}>Show folder</button>
              <button className="btn" onClick={() => void desktop()!.chooseLibraryFolder()}>Change folder…</button>
              {desktop()!.setServerModule && <button className="btn btn-ghost" onClick={() => void desktop()!.setServerModule!(false)}>Remove the server module…</button>}</div></>}
        {desktop()!.setCustomFrame && <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5 shrink-0" checked={!!desktop()!.customFrame} onChange={(e) => void desktop()!.setCustomFrame!(e.target.checked)} /><span>Window decorations from the theme <span className="text-muted">(draws the title bar, minimise, maximise and close in the current UI style instead of the system's. Off by default; restarts the app.)</span></span></label>}
        <GraphicsLine />
        <p className="text-xs text-muted">Version {desktop()!.version}. {!desktop()!.serverModule ? '' : "Changing the folder restarts the app and starts with an empty library there, unless you copy the old folder's contents over first."}</p>
      </Section>}
      {desktop()?.serverApp && !desktop()!.serverModule && <Section title="Server on this desktop"><DesktopServerAppCard /></Section>}
      <MigrateCard />
      <Section title="Welcome tour"><p className="mb-2 text-sm text-muted">Shows the first-run setup again (it does not change anything until you finish a step).</p><button className="btn" onClick={replayOnboarding}>Replay the welcome tour</button></Section>
      <ServerAppCard />
      <CarPlayerCard />
      {!isEmbedded() && <Section title="Relay: follow another server"><RelayCard /></Section>}
      <DiscordCard />
      </>}

      {tab === 'playback' && <>
      <Section title="Sound (equalizer)"><EqualizerCard /></Section>

      <Section title="Crossfade between tracks"><CrossfadeCard /></Section>

      <Section title="Playback rules"><PlaybackRules /></Section>

      <Section title="Menu defaults"><MenuDefaultsCard /></Section>

      <Section title="Full-screen player"><NowPlayingSettings /></Section>

      <Section title="Rank"><RankSettings /></Section>

      <Section title="Offline copies and streaming">
        <label className="block space-y-1 text-sm">Quality of tracks saved offline
          <Select value={String(settings.offlineKbps)} onChange={(v) => updateSettings({ offlineKbps: Number(v) })} options={[['0', 'Original file (biggest)'], ['320', '320 kbps MP3'], ['256', '256 kbps MP3'], ['192', '192 kbps MP3'], ['128', '128 kbps MP3'], ['96', '96 kbps MP3'], ['64', '64 kbps MP3 (smallest)']].map(([value, label]) => ({ value, label }))} /></label>
        <p className="text-xs text-muted">The server makes the smaller copy once (it needs ffmpeg) and keeps it, so saving the same song on a second device costs no extra work. Songs already saved keep the quality they were saved at: remove them and keep them again to change it.</p>
        <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5 shrink-0" checked={settings.preferLocalCopy} onChange={(e) => updateSettings({ preferLocalCopy: e.target.checked })} /><span>Play the saved copy when this device has one <span className="text-muted">(off = always stream from the server, even for songs saved here; a copy that has not reached the server yet is still played)</span></span></label>
        <label className="block space-y-1 text-sm">When another list is played
          <Select value={settings.playReplacesLineup ? 'replace' : 'aside'} onChange={(v) => updateSettings({ playReplacesLineup: v === 'replace' })} options={[{ value: 'aside', label: 'The old lineup plays after it' }, { value: 'replace', label: 'It takes the place of the old lineup' }]} /></label>
        <p className="text-xs text-muted">“Plays after it” keeps the old lineup underneath the new list, listed apart in the queue so it can be cleared.</p>
        <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5 shrink-0" checked={settings.searchAutoClear} onChange={(e) => updateSettings({ searchAutoClear: e.target.checked })} /><span>Clear the search box when I leave the search page</span></label>
        <label className="flex items-start gap-2 text-sm"><input type="checkbox" className="mt-0.5 shrink-0" checked={settings.searchPlaysAll} onChange={(e) => updateSettings({ searchPlaysAll: e.target.checked })} /><span>Playing a song from search results also queues the other results <span className="text-muted">(off = only that song plays and your queue stays as it was)</span></span></label>
      </Section>

      <Section title="Storage limiter">
        <p className="text-sm text-muted">Off by default: nothing is capped. Turn it on to stop offline audio on this device from growing past a size you choose (any app, browser, desktop or phone). With “Make room automatically” the tracks played longest ago are removed instead of stopping.</p>
        <label className="flex items-center gap-2 text-sm font-medium"><input type="checkbox" checked={settings.storageLimitOn} onChange={(e) => updateSettings({ storageLimitOn: e.target.checked })} />Limit offline audio on this device</label>
        <div className="h-2 overflow-hidden rounded-full bg-raised"><div className="h-full bg-accent" style={{ width: settings.storageLimitOn ? `${Math.min(100, (audioBytes / limitBytes) * 100)}%` : '0%' }} /></div>
        <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted">
          <span>{fmtBytes(audioBytes)} of offline audio ({Object.keys(audioCache).length} files){settings.storageLimitOn ? ` · limit ${settings.storageLimitMb} MB` : ' · no limit'}{usage ? ` · this device allows ${fmtBytes(usage.quota)}` : ''}</span>
          <span className="flex flex-wrap items-center gap-3">
            <label className="flex items-center gap-2">Limit MB<input className="input !w-24" type="number" min={100} step={100} disabled={!settings.storageLimitOn} value={settings.storageLimitMb} onChange={(e) => updateSettings({ storageLimitMb: Number(e.target.value) || 2048 })} /></label>
            <label className="flex items-center gap-1.5" title="When full, remove the offline tracks you played longest ago to make room"><input type="checkbox" disabled={!settings.storageLimitOn} checked={settings.evictOldest} onChange={(e) => updateSettings({ evictOldest: e.target.checked })} />Make room automatically</label>
            <button className="btn" disabled={!audioBytes} onClick={() => void removeAudio(Object.keys(audioCache))}>Clear offline audio</button></span></div>
      </Section>
      </>}
    </div>
  );
}


/** The app edition and a TurboMusic Server installed on the same computer work as one program: the app finds the server and connects to it. */
function LocalServerLine() {
  const { settings, updateSettings } = useStore();
  const [found, setFound] = useState<{ url: string; token: string } | null | undefined>(undefined);
  const [busy, setBusy] = useState(false);
  const look = async (ask = false) => {
    setBusy(true);
    try {
      const f = await desktop()!.findLocalServer!(ask);
      setFound(f);
      if (f?.token && !settings.serverUrl) updateSettings({ serverUrl: f.url, token: f.token, serverAuto: true });
    } finally { setBusy(false); }
  };
  useEffect(() => { void look(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <div className="rounded-theme border border-line p-3 text-sm">
      <div className="font-medium">TurboMusic Server on this computer</div>
      {found === undefined && <p className="text-muted">Looking…</p>}
      {found === null && <p className="text-muted">None found. If you install TurboMusic Server on this computer, this app connects to it by itself (no address or token to type); uninstall either one and the other keeps working on its own.</p>}
      {found && found.token && <p className="text-muted">Found at {found.url} and connected{settings.serverAuto ? ' automatically' : ''}.{settings.serverUrl && settings.serverUrl !== found.url ? ' (You chose another server under Server, so that one is used.)' : ''}</p>}
      {found && !found.token && <div className="space-y-2"><p className="text-muted">Found at {found.url}, but its access token is private to the server service. Allow reading it once (a system password prompt appears), or paste the token under Server.</p>
        <button className="btn btn-accent" disabled={busy} onClick={() => void look(true)}>{busy ? 'Waiting…' : 'Connect (asks for permission once)'}</button></div>}
      <button className="btn btn-ghost mt-2" disabled={busy} onClick={() => void look()}>Look again</button>
    </div>
  );
}
