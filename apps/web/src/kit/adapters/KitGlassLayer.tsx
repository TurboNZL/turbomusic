import { GlassLayer, GlassStyles } from '../glass-layer.tsx';

/** The liquid-glass kit's own glass under a card or a ring (the host carries `data-glass-host`; this must be its first child). */
export default function KitGlassLayer() {
  return <><GlassLayer material="clear" swell={false} /><GlassStyles /></>;
}
