# Repository Agent Guide

This file contains operating instructions for coding agents working in this
repository. Read it together with `MEMORY.md` and `ROADMAP.md` before changing
the application.

## Product contract

Prompt Library Desktop is a private, offline-first desktop application for
non-technical users. Optimize for obvious installation, plain-language UI,
safe local storage, and low-maintenance operation.

- Do not require an account, cloud service, API key, terminal, or configuration
  file for normal use.
- Do not bundle third-party prompt packs unless their license and attribution
  have been explicitly reviewed and recorded. The library still starts empty;
  the starter pack in `src-tauri/src/starter.rs` is original to this project and
  is only ever added when the user asks for it, from the first-run screen or
  from Settings. Keep it that way: no prompt should appear without a choice.
- prompts.chat was reviewed as a source. Its prompt data is CC0 1.0, so reuse
  would be permitted, but its entries use dated roleplay framing, contain
  grammar errors and template artifacts, and use no variables, so nothing was
  copied. Recorded here so the review does not have to be repeated.
- Keep medical, legal, and financial advice prompts out of the shipped pack.
- Keep branding descriptive and provider-neutral. Do not rename the product to
  imply affiliation with an AI vendor.
- Preserve the MIT license, upstream attribution in `NOTICE`, and Git history.
- Treat macOS and Windows as supported release platforms.

## Read before editing

- `MEMORY.md`: durable decisions, implemented architecture, and known debt.
- `ROADMAP.md`: planned and completed product work.
- `README.md`: public-facing behavior, build instructions, and release process.
- `src-tauri/tauri.conf.json`: identity, CSP, bundle settings, and asset scope.
- `src-tauri/src/storage.rs`: persistence, migration, backup, and recovery rules.
- `src-tauri/src/attachments.rs`: attachment validation and cleanup rules.

The worktree may contain user changes or work from earlier agents. Inspect
`git status` and relevant diffs first. Never discard or rewrite unrelated work.

## Architecture map

- `renderer/index.html`: main-window structure and dialogs.
- `renderer/styles.css`: current shared stylesheet. It contains accumulated
  overrides; make narrow additions and check the final matching declarations.
- `renderer/app.js`: main-window state, rendering, events, and Tauri commands.
- `renderer/onboarding.js`: pure first-run/editor copy models with Node tests.
- `renderer/templates.js`: pure `{{variable}}` parsing and filling with Node tests.
- `renderer/quicksave.*`: compact global-shortcut save window.
- `src-tauri/src/lib.rs`: application state, Tauri commands, windows, tray, and
  plugin setup.
- `src-tauri/src/storage.rs`: SQLite, legacy migration, automatic and portable
  backups, integrity checks, and recovery.
- `src-tauri/src/attachments.rs`: content-addressed image storage and cleanup.
- `src-tauri/capabilities/default.json`: webview permissions.

Frontend logic that can be pure should live in a small renderer module exposed
to both `window` and CommonJS, following `onboarding.js` and `templates.js`.
This keeps behavior testable without adding a frontend framework.

## Non-negotiable data-safety rules

- Never silently replace, reset, or delete a library that fails to load.
- Preserve damaged databases and attachment directories before recovery.
- Keep writes transactional and validate SQLite integrity and foreign keys.
- Preserve `data.json` after legacy migration; it is a recovery source.
- Make a safety backup before replacing library data.
- Validate archive paths, sizes, entry counts, format versions, relationships,
  and attachment contents before a portable restore changes live data.
- Store accepted images by SHA-256 content hash. Validate actual decoded image
  content, not only an extension or claimed MIME type.
- Only delete attachment files after proving that the current library no longer
  references them.
- Do not change `com.promptlibrary.desktop` without an explicit data-migration
  plan; the identifier controls the operating-system application-data location.

Changes touching storage, restore, migration, recovery, or cleanup require
focused Rust tests for both the success path and preservation on failure.

## Security rules

- Keep the webview capability list and asset-protocol scope minimal.
- Do not grant generic shell or filesystem access to renderer code.
- Keep normal operation offline. Any future network feature must be optional,
  disclosed in the UI, and narrowly allowed by CSP.
- Treat filenames, archive entries, imported JSON, image bytes, prompt text, and
  renderer-generated HTML as untrusted input.
- Prefer DOM APIs or the existing `escapeHtml` helper for user-controlled text.
- Do not weaken size, count, path, decoding, or relationship validation merely
  to accept a problematic import.

## User-experience rules

- Write for users who do not know Tauri, JSON, databases, or prompt syntax.
- Lead with the common action and reveal advanced options progressively.
- Use plain-language errors that say what happened, whether data is safe, and
  what the user can do next.
- Preserve keyboard access, focus trapping/restoration, visible focus, dialog
  semantics, labels, and reduced-motion behavior.
- Never claim installers are signed, notarized, or available until the release
  artifacts and clean-machine tests prove it.
- User-facing backup and recovery must remain accessible in the app, not only
  through filesystem instructions.

## Validation commands

Run the smallest relevant checks while iterating, then all of these before
handing off a completed change:

```bash
npm run check
npm test
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git diff --check
```

`npm test` runs both Node frontend tests and the locked Rust test suite. For
release or installer changes, also run `npm run build` on the affected platform
and test the produced installer on a clean machine or VM.

Do not regenerate or hand-edit Tauri schema files casually. When configuration
or capabilities legitimately change them, review generated diffs for unintended
permission expansion.

## Documentation and handoff

- Update `README.md` when public behavior, installation, backup, recovery, or
  project structure changes.
- Update `ROADMAP.md` only when a listed outcome is genuinely complete.
- Update `MEMORY.md` when an architectural invariant, file ownership boundary,
  format version, product decision, or significant known limitation changes.
- Keep versions synchronized in `package.json`, `src-tauri/Cargo.toml`, and
  `src-tauri/tauri.conf.json` during a release.
- Do not create commits, tags, releases, or publish artifacts unless requested.

## Definition of done

A change is complete when its main and failure paths work, relevant tests cover
the behavior, accessibility and data preservation have been considered, the
full validation commands pass, and public or durable documentation is current.
