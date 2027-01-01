# Engine changes that need a decision

The engine moved dd0849d -> f9deae2. The pin was not moved because of the files below.

## Edited here and changed in the engine (could not be merged by machine; the app's copy was left alone)
- `appearance/apps/web/src/fonts.css`

See what changed: `node scripts/engine-diff.mjs . --show` from an engine checkout (or `git diff dd0849d f9deae2 -- core/ optional-modules/ leaving/` in the engine). Merge by hand, then run `engine-sync.mjs --write` again.
