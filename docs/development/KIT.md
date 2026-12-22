# "The kit"

When the notes, the CLAUDE.md logs or the owner say **the kit**, this is what they mean: the **liquid-glass kit**, an open-source WebGL2 React component library by Bilal Abdullah Gürşen (MIT licence, copyright in `apps/web/src/kit/LICENSE`).

- Source: github.com/bilalgursen/liquid-glass. Docs and registry: liquidglass.onemorethink.dev (the engine's code calls it `olt`, from "onemorethink").
- What it has: `GlassLayer` (glass buttons and bars drawn by a WebGL2 shader over a DOM snapshot of what is behind), `GlassPopup` (a menu or select list and the control that opens it are one gooey body of glass: the surface swells out of the anchor, a neck gathers and snaps, the rows arrive one after another, closing plays it backwards), the slider, the switch and the checkbox, and a dropdown menu built on the popup.
- It is NOT the dock's glass. The dock, the player bar and the side bar are the engine's own Liquid Glass (`themes/themes/liquid`, CSS `backdrop-filter` with an SVG displacement lens; the approved texture). The kit supplies the *fluidity* of popups and some controls. The aim for the Add button is the dock's glass texture, tinted red, moving the way the kit's popup moves.

## Where its code is
| Where | What |
|---|---|
| `apps/web/src/kit/` (TurboMusic) | the kit's own files copied verbatim (`glass-popup.tsx`, `glass-layer.tsx`, `glass-dropdown-menu.tsx`, `engine.ts`, `dom-snapshot.ts`) and `LICENSE`; `kit/adapters/KitAddMenu.tsx` and `KitGlassLayer.tsx` are TurboMusic's glue (the Add menu in Settings > Appearance's kit test). |
| `turboengine/themes/engine/src/effects/olt/{glass,popup,slider}` | the **ports**: the same code converted from React to plain TypeScript (no React), so every app that takes the engine gets it. `effects/glassPopup.ts` and `effects/glassControls.ts` are the glue (opt-in with `data-popup="kit"`, Liquid Glass Real). |

## The rule that came out of it
The owner's experience: the best results came from **a proper port of the kit's own code into our language**, not from imitating it. So: read the kit's file, convert it faithfully (React state to plain variables and events, keep its maths and timings), keep the licence and credit, and note any deliberate change. Do not redraw its effects from screenshots. When something about the kit is described as "vague" in a note, point at this file.

## Open work (22 Dec 2026)
The Add button is red, translucent glass (`data-glass-cover` 0.5 on the kit popup) but not yet the dock's glass tinted red. The owner approved the dock texture on 22 Dec (build 12.146: "I am happy with how that clear glass texture looks") and asked for exactly that: the dock's clear glass, tinted red, with the kit popup's fluid motion.
