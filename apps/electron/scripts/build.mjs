// Bundles the main process (ESM; it includes the server) and the preload script (must be CommonJS) into dist/.
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const common = { bundle: true, platform: 'node', target: 'node22', sourcemap: true, logLevel: 'info', absWorkingDir: root };

await build({
  ...common, entryPoints: ['src/main.ts'], outfile: 'dist/main.mjs', format: 'esm',
  // electron is provided by the runtime; node:sqlite is a built-in (the server loads it with process.getBuiltinModule)
  external: ['electron', 'node:sqlite'],
  banner: { js: "import { createRequire as __cr } from 'node:module'; const require = __cr(import.meta.url);" },
});
await build({ ...common, entryPoints: ['src/preload.ts'], outfile: 'dist/preload.cjs', format: 'cjs', external: ['electron'] });

// The Windows server edition (tray app + setup wizard): its own entry and preload, and the wizard page next to them.
await build({
  ...common, entryPoints: ['src/serverEdition/main.ts'], outfile: 'dist/server-main.mjs', format: 'esm', external: ['electron', 'node:sqlite'],
  banner: { js: "import { createRequire as __cr } from 'node:module'; const require = __cr(import.meta.url);" },
});
await build({ ...common, entryPoints: ['src/serverEdition/setup-preload.ts'], outfile: 'dist/setup-preload.cjs', format: 'cjs', external: ['electron'] });
const { copyFileSync } = await import('node:fs');
copyFileSync(join(root, 'src/serverEdition/setup.html'), join(root, 'dist/setup.html'));

// The headless server edition (Linux server .deb / AppImage): no Electron API, run by the Electron binary acting as plain Node (see scripts/serverWrapper.cjs).
await build({
  ...common, entryPoints: ['src/headless.ts'], outfile: 'dist/headless.mjs', format: 'esm', external: ['node:sqlite'],
  banner: { js: "import { createRequire as __cr } from 'node:module'; const require = __cr(import.meta.url);" },
});

// What KDE Discover and GNOME Software know of the Linux packages: each electron-builder config puts its own into the .deb (deb.fpm). The whole app shares its
// entry with the native one, which has the same package name.
const { metainfo } = await import('../../../scripts/appstream.mjs');
const { readFileSync, writeFileSync } = await import('node:fs');
const own = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
for (const [pkg, name, summary, categories] of [
  ['turbomusic', 'TurboMusic', 'Your music, from your own server', 'AudioVideo;Audio;Player'],
  ['turbomusic-app', 'TurboMusic App', 'Your music, from your own server', 'AudioVideo;Audio;Player'],
  ['turbomusic-server', 'TurboMusic Server', 'Keeps your music library and plays it on your other devices', 'AudioVideo;Audio'],
]) writeFileSync(join(root, `build/${pkg}.metainfo.xml`), metainfo({ package: pkg, name, summary, categories, homepage: own.homepage, licence: own.license, version: own.version }));
