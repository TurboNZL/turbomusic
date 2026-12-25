# Blood

A trial of [Blood](https://github.com/anomalyco/blood) on real rules. `ratings/` is TurboMusic's rating system written in Blood: the Elo model (`packages/core/src/elo.ts`) and the preference model the app uses by default (`packages/core/src/preference.ts`).

**No app uses it.** Blood is pre-alpha (pinned here to 0.0.22), so it only has to agree with the app. `.github/workflows/blood.yml` checks that and is separate from the build: when it fails, releases go on.

- The answers to match are in `packages/core/test/ratings.vectors.json`: made-up libraries, votes in and ratings out, as plain data that any language can read. The app's own tests check the same file. The planned Rust core has to give the same answers.
- After a deliberate change to the rules: `UPDATE_VECTORS=1 pnpm --filter @turbomusic/core test`, then change the Blood rules to match, or leave its check red until someone does.
- Blood 0.0.22 has no `exp`, `ln` or `pow`; `ratings/calc.blood` has them.

Run it (needs Blood 0.0.22 and Clang 16 or newer):

```sh
cd blood/ratings
blood test
blood build ratings.main -o /tmp/ratings
/tmp/ratings ../../packages/core/test/ratings.vectors.json
```
