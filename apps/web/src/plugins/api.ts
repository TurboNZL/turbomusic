/**
 * TurboMusic plugin API. A plugin is something the app can switch on and off that may (a) run code while it is on
 * (`activate`, which returns a clean-up) and (b) have ONE settings page, reached from Settings > Plugins. Plugins never get a
 * Settings tab of their own and their pages are never folded into one long expanding list: each is its own page inside the
 * Plugins tab (`/settings?tab=plugins&plugin=<id>`).
 *
 * Built-in plugins are plain modules in `src/plugins/<id>/`. Downloaded plugins come from a GitHub folder (Author/Repo/Folder,
 * like a theme pack) holding `plugin.json` and a built ES module; see docs/development/PLUGINS.md.
 *
 * Bump PLUGIN_API whenever this contract or the shared UI (`ui` below) changes in a way an older plugin would break on. A plugin
 * whose `api` does not equal it is listed but cannot be switched on, so a plugin's settings page is always drawn with the
 * components and theme hooks the running app actually has ("must stay in step with the themes").
 */
import type { ComponentType, ReactNode } from 'react';

export const PLUGIN_API = 1;

/** What a plugin can reach while it runs. Everything else of the app is off limits on purpose. */
export interface PluginContext {
  /** The plugin's own id. */
  id: string;
  /** Small per-plugin store on this device (JSON values), kept in localStorage under `turbo.plugin.<id>.` */
  storage: {
    get<T>(key: string, fallback: T): T;
    set(key: string, value: unknown): void;
  };
  /** A short message at the bottom of the screen. */
  toast(text: string): void;
  /** Opens an app page (for example '/settings?tab=plugins&plugin=feedback'). */
  navigate(to: string): void;
}

/** A plugin's settings page gets this. */
export interface PluginPageProps { ctx: PluginContext }

export interface TurboPlugin {
  id: string;
  name: string;
  /** One line under the name in Settings > Plugins. */
  description: string;
  version: string;
  /** The PLUGIN_API the plugin was written for. */
  api: number;
  author?: string;
  /** Shipped inside the app (cannot be removed, only switched off). */
  builtIn?: boolean;
  /** Switched on when first seen. Downloaded plugins always start off. */
  defaultOn?: boolean;
  /** Runs while the plugin is on; return a function that undoes everything it started. */
  activate?(ctx: PluginContext): void | (() => void);
  /** The plugin's own page in Settings > Plugins. */
  Page?: ComponentType<PluginPageProps>;
}

/** The manifest of a downloadable plugin (`plugin.json` in its folder). */
export interface PluginManifest {
  id: string;
  name: string;
  description: string;
  version: string;
  api: number;
  author?: string;
  /** File in the same folder holding the ES module (default `index.js`). Its default export is `(host: PluginHost) => TurboPlugin`. */
  entry?: string;
}

/** Handed to a downloaded plugin's module, because it cannot import the app's React or components by name. */
export interface PluginHost {
  api: number;
  React: typeof import('react');
  ui: {
    /** A titled settings panel, drawn by the current look. */
    Section: ComponentType<{ title: string; children: ReactNode }>;
    /** The app's themed select. */
    Select: ComponentType<{ value: string; onChange: (v: string) => void; options: { value: string; label: string }[] }>;
  };
}
