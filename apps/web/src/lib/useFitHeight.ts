import { useEffect, useLayoutEffect, useState } from 'react';

/**
 * The height left for the page inside the scrolling content area, so the two cards and the buttons always fit on
 * screen (on a phone the lower card used to slide under the player bar). Re-measured when the window or the player changes.
 */
export function useFitHeight() {
  // a callback ref: the page can mount its root later (it shows a message until the library has two tracks)
  const [el, ref] = useState<HTMLDivElement | null>(null);
  const [height, setHeight] = useState<number | undefined>();
  useLayoutEffect(() => {
    const main = el?.closest('main');
    if (!el || !main) return;
    const measure = () => {
      // the page's top in the window, without its entrance animation's transform (measuring it mid-animation made the cards jump when it ended).
      // Not offsetTop: that is relative to the nearest positioned ancestor, which can sit OUTSIDE the scrolling area (a window frame, a toolbar), and then counts that offset twice.
      let lift = 0;
      for (let n: HTMLElement | null = el; n && n !== main; n = n.parentElement) { const t = getComputedStyle(n).transform; if (t && t !== 'none') lift += new DOMMatrixReadOnly(t).m42; }
      const mainBox = main.getBoundingClientRect();
      const pageTop = el.getBoundingClientRect().top - lift;
      // the page ends just above whatever floats over the bottom of the screen (player bar, tab bar, dock): measured, not guessed from the area's padding, which reserves more room than those bars use
      let barTop = mainBox.bottom;
      for (const bar of document.querySelectorAll('.bt-player, .bt-tabbar, .bt-dock')) { const r = bar.getBoundingClientRect(); if (r.height > 0 && r.bottom > 0 && r.top < barTop) barTop = r.top; }
      setHeight(Math.max(200, Math.floor(barTop - pageTop - 10)));
    };
    // the page is sized to end above the bars itself, so the area's own bottom padding (room reserved for them) would only add a scroll: drop it while this page is open
    const keep = main.style.paddingBottom; main.style.paddingBottom = '0px';
    const poll = setInterval(measure, 500); // the player bar appears and goes without the area itself resizing
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(main);
    window.addEventListener('resize', measure);
    window.visualViewport?.addEventListener('resize', measure);
    return () => { main.style.paddingBottom = keep; clearInterval(poll); ro.disconnect(); window.removeEventListener('resize', measure); window.visualViewport?.removeEventListener('resize', measure); };
  }, [el]);
  return { ref, height };
}

/**
 * A very small window (a split screen on a phone, a narrow window): about square and little more than a couple of hundred pixels each way.
 * Everything that is not the two tracks and the buttons is trimmed, so a card is just a cover, a title and "This one".
 */
export function useCompact(height: number | undefined) {
  const [w, setW] = useState(() => window.innerWidth);
  useEffect(() => { const f = () => setW(window.innerWidth); window.addEventListener('resize', f); return () => window.removeEventListener('resize', f); }, []);
  return w < 360 || (height !== undefined && height < 300);
}
