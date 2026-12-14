# Plugins

TurboMusic has a plugin system (`apps/web/src/plugins/`). Settings has one **Plugins** tab:

- **Top:** the downloader. Paste `Author/Repo/Folder` (optionally `@ref`, or a github.com `/tree/` link), the same way as a theme pack. Below it is the **Featured** list, read from `plugins/store.json` in this repository on `main`, so plugins can be listed without an app update. An optional GitHub token (kept on the device, `localStorage` `turbo.plugins.token`) reads private plugin repositories.
- **Below:** every plugin with an On/Off switch and an **Open** button that goes to the plugin's own page, `/settings?tab=plugins&plugin=<id>`. A plugin never gets a Settings tab of its own, and pages are never stacked into one expanding list: each plugin page replaces the list, with a back button to Plugins.

## Contract (`src/plugins/api.ts`)

```ts
interface TurboPlugin {
  id: string; name: string; description: string; version: string;
  api: number;                 // must equal PLUGIN_API or the plugin cannot be switched on
  author?: string; builtIn?: boolean; defaultOn?: boolean;
  activate?(ctx: PluginContext): void | (() => void);   // runs while on; return the clean-up
  Page?: ComponentType<{ ctx: PluginContext }>;          // its page in Settings > Plugins
}
```

`PluginContext` gives the plugin its id, a small per-plugin store on the device (`turbo.plugin.<id>.<key>`), `toast(text)` and `navigate(path)`.

**Staying in step with the looks.** A plugin page is drawn inside Settings with the app's own components (`Section`, `Select`, the `.btn` / `.input` / `.card` classes), so every look themes it. `PLUGIN_API` (now **1**) is bumped whenever the contract or the shared UI changes in a way an older plugin would break on. A plugin whose `api` differs is listed with the reason and cannot be switched on, so an out-of-date page never shows under a look it doesn't fit.

## Built-in plugins

Plain modules in `src/plugins/<id>/`, listed in `BUILT_IN` in `src/plugins/registry.ts`. They can be switched off but not removed.

- **Feedback** (`src/plugins/feedback/`, on by default): the feedback toolbar and debug recorder show only while it is on (plus its own "Show the feedback toolbar" switch). Its page holds the toolbar settings and the **notes board**: every `notes.md` under `<feedback repo>/turbomusic/` (open sessions and `done/`), parsed by `notesDoc.ts` with the ✅ / 🟡 / ⬜ / no-mark of each numbered note. You can filter (not done yet, every note, one mark), open the page a note was made on, load its screenshot, change a mark or the words of a note, and **Send marks**: each changed `notes.md` is read fresh from GitHub, only your edited notes are applied to it (by `page#number`), and it is saved back with the sha it was read at (retried on a 409), so marks the assistant set meanwhile are kept. Unsent edits stay on the device (`turbo.plugin.feedback.edits`). Uses the toolbar's repository and token (Contents: read and write).

Still built into the app and planned to move into plugins (then into `TurboNZL/turboengine-extras`): Discord, Spotify, the OBS now-playing widget, YouTube Music, Genius.

## Downloadable plugins

A folder in a GitHub repository with:

`plugin.json`
```json
{ "id": "my-plugin", "name": "My plugin", "description": "One line.", "version": "1.0.0", "api": 1, "author": "Me", "entry": "index.js" }
```

`index.js`: one self-contained ES module (bundle it; it cannot import packages by name). Its default export receives the host and returns the plugin:

```js
export default function (host) {
  const { React, ui } = host;          // the app's React and themed components (Section, Select)
  const h = React.createElement;
  return {
    id: 'my-plugin', name: 'My plugin', description: 'One line.', version: '1.0.0', api: host.api,
    activate(ctx) { const t = setInterval(() => {}, 1000); return () => clearInterval(t); },
    Page({ ctx }) { return h(ui.Section, { title: 'My plugin' }, h('p', { className: 'text-sm text-muted' }, 'Hello')); },
  };
}
```

Downloads are kept in `localStorage` (`turbo.plugins.installed`, code under `turbo.plugins.code.<id>`), start switched off, and are loaded with a Blob URL `import()` when switched on or opened. Plugins from outside `TurboNZL` ask first, because a plugin runs code with the app's full access on that device.

To feature one, add `{ "id", "name", "description", "source": "Author/Repo/Folder" }` to `plugins/store.json`.

## Tests

`apps/web/test/plugins.test.ts`: sources, manifests, API version, store list, switch state, and the notes reader/writer (marks, multi-line notes, `(on …)` elements, untouched files written back byte for byte, edits by key). The notes reader was also run over every `notes.md` in the feedback repo (all written back unchanged).
