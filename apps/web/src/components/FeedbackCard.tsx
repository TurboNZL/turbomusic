import { useStore } from '../lib/store.ts';

export function FeedbackCard() {
  const { settings, updateSettings } = useStore();
  return (
    <div className="space-y-2 text-sm">
      <label className="flex items-start gap-2"><input type="checkbox" className="mt-0.5" checked={settings.feedbackOn} onChange={(e) => updateSettings({ feedbackOn: e.target.checked })} /><span>Show the feedback toolbar <span className="text-muted">(draw on any page, drop numbered notes, then Send. The session is kept as a draft until you send it.)</span></span></label>
      {settings.feedbackOn && <>
        <label className="block"><span className="text-muted">Repository</span><input className="input mt-1 w-full" value={settings.feedbackRepo} onChange={(e) => updateSettings({ feedbackRepo: e.target.value })} placeholder="TurboNZL/turbofeedback" /></label>
        <label className="block"><span className="text-muted">GitHub token</span><input className="input mt-1 w-full" type="password" autoComplete="off" value={settings.feedbackToken} onChange={(e) => updateSettings({ feedbackToken: e.target.value })} placeholder="fine-grained token, Contents: read and write on that repository only" /></label>
        <p className="text-xs text-muted">The token stays on this device. Use one that can only touch the feedback repository.</p>
      </>}
    </div>
  );
}
