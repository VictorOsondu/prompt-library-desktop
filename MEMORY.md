# Project Memory

Last updated: 2026-10-20

This is durable project context for future maintainers and coding agents. It
records decisions that should survive individual work sessions. `ROADMAP.md`
remains the source of truth for planned work; this file explains why the current
system looks the way it does.

## Product decisions

- The product is **Prompt Library Desktop**, a provider-neutral, open-source,
  offline-first app for individual use.
- The primary audience is non-technical. Normal installation, first use,
  backups, recovery, and maintenance must not require a terminal.
- Libraries are local and private by default. Accounts, sign-in, cloud sync,
  required API keys, and community features are out of scope.
- No third-party prompt pack is bundled. A previous pack was removed because
  its reuse rights were not established. The starter pack that ships now is
  original to this project; prompts.chat was reviewed as a source and rejected
  on quality rather than licence (its data is CC0 1.0). Future third-party
  content still needs explicit license review and attribution before inclusion.
- The project remains MIT licensed and preserves upstream attribution in
  `NOTICE` and repository history.
- Official installers must not be described as signed or production-ready until
  signing, notarization, checksums, and clean-machine installation are verified.
- Release decision (2026-10-20): the project has no Apple Developer ID or
  Windows code-signing credentials. Keep generated installers unsigned and
  any release in draft; do not imply that a draft is a verified public release.
  Signing, macOS notarization, and signed automatic updates remain pending
  credentials. Before publishing, verify installation,
  launch, upgrade, recovery, and uninstall on clean machines on both platforms.

## Current architecture

The application uses Tauri v2 with a Rust backend and framework-free HTML, CSS,
and JavaScript frontend.

- Application identifier: `com.promptlibrary.desktop`. Keep it stable to retain
  the existing operating-system data directory.
- Main data file: `library.sqlite3` in Tauri's application-data directory.
- Legacy source: `data.json`. It is migrated once when no SQLite database exists
  and is deliberately left in place.
- Attachments: `images/`, stored under SHA-256 content-derived filenames.
- Automatic backups: ten rotating complete `backups/backup-*.promptlibrary.zip`
  snapshots. Older JSON snapshots remain readable only when all referenced
  images still validate in the live attachment directory.
- Portable backup: format version 1, normally named
  `Prompt-Library-Backup-YYYY-MM-DD.promptlibrary.zip`; it contains one
  `library.json` envelope plus referenced files under `attachments/`.
- Recovery artifacts: preserved damaged databases and attachment copies live in
  a timestamped recovery location under application data.

The Rust backend is partially modularized:

- `src-tauri/src/storage.rs` owns SQLite persistence, schema creation, legacy
  migration, integrity checks, automatic backups, portable backup/restore, and
  recovery preservation.
- `src-tauri/src/attachments.rs` owns image decoding, validation,
  content-addressed storage, deduplication, corruption repair, and safe cleanup.
- `src-tauri/src/lib.rs` still owns models, application state, Tauri commands,
  settings, windows, tray behavior, and plugin setup. Further command/module
  splitting remains planned.

The frontend is still centered on `renderer/app.js` and a large accumulated
`renderer/styles.css`. New pure behavior is extracted into small UMD/CommonJS
modules so Node can test it without browser tooling:

- `renderer/onboarding.js`: first-run empty-state and editor copy models.
- `renderer/templates.js`: ordered, case-insensitive `{{variable}}` discovery,
  readable field labels, and substitution at copy time.
- `renderer/escape.js`: HTML escaping that is safe in attribute position.

Script order in `renderer/index.html` matters: pure modules load before
`app.js`. The quick-save window creates prompts but does not copy them, so prompt
variable resolution currently belongs only to main-window copy actions.

## Data and recovery invariants

- Database writes replace the logical library in a SQLite transaction.
- Startup must surface a recovery screen when the database cannot be safely
  opened. It must never silently seed sample data or overwrite corruption.
- Integrity checks cover SQLite integrity and foreign-key relationships.
- Starting fresh after a startup failure preserves the existing database and
  attachments first.
- A portable restore from startup recovery validates the archive before moving
  the damaged database. Restore uses a journal to roll back a crash between
  database and image replacement. If recovery is interrupted after preservation,
  the next launch shows recovery instead of initializing a new library or
  migrating an old `data.json`.
- Portable restore is staged and fully validated before touching live data. It
  creates and verifies a complete safety backup when replacing a healthy
  library; during startup recovery it preserves the damaged database and
  attachments. A restore preview shows counts and missing images, and the
  selected file is bound to the confirmation by its SHA-256 digest. An
  incomplete archive requires an explicit restore choice.
- Archive validation rejects traversal paths, unexpected or duplicate entries,
  unreferenced attachments, invalid model relationships, oversized content, and
  unsupported versions.
- Accepted image types are PNG, JPEG, GIF, WebP, and BMP. Each image is limited
  to 25 MB and 40 million pixels and must decode successfully.
- Clipboard images are checked for pixel count and RGBA buffer length before
  PNG encoding, without cloning the entire buffer first. Encoded PNG output is
  also capped at the attachment byte limit.
- One prompt may reference at most 50 images and 100 tags. Imported libraries
  are limited to 2,000 folders and 20,000 prompts. The file picker accepts at
  most 20 images and 50 MB in one selection.
- Canceled edits and deletions clean up only attachment files that are no longer
  referenced anywhere in the library.

## Implemented user experience

- New users start with an empty `My Prompts` folder, a clear
  **Create Your First Prompt** action, a restore option, and an explicit local
  privacy message.
- Prompt name and text are primary. Tags and reference images are progressively
  disclosed.
- Prompt creation has inline validation, plain-language feedback, modal focus
  trapping/restoration, and keyboard save/cancel behavior.
- Prompt text can contain reusable fields such as `{{client name}}`. Copy buttons
  become **Fill & Copy**, collect each unique field, substitute all occurrences,
  and copy without saving the temporary values. A maximum of 50 unique fields
  protects the UI from pathological prompts.
- Backup, restore, startup recovery, and library-health controls are available
  in the interface.
- An optional starter pack of 24 original prompts across Personal, Work, and
  Organisation is offered on the first-run screen and in Settings. The library
  still starts empty; nothing is added without the user choosing it. Adding is
  idempotent by folder and prompt name, so it never duplicates or overwrites an
  edited prompt.
- Settings can clear the library for a fresh start. It preserves the existing
  database and attachments into the recovery folder first, so it is a reset the
  user can walk back from rather than a delete.
- Autostart is opt-in. The main window can hide to the system tray, and the
  configurable global shortcut opens the quick-save window.

## Security posture

- Renderer capabilities are intentionally narrow; there is no generic renderer
  shell or filesystem permission.
- Asset-protocol access is scoped to application attachment files.
- CSP allows local scripts and limits images to local asset/data/blob sources.
  Inter is bundled in `renderer/fonts/`, and the Google font hosts have been
  removed from the CSP, so the app makes no network requests at all. The
  offline-first claim is now literally true; do not reintroduce a remote asset
  without changing that claim everywhere it appears.
- Values that reach the renderer inside HTML attributes are escaped through
  `renderer/escape.js`. The obvious DOM implementation of escaping (assign
  `textContent`, read back `innerHTML`) follows the serialization rules for text
  nodes and never escapes quotes, so it is unsafe in attribute position; that
  was a real injection path via a crafted backup archive. Restore additionally
  rejects markup in identifiers and attachment names, and repairs cosmetic
  values rather than failing a recoverable library.
- Only one instance may run. Closing the window hides to the tray and autostart
  can launch the app hidden, so a second launch would otherwise start a process
  holding its own copy of the library, and saving rewrites every folder and
  prompt from memory. `tauri-plugin-single-instance` is registered first, before
  any state is built.
- CSP still needs a later review alongside stylesheet modularization and removal
  of any remaining inline-style requirements.

## Test baseline

As of this update, the normal suite contains:

- 13 Node tests for onboarding, prompt-variable behavior, HTML escaping, and
  release checksum generation.
- 40 Rust tests covering SQLite initialization/migration, backup/restore,
  integrity/recovery, attachment validation/cleanup, rejection of markup in
  restored identifiers and attachment names, and starter-pack merging.

Expected clean handoff commands:

```bash
npm run check
npm test
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git diff --check
```

`npm run check` also verifies that the version matches across `package.json`,
`Cargo.toml`, and `tauri.conf.json`, and that no new conflicting layout
declaration has been added to `styles.css`.

`npm run check:layout` renders the window and asserts the chrome fits its column
from the 800px minimum up. It needs Playwright, which is deliberately not a
project dependency; CI installs it for that job alone so the app itself builds
with no npm dependencies.

CI runs the version/CSS/format/syntax checks and the layout check on Ubuntu,
locked Rust plus Node tests and clippy on macOS and Windows, and a RustSec audit.
The release workflow gates draft installers on those checks, generates
checksums and a CycloneDX inventory, and smoke checks installation bundles.
Full clean-machine launch and accessibility audits, plus signed release
verification, remain unfinished.

## Known debt and next decision points

- Portable restore replaces the library. Import preview plus merge/duplicate/
  replace modes remains a high-value safety and usability improvement.
- `lib.rs`, `app.js`, and especially `styles.css` need further modularization.
- Search lacks AND/OR tag filters and `Cmd/Ctrl+K` command/search access.
- Destructive actions do not yet offer undo.
- Accessibility has improved but has not received a complete automated and
  manual screen-reader/keyboard audit.
- `styles.css` carries 57 selectors that declare the same layout property more
  than once in the same context, where only source order decides the winner.
  They are frozen in `renderer/styles.conflicts.json` so the check fails on new
  ones; shrinking that baseline is the real fix and is worth doing while
  modularizing the stylesheet.
- `now_iso()` in `lib.rs` hand-rolls date arithmetic from epoch seconds. The
  leap-year and month-rollover logic is correct, but it is 60 lines that a date
  crate would replace, and it is UTC-only, so displayed timestamps are not local
  time.
- Saving rewrites every folder and prompt on each change. Mutations are now
  serialized across windows so overlapping writes cannot lose an edit, but a
  save and complete automatic archive remain O(library) work. Incremental
  persistence is still needed for very large libraries.
- Official distribution still needs signing, notarization, automatic updates,
  and clean-machine testing. Unsigned builds trigger Gatekeeper and SmartScreen
  warnings, which is the most likely source of early bug reports.

When one of these changes materially, update this file rather than appending a
session log. Keep the memory concise, current, and decision-oriented.
