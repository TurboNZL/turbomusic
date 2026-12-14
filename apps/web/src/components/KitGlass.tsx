import { lazy, Suspense } from 'react';
import { useStore } from '../lib/store.ts';

const Layer = lazy(() => import('../kit/adapters/KitGlassLayer.tsx'));

/** True while the Liquid Glass look is on (the kit's glass is drawn only there). */
export function useKitGlass() {
  useStore((s) => s.settings.ui); // re-render when the look changes
  return typeof document !== 'undefined' && document.documentElement.dataset.ui === 'liquid';
}

/**
 * The liquid-glass kit's own glass (WebGL, from turboengine-extras liquid-kit-react) as the first child of a host marked `data-glass-host`.
 * Draws nothing outside Liquid Glass; without WebGL2 the host keeps its CSS look.
 */
export function KitGlass() {
  return useKitGlass() ? <Suspense fallback={null}><Layer /></Suspense> : null;
}
