/**
 * What THIS app hands to the plugins module (turboengine `plugins`): the built-in plugins, where the featured list lives, the app's
 * name and look, and the shared UI. This file is the app's own and is NOT copied by the engine module, so it is where app-specific
 * plugin facts go (the module's registry and Settings tab import from it).
 */
import { isTheme, isUiStyle } from 'turbothemes';
import { Section } from '../components/Section.tsx';
import { Select } from '../components/Select.tsx';
import { useStore } from '../lib/store.ts';
import { isLayout } from '../lib/layout.ts';
import { appVersion } from '../lib/native.ts';
import type { HostApp, PluginHost, TurboPlugin } from './api.ts';
import { embedUrl, isEmbedded, type EmbedLook } from './embed.ts';

/** Plugins shipped inside the app. None at the moment: every plugin is downloaded (Settings > Plugins). */
export const BUILT_IN: TurboPlugin[] = [];

/** The featured list. It lives in this app's repository, so new plugins can be listed without an app update. */
export const STORE = { owner: 'TurboNZL', repo: 'turbomusic', path: 'plugins/store.json' };

/** Shown as the example in the downloader. */
export const SOURCE_EXAMPLE = 'Author/Repo/Folder, for example TurboNZL/some-repo/Plugins/some-plugin';

/** Whether the look/colour id still exists; when the themes have not started yet nothing can be checked, so it is taken as is. */
const known = (test: (id: string) => boolean, id: string) => { try { return test(id); } catch { return true; } };

const lookNow = (): Record<string, string> => {
  const s = useStore.getState().settings;
  return { look: String(s.ui), colours: String(s.theme), glass: String(s.glass ?? ''), layout: String(s.layout ?? ''), 'ui scale': String(s.uiScale ?? 1) };
};

export const APP: HostApp & { version?: string } = {
  name: 'TurboMusic',
  slug: 'turbomusic',
  appearance: lookNow,
  preview(path, look) {
    const notes: string[] = [];
    const o: EmbedLook = {};
    const ui = look.look;
    if (ui) { if (known(isUiStyle, ui)) o.ui = ui; else notes.push(`The look "${ui}" no longer exists, so the page is shown with the look you use now.`); }
    const theme = look.colours || look.theme;
    if (theme) { if (known(isTheme, theme)) o.theme = theme; else notes.push(`The colours "${theme}" no longer exist, so the page is shown with your colours.`); }
    if (look.glass) o.glass = look.glass;
    if (look.layout) { if (isLayout(look.layout)) o.layout = look.layout; else notes.push(`The layout "${look.layout}" no longer exists.`); }
    const scale = Number(look['ui scale']); if (scale) o.uiScale = scale;
    return { url: embedUrl(location.origin, path, o), notes };
  },
  embedded: isEmbedded(),
  // the release the owner is looking at (the apps carry it; a plain browser tab has no stamp), written next to the owner's marks
  get version() { return appVersion() ?? undefined; },
};

export const UI: PluginHost['ui'] = { Section, Select };
