import type { ReactNode } from 'react';
import { GlassDropdownMenu, GlassDropdownMenuContent, GlassDropdownMenuItem, GlassDropdownMenuTrigger } from '../glass-dropdown-menu';

export interface KitMenuEntry { label: string; icon?: ReactNode }

/**
 * TurboMusic's "Add" menu drawn by the liquid-glass kit (GlassDropdownMenu: the list swells out of its trigger on a neck, then folds back), so the kit's own
 * animation can be compared with the engine's CSS/canvas version on the same menu. It is a test bench: it replaces only this menu.
 */
export default function KitAddMenu({ label, entries, onPick }: { label: ReactNode; entries: KitMenuEntry[]; onPick: (i: number) => void }) {
  return (
    <GlassDropdownMenu>
      <GlassDropdownMenuTrigger>{label}</GlassDropdownMenuTrigger>
      <GlassDropdownMenuContent align="end">
        {entries.map((e, i) => <GlassDropdownMenuItem key={e.label} onSelect={() => onPick(i)}>{e.icon}{e.label}</GlassDropdownMenuItem>)}
      </GlassDropdownMenuContent>
    </GlassDropdownMenu>
  );
}
