// TurboMusic's icon, written everywhere the apps show it, from branding/icon.svg (dark tile) and branding/mark.svg (no tile).
//   CHROMIUM=<binary> PLAYWRIGHT_MODULE=<path to playwright's index.mjs> node scripts/brand-icons.mjs
// It replaces scripts/gen-icons.mjs here (branding/logo.json asks that one for nothing).
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const tile = readFileSync(join(root, 'branding/icon.svg'), 'utf8').trim();
const mark = readFileSync(join(root, 'branding/mark.svg'), 'utf8').trim();
const COLOUR = '#9b51f5', BACK = '#141518';
const write = (rel, text) => { writeFileSync(join(root, rel), text); console.log('wrote', rel); };

const [ring, ...glyph] = [...mark.matchAll(/ d="([^"]+)"/g)].map((m) => m[1]);
const place = /translate\(([\d.]+) ([\d.]+)\) scale\(([\d.]+)\)/.exec(mark);
if (!ring || glyph.length !== 2 || !place) throw new Error('branding/mark.svg is not the shape this script expects');

const inner = (svg) => svg.replace(/^<svg[^>]*>/, '').replace(/<\/svg>$/, '');
const svg = (box, body) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${box}" width="512" height="512" role="img" aria-label="TurboMusic">${body}</svg>\n`;
const flat = svg('0 0 100 100', inner(tile));
const bare = svg('6 9 87 87', inner(mark).replaceAll('currentColor', COLOUR));
// for a mask: no rounded corners, and the mark well inside the middle 80 %
const maskable = svg('0 0 100 100', `<rect width="100" height="100" fill="${BACK}"/><g transform="translate(50 50) scale(0.66) translate(-49.5 -52)">${inner(mark).replaceAll('currentColor', COLOUR)}</g>`);

write('apps/web/public/icon.svg', flat);
write('native/desktop/assets/icon.svg', flat);
write('apps/web/public/icon-mono.svg', svg('6 9 87 87', inner(mark)));
write('apps/web/public/favicon.svg', bare);

// Android draws the mark itself: the launcher's safe middle is 66 of 108
const vector = (size, box, body) => `<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="${size}dp" android:height="${size}dp" android:viewportWidth="${box}" android:viewportHeight="${box}">\n${body}</vector>\n`;
const shapes = (colour, pad) => {
  const path = (d, p) => `${p}<path android:fillColor="${colour}" android:fillType="evenOdd" android:pathData="${d}" />\n`;
  return path(ring, pad) + `${pad}<group android:translateX="${place[1]}" android:translateY="${place[2]}" android:scaleX="${place[3]}" android:scaleY="${place[3]}">\n` +
    glyph.map((d) => path(d, pad + '    ')).join('') + `${pad}</group>\n`;
};
const group = (x, y, s, colour) => `    <group android:translateX="${x}" android:translateY="${y}"${s === 1 ? '' : ` android:scaleX="${s}" android:scaleY="${s}"`}>\n${shapes(colour, '        ')}    </group>\n`;
for (const app of ['android', 'phone']) {
  const res = `apps/${app}/app/src/main/res`, s = 0.6;
  write(`${res}/drawable/ic_launcher_foreground.xml`, vector(108, 108, group(+(54 - 47 * s).toFixed(2), +(54 - 52 * s).toFixed(2), s, COLOUR)));
  write(`${res}/drawable/ic_stat_turbomusic.xml`, vector(24, 87, group(-6, -9, 1, '#FFFFFFFF')));
  write(`${res}/values/colors.xml`, `<resources>\n    <color name="ic_launcher_background">${BACK}</color>\n</resources>\n`);
}

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright');
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
for (const [rel, size, art] of [
  ['apps/web/public/icon-512.png', 512, flat], ['apps/web/public/icon-192.png', 192, flat], ['apps/web/public/icon-maskable-512.png', 512, maskable],
  ['apps/electron/build/icon.png', 512, flat], ['apps/electron/build/icon-256.png', 256, flat],
  ['apps/web/public/favicon-32.png', 32, bare], ['apps/web/public/favicon-48.png', 48, bare],
]) {
  const page = await browser.newPage({ viewport: { width: size, height: size } });
  await page.setContent(`<body style="margin:0;background:transparent">${art.replace('width="512" height="512"', `width="${size}" height="${size}" style="display:block"`)}</body>`);
  await page.screenshot({ path: join(root, rel), omitBackground: true });
  await page.close();
  console.log('wrote', rel);
}
await browser.close();
