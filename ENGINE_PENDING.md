# Engine changes that need a decision

The engine moved 3cc5a5b -> 134b8e6. The pin was not moved because of the files below.

## New in the engine, not added (their folder does not exist here, or --add-new was not used)
- `feedback-toolbar/apps/android/feedback/src/main/kotlin/turbonzl/feedback/Feedback.kt`
- `feedback-toolbar/apps/android/feedback/src/main/kotlin/turbonzl/feedback/Session.kt`
- `feedback-toolbar/apps/android/feedback/src/test/kotlin/turbonzl/feedback/SessionTest.kt`

If this app does these differently on purpose, list them under `syncIgnore` in `.turboengine.json` (`module/file`, `*` allowed) and they stop appearing.

See what changed: `node scripts/engine-diff.mjs . --show` from an engine checkout (or `git diff 3cc5a5b 134b8e6 -- core/ optional-modules/ leaving/` in the engine). Merge by hand, then run `engine-sync.mjs --write` again.
