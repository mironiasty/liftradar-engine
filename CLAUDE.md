# Working in this repo

## Keep big files out of git

Every file committed stays in the history for good, and every clone, every app's CI, downloads it again. This repo
is public, so whatever goes in is out for good too.

- Don't commit a file over 1 MB without a reason the user agreed to. Before committing, check what you add:
  `git diff --cached --stat` and, for anything binary, its size.
- The core's fixtures (`shared/fixtures/`, ~90 MB) and the golden frames (`shared/golden/`) are the exception:
  the tests hold the core and the renderers to them. Change them only on a deliberate change to what the core
  makes (`npm run fixtures`, `npm run golden`), and keep new ones as small as the case allows (a short GPX file, a
  small frame).
- Don't commit what a script makes again: the core's builds (`core/target`), the bindings (`apple/build`,
  `android/build`), the WebAssembly (`web/src/core/wasm`), the viewer bundle, the package and the release's files
  (`dist/`). They go on a release (`tools/release.sh`), not in git.
- Sample GPX files (`shared/samples/`) are public examples: keep them few and small, and add no one's own rides
  without their say.
- Never rewrite history that others have pulled to remove a file without the user asking; once a big file is
  pushed, tell the user.
