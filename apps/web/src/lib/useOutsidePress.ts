import { useEffect, useRef, type RefObject } from 'react';

/**
 * Close something when a press lands outside it (or Escape is pressed). It listens on the window rather than relying on a full-screen backdrop div:
 * on a look with a backdrop filter (Liquid Glass) the bar a backdrop sits in becomes the containing block of its `position: fixed` children, so such a
 * backdrop only covered the bar itself and a tap anywhere else never closed the menu.
 */
export function useOutsidePress(open: boolean, box: RefObject<HTMLElement | null>, close: () => void) {
  const closeRef = useRef(close); closeRef.current = close;
  useEffect(() => {
    if (!open) return;
    const away = (e: Event) => {
      const t = e.target as Element | null;
      if (box.current?.contains(t as Node) || t?.closest?.('.fb-bar, .fb-note, .fb-pin, [data-popover-keep]')) return;
      closeRef.current();
    };
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') closeRef.current(); };
    window.addEventListener('pointerdown', away, true);
    window.addEventListener('keydown', key);
    return () => { window.removeEventListener('pointerdown', away, true); window.removeEventListener('keydown', key); };
  }, [open, box]);
}
