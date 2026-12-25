# Signal Desk

Read `docs/domain-model.md` first and use its words.

- Domain-driven layers: `domain` → `application` → `infrastructure` → shells. Never the other way.
- Write Rust for everything behind the window. Only `src/lib/tauri.ts` imports Tauri.
- Claude and the news guard may hold back a new position, never create one or block an exit.
- The screens follow the brand suite and the approved designs: compare both themes against them before calling a
  screen done.
- Test what you change. `npm run ci`, and fmt, clippy (warnings are errors) and tests in `src-tauri`.
- Before adding a dependency, tool or action, look up its latest version (registry or release page). Never write one from memory.
