import { useEffect } from 'react';

/** Writes the real height of the bottom tab bar / dock into `--bt-bar-h`, so the floating player can sit clear of it whatever the font size or safe area is. */
export function useBarHeight() {
  useEffect(() => {
    const root = document.documentElement;
    const measure = () => {
      const el = document.querySelector('.bt-tabbar, .bt-dock') as HTMLElement | null;
      const h = el && el.offsetHeight > 0 ? el.offsetHeight : 0;
      if (h) root.style.setProperty('--bt-bar-h', `${h}px`); else root.style.removeProperty('--bt-bar-h');
    };
    measure();
    const t = setInterval(measure, 700);
    window.addEventListener('resize', measure);
    return () => { clearInterval(t); window.removeEventListener('resize', measure); };
  }, []);
}
