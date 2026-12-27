// Writes Lucide's icons (ISC) as Android drawables for apps/phone: node scripts/phone-icons.mjs. Names as on lucide.dev; `!` at the end fills the shape, `+` writes a filled one beside it (ic_name_on).
import { readdirSync, writeFileSync, readFileSync } from 'node:fs'
import { join, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const store = join(root, 'node_modules/.pnpm')
const lucide = join(store, readdirSync(store).find((d) => d.startsWith('lucide-react@')), 'node_modules/lucide-react/dist/esm/icons')
const NAMES = 'house library settings search ellipsis-vertical play! pause! skip-forward! skip-back! list-music shuffle mic-vocal chevron-down chevron-right x arrow-down-to-line check disc-3 disc user music clock list-plus list-end list-start info trash-2 star! thumbs-up+ thumbs-down+ plus minus palette sliders-horizontal smartphone server puzzle layout-grid list eye grip-vertical refresh-cw maximize volume-2 cloud-off circle-alert link-2 timer brain rotate-ccw archive list-ordered external-link'.split(' ')
const out = join(root, 'apps/phone/app/src/main/res/drawable')
const n = (v) => +(+v).toFixed(3)
function path([tag, a]) {
  if (tag === 'path') return a.d
  if (tag === 'line') return `M${a.x1} ${a.y1}L${a.x2} ${a.y2}`
  if (tag === 'circle') return `M${n(a.cx - a.r)} ${a.cy}a${a.r} ${a.r} 0 1 0 ${n(a.r * 2)} 0a${a.r} ${a.r} 0 1 0 ${n(-a.r * 2)} 0z`
  if (tag === 'polygon' || tag === 'polyline') return 'M' + a.points.trim().split(/[ ,]+/).reduce((s, v, i) => s + (i ? (i % 2 ? ' ' : 'L') : '') + v, '') + (tag === 'polygon' ? 'z' : '')
  if (tag === 'rect') {
    const [x, y, w, h, r] = [a.x ?? 0, a.y ?? 0, a.width, a.height, a.rx ?? a.ry ?? 0].map(Number)
    return r ? `M${x + r} ${y}h${n(w - 2 * r)}a${r} ${r} 0 0 1 ${r} ${r}v${n(h - 2 * r)}a${r} ${r} 0 0 1 ${-r} ${r}h${n(-(w - 2 * r))}a${r} ${r} 0 0 1 ${-r} ${-r}v${n(-(h - 2 * r))}a${r} ${r} 0 0 1 ${r} ${-r}z` : `M${x} ${y}h${w}v${h}h${-w}z`
  }
  throw new Error(tag)
}
for (const raw of NAMES) {
  const name = raw.replace(/[!+]$/, '')
  const src = readFileSync(join(lucide, name + '.js'), 'utf8')
  const nodes = Function('return ' + src.slice(src.indexOf('[', src.indexOf('createLucideIcon(')), src.lastIndexOf(');')))()
  const write = (file, fill) => writeFileSync(join(out, `ic_${file.replaceAll('-', '_')}.xml`), `<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="24dp" android:height="24dp" android:viewportWidth="24" android:viewportHeight="24">\n` +
    nodes.map((x) => `    <path android:pathData="${path(x)}" android:strokeColor="#FF000000" android:strokeWidth="2" android:strokeLineCap="round" android:strokeLineJoin="round"${fill ? ' android:fillColor="#FF000000"' : ''} />\n`).join('') + '</vector>\n')
  write(name, raw.endsWith('!'))
  if (raw.endsWith('+')) write(name + '_on', true)
}
console.log(NAMES.length + ' icons')
