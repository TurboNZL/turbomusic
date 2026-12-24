import type { ReactNode } from 'react';
// the kit's own typeface and weights (its site sets everything in Geist: rows 500, buttons 600)
import '@fontsource/geist/500.css';
import '@fontsource/geist/600.css';
import { GlassDropdownMenu, GlassDropdownMenuContent, GlassDropdownMenuItem, GlassDropdownMenuTrigger } from '../glass-dropdown-menu';

export interface KitMenuEntry { label: string; icon?: ReactNode }

/**
 * TurboMusic's "Add" menu drawn by the liquid-glass kit (GlassDropdownMenu: the list swells out of its trigger on a neck, then folds back), so the kit's own
 * animation can be compared with the engine's CSS/canvas version on the same menu. It is a test bench: it replaces only this menu.
 */
// The kit draws neutral glass; the app's own accent, type and sizes are laid over it so the menu belongs to the page (the kit's trigger was black, its list in its own font and size).
// the accent is a see-through tint (a solid fill hid the glass), and the kit's blue focus ring is off (it flashed when the menu closed and focus came back)
// the colour is red, as the owner wants it (22 Dec): the same coloured glass the Health bars use, translucent so the page shows through (data-glass-cover below)
const TRIGGER = '!h-9 !border-0 !bg-[hsl(356_80%_52%/0.55)] backdrop-blur-md !px-4 !text-sm !font-semibold !text-white focus-visible:!ring-0 focus-visible:!ring-offset-0';
// the hover is the kit's own: 10% of the text colour. (Its class is Tailwind 4's `bg-current/10`, which Tailwind 3 does not make, so base.css's opaque menu highlight showed instead: a grey slab)
const ITEM = '!h-9 !gap-3 !px-3 data-[highlighted]:!bg-white/10';
// the kit sets its rows at a fixed 15px, which stayed that big when the interface was scaled down (beside an 11px button it read as another typeface): it follows the
// interface size here, and is never smaller than the app's other menus (13.5px)
const LIST = '!text-[max(13.5px,0.9375rem)]';
const FONT = { fontFamily: 'Geist, var(--font, inherit)', WebkitFontSmoothing: 'antialiased', textRendering: 'optimizeLegibility' } as const;

// Fetched now, not when the menu first opens: the late font changed the menu's width in mid-swell and the glass jumped.
if (typeof document !== 'undefined' && document.fonts) void Promise.all(['500 15px Geist', '600 14px Geist'].map((f) => document.fonts.load(f))).catch(() => undefined);

export default function KitAddMenu({ label, entries, onPick }: { label: ReactNode; entries: KitMenuEntry[]; onPick: (i: number) => void }) {
  return (
    <GlassDropdownMenu>
      <GlassDropdownMenuTrigger className={TRIGGER} data-glass-fill="" data-glass-live="" data-glass-cover="0.3" style={FONT}>{label}</GlassDropdownMenuTrigger>
      <GlassDropdownMenuContent align="end" className={LIST} style={FONT}>
        {entries.map((e, i) => <GlassDropdownMenuItem key={e.label} className={ITEM} onSelect={() => onPick(i)}>{e.icon}{e.label}</GlassDropdownMenuItem>)}
      </GlassDropdownMenuContent>
    </GlassDropdownMenu>
  );
}
