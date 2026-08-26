# Project Memory

Last updated: 2026-08-25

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
  its reuse rights were not established. Future content needs explicit license
  review and attribution before inclusion.
- The project remains MIT licensed and preserves upstream attribution in
  `NOTICE` and repository history.
- Official installers must not be described as signed or production-ready until
  signing, notarization, checksums, and clean-machine installation are verified.

## Current architecture

The application uses Tauri v2 with a Rust backend and framework-free HTML, CSS,
and JavaScript frontend.

- Application identifier: `com.promptlibrary.desktop`. Keep it stable to retain
  the existing operating-system data directory.
- Main data file: `library.sqlite3` in Tauri's application-data directory.
- Legacy source: `data.json`. It is migrated once when no SQLite database exists
  and is deliberately left in place.
- Attachments: `images/`, stored under SHA-256 content-derived filenames.
- Automatic backups: `backups/backup-*.json`, with ten rotating snapshots.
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
- Portable restore is staged and fully validated before touching live data. It
  creates a safety backup of the current library and rolls back attachment moves
  if replacement fails.
- Archive validation rejects traversal paths, unexpected or duplicate entries,
  unreferenced attachments, invalid model relationships, oversized content, and
  unsupported versions.
- Accepted image types are PNG, JPEG, GIF, WebP, and BMP. Each image is limited
  to 25 MB and 40 million pixels and must decode successfully.
- One prompt may reference at most 50 images; the file picker accepts at most 20
  images and 50 MB in one selection.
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
- Autostart is opt-in. The main window can hide to the system tray, and the
  configurable global shortcut opens the quick-save window.

## Security posture

- Renderer capabilities are intentionally narrow; there is no generic renderer
  shell or filesystem permission.
- Asset-protocol access is scoped to application attachment files.
- CSP currently allows local scripts and limits images to local asset/data/blob
  sources. Google-hosted font CSS/font requests are still allowed; bundling the
  font and removing this network dependency remains planned.
- CSP still needs a later review alongside stylesheet modularization and removal
  of any remaining inline-style requirements.

## Test baseline

As of this update, the normal suite contains:

- 6 Node tests for onboarding and prompt-variable behavior.
- 16 Rust tests covering SQLite initialization/migration, backup/restore,
  integrity/recovery, and attachment validation/cleanup.

Expected clean handoff commands:

```bash
npm run check
npm test
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git diff --check
```

CI runs formatting/frontend checks on Ubuntu and locked Rust tests on macOS and
Windows. Installer smoke tests, accessibility automation, dependency auditing,
and signed release verification are not implemented yet.

## Known debt and next decision points

- Portable restore replaces the library. Import preview plus merge/duplicate/
  replace modes remains a high-value safety and usability improvement.
- `lib.rs`, `app.js`, and especially `styles.css` need further modularization.
- Search lacks AND/OR tag filters and `Cmd/Ctrl+K` command/search access.
- Destructive actions do not yet offer undo.
- Accessibility has improved but has not received a complete automated and
  manual screen-reader/keyboard audit.
- Fonts are still loaded from Google, so first launch is not fully independent
  of third-party network resources.
- Official distribution still needs signing, notarization, checksums, an SBOM,
  automatic updates, and clean-machine testing.

When one of these changes materially, update this file rather than appending a
session log. Keep the memory concise, current, and decision-oriented.
