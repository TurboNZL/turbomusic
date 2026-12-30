# Plugins

The plugin system is the turboengine module **`plugins`** (TurboMusic is where it was first written, see the engine's `modules/plugins/`). Settings has one **Plugins** tab:

- **Top:** the downloader. Paste `Author/Repo/Folder` (optionally `@ref`, or a github.com `/tree/` link), the same way as a theme pack. Below it is the **Featured** list, read from `plugins/store.json` in this repository on `main`, so plugins can be listed without an app update. What may be listed is limited: see "Featured plugins" in NATIVE_PLAN.md. An optional GitHub token (kept on the device, `localStorage` `turbo.plugins.token`) reads private plugin repositories.
- **Below:** every plugin with an On/Off switch and an **Open** button that goes to the plugin's own page, `/settings?tab=plugins&plugin=<id>`. A plugin never gets a Settings tab of its own, and pages are never stacked into one expanding list: each plugin page replaces the list, with a back button to Plugins.

Nothing is pre-installed: every plugin is downloaded from the Plugins tab (the feedback toolbar too).

## Files

From the engine module (keep them identical to the engine; improve them there or port back):
`apps/web/src/plugins/api.ts` (the contract), `pluginsPure.ts`, `github.ts`, `registry.ts`, `debug.ts`, `apps/web/src/components/PluginsTab.tsx`, `apps/web/test/plugins.test.ts`.

This app's own (not in the module): `apps/web/src/plugins/host.ts` (built-in plugins, where the featured list lives, the app's name and look, the shared UI components) and `apps/web/src/plugins/embed.ts` (embed mode, below).

## Contract (`src/plugins/api.ts`, `PLUGIN_API` 2)

```ts
interface TurboPlugin {
  id: string; name: string; description: string; version: string;
  api: number;                 // must equal PLUGIN_API or the plugin cannot be switched on
  author?: string; builtIn?: boolean; defaultOn?: boolean;
  activate?(ctx: PluginContext): void | (() => void);   // runs while on; return the clean-up
  Page?: ComponentType<{ ctx: PluginContext }>;          // its page in Settings > Plugins
  songLinks?(song: { title: string; artists: string[][] }): { label: string; url: string }[];   // links in a song's menu while it is on
}
```

`PluginContext` gives the plugin its id, a small per-plugin store on the device (`turbo.plugin.<id>.<key>`), `toast(text)` and `navigate(path)`.

A downloaded plugin's module gets the **host**: `api`, the app's `React` and `ReactDOM`, `ui` (`Section`, `Select`), `app` (name, folder slug, `appearance()` = the current look as readable pairs, `preview(path, look)` = an address that draws a page with another look without saving it, `embedded`), and `debug.listen(fn)` (the app's breadcrumbs, below).

**Staying in step with the looks.** A plugin page is drawn inside Settings with the app's own components and the look's shared classes (`.btn`, `.input`, `.card`), so every look themes it. A downloaded plugin cannot rely on the app's Tailwind utilities (only the ones the app itself uses exist), so it brings its own small CSS that reads the look's colour variables (`hsl(var(--muted))` and so on). `PLUGIN_API` is bumped whenever the contract or the shared UI changes in a way an older plugin would break on; a plugin whose `api` differs is listed with the reason and cannot be switched on.

## Debug breadcrumbs (`src/plugins/debug.ts`)

App code calls `dbg('swipe:end', {...})` (Rank: `RankCard`, `useSwipe`, `Vote`). It costs nothing until a plugin listens through `host.debug.listen`. Elements worth watching while a recorder runs carry `data-debug-watch` (the Rank cards).

## Embed mode (`src/plugins/embed.ts`)

`?turbo-embed=1&turbo-look=&turbo-theme=&turbo-glass=&turbo-layout=&turbo-scale=` draws the page with that look without saving it (`applyAppearance` merges it in). `main.tsx` then skips Connect, Spotify, the server app, presence and plugins, because it is a second copy of the app inside the first (the feedback plugin's mini view is an iframe of such an address).

## Plugins

- **Feedback toolbar** (`TurboNZL/turboengine-extras/Plugins/feedback-toolbar`, featured): the drawing toolbar, the debug recorder and the notes board. See its README. It used to be built in; on the first start of this version the old settings (`feedbackOn`, `feedbackRepo`, `feedbackToken`) move to the plugin's storage (`turbo.plugin.feedback.on|repo|token`), so after downloading it the toolbar comes back as it was.

- **Genius links** (`TurboNZL/turboengine-extras/Plugins/turbomusic/genius`, featured): the song menu's Genius page and search. Finding and checking a song's stored Genius link (Health, bulk paste, the server's lookup) is still in the app.

Still built into the app and planned to move into plugins (then into `TurboNZL/turboengine-extras/Plugins/turbomusic/<name>`): Discord, Spotify, the OBS now-playing widget, YouTube Music, lyrics, the "artists like yours" tab, the rest of Genius. App-agnostic plugins go in `Plugins/<name>`.

## Downloadable plugins

A folder in a GitHub repository with `plugin.json` and one self-contained ES module:

```json
{ "id": "my-plugin", "name": "My plugin", "description": "One line.", "version": "1.0.0", "api": 2, "author": "Me", "entry": "index.js" }
```

```js
export default function (host) {
  const { React, ui } = host;          // the app's React and themed components (Section, Select)
  const h = React.createElement;
  return {
    id: 'my-plugin', name: 'My plugin', description: 'One line.', version: '1.0.0', api: host.api,
    activate(ctx) { const t = setInterval(() => {}, 1000); return () => clearInterval(t); },
    Page({ ctx }) { return h(ui.Section, { title: 'My plugin' }, h('p', null, 'Hello')); },
  };
}
```

Bundle it (it cannot import packages by name) and use the host's React: the feedback toolbar's `build.mjs` points every `react` import at a shim filled from `host.React`. Downloads are kept in `localStorage` (`turbo.plugins.installed`, code under `turbo.plugins.code.<id>`), start switched off, and are loaded with a Blob URL `import()` when switched on or opened. Plugins from outside `TurboNZL` ask first, because a plugin runs code with the app's full access on that device.

To feature one, add `{ "id", "name", "description", "source": "Author/Repo/Folder" }` to `plugins/store.json`.

## Tests

`apps/web/test/plugins.test.ts` (sources, manifests, API version, store list, switch state, debug breadcrumbs) and `apps/web/test/embed.test.ts`. The feedback toolbar has its own tests in its folder.
