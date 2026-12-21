/**
 * Puts the digits of the rating chips on the chip's true middle. The CSS trims each label to the font's cap height (`text-box`), which centres the
 * letters as the font DECLARES them; some fonts declare a cap height that does not match where their digits really sit, so the number looked low
 * (owner, 21 Dec). This measures the digits' real ink in the font that is in use and sets `--chip-dy`, the small shift that corrects it, once per font.
 */
export function startChipNudge() {
  if (typeof document === 'undefined' || !CSS.supports('text-box', 'trim-both cap alphabetic')) return;
  let last = '';
  const run = () => {
    const el = document.querySelector<HTMLElement>('.bt-chip-text');
    if (!el) return;
    const cs = getComputedStyle(el);
    const key = `${cs.font}|${cs.fontVariationSettings}`;
    if (key === last) return;
    last = key;
    const ctx = document.createElement('canvas').getContext('2d');
    if (!ctx) return;
    ctx.font = cs.font;
    const m = ctx.measureText('0123456789#');
    const inkCentre = (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2; // above the baseline
    const boxCentre = el.getBoundingClientRect().height / 2; // the trimmed box runs from the baseline up to the declared cap height
    const dy = inkCentre - boxCentre; // positive = the digits sit higher than the middle: move them down
    document.documentElement.style.setProperty('--chip-dy', `${Math.max(-2, Math.min(2, dy)).toFixed(2)}px`);
  };
  let queued = false;
  const later = () => { if (queued) return; queued = true; setTimeout(() => { queued = false; run(); }, 120); };
  new MutationObserver(later).observe(document.documentElement, { attributes: true, childList: true, subtree: true, attributeFilter: ['data-ui', 'data-theme', 'class'] });
  void document.fonts?.ready.then(later);
  later();
}
