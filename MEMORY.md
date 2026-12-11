# Project Memory

Last updated: 2026-11-23

## Resume checkpoint — 2026-11-10

The user requested a pause and documentation handoff. Resume from
[`docs/readiness/resume-handoff.md`](docs/readiness/resume-handoff.md), which
records the last validated source, artifact distinction, remaining engineering
work and environment options. No test environment or subscription has been
selected or provisioned. Production readiness remains provisional at 6.6/10;
native acceptance, remote CI, publisher trust and user trials remain open.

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
  Windows code-signing credentials. Keep generated installers without publisher signatures and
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
- Portable mode (Windows only): when `portable.txt` sits beside the executable,
  `src-tauri/src/portable.rs` redirects the data directory to `data\` next to
  it, with the WebView2 profile in `data\webview`. An unwritable folder is a
  hard startup error; the app must never fall back to the per-user directory,
  because that would open a second, empty library. The static asset scope is
  unchanged; the portable `images` folder is allowed at runtime.
- Quick copy window (label `quickcopy`, `renderer/quickcopy.*`): opened by a
  tray left-click (anchored to the icon via `src-tauri/src/quickcopy.rs`) or a
  second global shortcut; right-click shows the tray menu, Windows double-click
  opens the main window. It hides on blur instead of closing. Its shortcut is
  the `quickcopy_shortcut` settings row; `""` means off. Defaults differ by
  platform (`Command+Shift+Space` on macOS, `Control+Alt+Space` elsewhere)
  because `Cmd+Option+Space` is Finder search and `Ctrl+Shift+Space` selects
  all in Excel. The two shortcuts may never share keys; after a restore quick
  copy is released first so swapped preferences resolve, and quick save wins.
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
- `src-tauri/src/bounded_io.rs` caps file reads before allocation and while
  reading, including legacy/recovery JSON, journals, image picks and stored images.
- `src-tauri/src/archive_safety.rs` bounds physical ZIP/ZIP64 directory entries
  and rejects duplicates before the name-indexed ZIP decoder allocates metadata.
- `src-tauri/src/backup_selection.rs` owns bounded, private restore selections.
  Preview and restore read the same copy; cancellation/drop removes it, and
  startup removes recognizable abandoned copies after single-instance ownership.
- `src-tauri/src/attachments.rs` owns image decoding, validation,
  content-addressed storage, deduplication, corruption repair, and safe cleanup.
- `src-tauri/src/storage/recovery_inventory.rs` owns bounded retained-copy
  discovery, raw/legacy-to-portable preparation and explicit retention. Renderer
  IDs resolve through backend-only entries; paths/stamps never deserialize from
  renderer input. Contents/counts are verified on explicit preview, not guessed
  from names or list metadata. Preserved database/image pairs require an explicit
  image-source choice. Raw databases are inspected only through private copies.
- Retained-copy names `kept-*` and `converted-*` identify separately saved current
  copies and prepared recovery archives; both use the existing portable v1 format
  and stay outside automatic rotation. A cancelled replacement keeps a prepared
  portable archive; its private restore selection is still released.
- Removal uses a one-use review token plus a fresh content digest; it requires
  another complete non-rotating portable copy in the app-owned backup/recovery
  folders, not a rotating automatic backup.
  It refuses pending restore journals, unsafe directory scans and symlinks.
  A reviewed entry is renamed to `.removal-pending-<uuid>-<original>` and rechecked
  before deletion; interrupted/failed removals stay discoverable. Parent directory
  sync brackets destructive work where supported. Only explicitly selected
  retained material is removed; live DB/images and data.json are excluded.
- Inventory is capped at 4,096 entries and 100,000 files per image folder. Removal
  and preparation are capped at 512 MB per copy. Unknown entries are counted but
  excluded from byte totals and operations. Oversized/unsafe retained material
  stays untouched; broader forensic recovery remains support work.
- `src-tauri/src/operations.rs` owns actual shortcut registration status and
  register-before-unregister replacement. Saved preferences are distinct from
  active/fallback/unavailable/uncertain OS registration; uncertain rollback
  requires a restart before further shortcut changes.
- `src-tauri/src/support.rs` owns a strict 12-field diagnostics allowlist and
  private, staged report export outside the library tree. Preview tokens bind
  saving to the exact backend report; renderer content is never accepted as
  report data. Recovery reports use null counts, not placeholder library counts.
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
- `renderer/recovery.js`: pure retained-copy guidance and validated summary copy.
- `renderer/operations.js`: pure shortcut/health status copy. Settings and recovery
  provide offline help; the optional support modal previews exact report contents.
  Runtime warnings refresh after mutations and when Settings opens; they are
  session status, separate from backed-up user preferences. Cleanup retry uses
  the existing readiness and reference checks, and only scans orphaned
  content-addressed files; unknown/legacy files remain preserved by design.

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
  incomplete archive requires an explicit restore choice. The external source
  is rechecked before confirmation is applied, but the actual restore consumes
  the private snapshot so a later external change cannot alter restored bytes.
- Archive validation rejects traversal paths, unexpected or duplicate entries,
  unreferenced attachments, invalid model relationships, oversized content, and
  unsupported versions.
- Attachment filenames obey Windows path/device restrictions on both platforms,
  including rejection of drive-relative paths and alternate data streams. Archive
  reads are bounded independently of declared ZIP sizes. Case-alias image names
  are rejected and staged image creation is exclusive to avoid filesystem aliases.
  Export checks both expanded data and completed ZIP size, including overhead,
  before replacing any destination. Export also validates the restore model;
  unsafe aliases or background normalization that would orphan archive entries
  stop publication. Existing directories are never replaced.
- Accepted image types are PNG, JPEG, GIF, WebP, and BMP. Each image is limited
  to 25 MB and 40 million pixels and must decode successfully. GIF/APNG/WebP
  animation frames are decoded sequentially with a 200-frame and 80-million
  cumulative decoded pixel cap; later-frame corruption cannot pass first-frame
  validation. Rejected input never replaces existing attachment files.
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
- Settings can clear the library for a fresh start. It first creates and verifies
  a complete `before-clear-*.promptlibrary.zip` in recovery/, outside automatic
  backup rotation, and stops if that fails or any image is missing. Raw database
  and attachment preservation remains in place. The Restore backup picker starts
  in recovery/ so the user can restore the portable safety copy within the app.
- Normal library and attachment mutations are serialized and blocked during
  recovery, including attachment cleanup. Failed replacement/rollback rechecks
  storage before allowing more commands; pending restore journals prohibit reload
  into a working state. Main-window command errors check status and reveal recovery. If a failed save cannot reload persisted
  data, the app requires recovery before accepting more mutations.
- Restore/reset completion does not depend on OS shortcut availability. A conflict
  attempts the default shortcut and logs failure while preserving the saved preference.
- Editor and Quick Save submissions are guarded against overlapping calls, including
  keyboard shortcuts. The editor cannot cancel/discard attachments during its save.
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

- 46 Node tests for onboarding, variables, HTML escaping, draft/media behavior,
  Quick Save concurrency/failure, dependency/tooling policy, source fingerprints,
  release checksums and assembled-asset verification.
- 132 Rust tests (plus two ignored fixtures invoked explicitly by crash matrices
  and performance probes) covering SQLite initialization/migration, backup/restore,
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

`npm run check:layout` renders the window, checks pagination/focus/concurrency,
restore cancellation and recovery transitions from the 800px minimum up. Browser
tooling lives in `tools/browser/package-lock.json`, excluded from the app bundle;
CI uses `npm ci --prefix tools/browser --ignore-scripts`. Workflows use verified
commit pins and exact Node/Rust/CLI versions; `scripts/tooling-pins.json` plus
`check-tooling.mjs` enforce coordinated updates. `.node-version` and
`rust-toolchain.toml` are the developer runtime baseline. Dependabot proposes
GitHub Actions, Cargo and browser-tool updates without auto-merging them.

Storage tests terminate child processes at 28 real restore/reset/migration/save/removal
checkpoints and verify restart preservation. Scoped I/O injection covers rollback
and copied attachments; these hooks exist only in test builds. Reset rollback
removes a replacement database before renaming the preserved original (required
on Windows), and preservation/migration directories and copied files are synced.
These checks establish process-crash behavior, not physical power-loss assurance.

CI runs the version/CSS/format/syntax checks and the layout check on Ubuntu,
locked Rust plus Node tests and clippy on macOS and Windows, and a RustSec audit.
The release workflow gates draft installers on those checks, generates
checksums and a CycloneDX inventory, and smoke checks installation bundles. Draft assembly uses
`check-release-assets.mjs` to verify downloaded installer hashes, exact asset
inventory, release-version/architecture filenames, basic CycloneDX contents and
the clean audit's exact lockfile hash before upload. The macOS smoke check verifies
both universal architectures, app version and bundled license resources. These
checks do not establish native acceptance or notice/SBOM completeness.
`release-source.mjs` resolves the tag once, checks push-event identity, exact
version and main ancestry, and emits the commit for every downstream checkout.
A retained release-source.json binds tag object, commit, version and lock bytes.
Assembly validates it against its checkout and checks the remote tag immediately
before/after draft creation, including annotated tags. A moved/deleted tag or API
failure stops the run; any already-created draft stays unpublished for review.
This detects movement at those checks, not an atomic lock on remote tags.
Full clean-machine launch and accessibility audits, plus signed release
verification, remain unfinished.

## Operational readiness tracking

`OPERATIONAL_READINESS_PLAN.md` is the implementation sequence. Current evidence
and remaining native/platform gaps live in `docs/readiness/acceptance-matrix.md`,
with defects/dependencies in `docs/readiness/defect-register.md`. Capture the
scoped dirty source fingerprint using `npm run readiness:snapshot` (or run the
Node script directly when redirecting JSON). Core automated passes are not
installer, screen-reader, signing or clean-machine acceptance evidence.

## Known debt and next decision points

- Portable restore replaces the library. Import preview plus merge/duplicate/
  replace modes remains a high-value safety and usability improvement.
- `lib.rs`, `app.js`, and especially `styles.css` need further modularization.
- App commands are not permission-gated per window (no app manifest in
  `build.rs`), so the quick save and quick copy windows can call any command.
  Quick copy only calls read, clipboard and window commands by convention.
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


## Operational UX verification (2026-11-09)

Health checks now decode every referenced image within existing image limits,
report damaged/unreadable images separately from missing ones, and never modify
files. Full health checks run on blocking workers behind the library coordinator;
representative native latency/memory budgets remain pending (readiness Phase 5).

Settings, recovery and support have scoped keyboard navigation; Settings restores
focus to its permanent button when a resolved warning hides the original opener.
Recovery cards scroll at minimum height. Browser fixtures exercise these flows
without opening the real library. Native shortcut conflicts, dialogs, screen
readers, platform installers and non-technical user trials remain unverified.


## Recovery inventory verification (2026-11-09)

Settings and startup recovery now expose retained-copy inventory, selected
preview/restore, explicit raw image pairing and reviewed removal. Heavy inventory,
preparation and removal work runs on blocking workers behind the existing mutation
lock; other synchronous commands/overall scale budgets remain Phase 5 work.
Two additional actual subprocess exits exercise removal before/after quarantine,
bringing the crash matrix to 28 scenarios. Local unit/browser evidence is separate
from pending native Windows file-lock, screen-reader and real-dialog validation.


## macOS resource sealing (2026-11-09)

Tauri's previous default left the app with only the executable's linker signature;
strict bundle verification failed because Info.plist/resources were unsealed.
`bundle.macOS.signingIdentity` is now `-`, the official ad hoc pseudo-identity,
so ordinary builds seal the complete bundle without publisher credentials.
Release DMG inspection enforces `codesign --verify --deep --strict` after copying
the app. This is local integrity verification, not Developer ID, notarization,
Gatekeeper acceptance or clean-machine testing. Windows remains unsigned and
macOS remains without a trusted publisher; releases stay drafts.


## Performance and asynchronous operations (2026-11-09, batch 5)

All stateful Tauri library commands now run on blocking workers through
`library_worker`; window controls stay on the native event path. The single
mutation coordinator still serializes writes. Folder/settings/status/health
reads join that coordinator so an uncommitted in-memory mutation cannot leak
through concurrent workers. Saves still rewrite the library and take a complete
snapshot synchronously on the worker; incremental persistence, revisions and
separate snapshot cadence remain planned, not implemented.

SQLite schema migration 2 adds `idx_prompts_folder_id`. Schema creation and
migration markers commit atomically, with idempotence and injected rollback
preservation tests. Repeated inserts reuse prepared statements. Attachment
validation keeps at most 2,048 positive SHA-256 decode proofs in memory; actual
bytes are freshly hashed on every validation. The cache stores no image pixels,
paths or failures, and never replaces extension/hash checks.

`image_previews.rs` produces static 256-pixel PNG data URLs using a single native
decode mutex; it creates no preview files and changes no asset permissions.
Original bytes, actual decoding, content hash and paths are validated before
previewing. `renderer/media.js` bounds concurrent preview IPC to two and waiting
work to 512, skips obsolete views and discards late results. Cards show three
previews plus an editor link; editor previews are lazy too. Offscreen views drop
image sources. Full originals open explicitly in a keyboard-contained dialog.
Image import results contain filenames only rather than full original data URLs.
Grid rows use content height to prevent large folders clipping card controls.

Pending editor/Quick Save/Settings operations freeze their inputs and reject
repeated submits. Image imports and stale-result cleanup share one queue;
generation checks isolate closed/replaced editors. FileReader size/error/abort
checks settle loading state without losing draft text. Native integration,
startup/peak-memory profiling and cross-window stale-edit revisions remain gates.

Repeatable `measure:storage` and `measure:renderer` runners use synthetic private
fixtures, source identities and preliminary distributions. The ignored release
performance probe is deliberate, distinct from the crash-test child fixture.
See batch-5 evidence for measurements, full validation and remaining budgets.

Contextual card actions and image-removal buttons now reveal on keyboard focus
within their container as well as hover, with browser visibility regressions.

Dialog entry focuses immediately; delayed autofocus timers were removed because
they could steal focus after the user selected another field. Quick Save only
sets initial focus when the user has not already focused a control.


The image fixture initially missed the 500 ms save budget. The locked sha2 0.10.9
uses its software backend on ARM by default; its official `asm` feature now enables
runtime-detected ARM SHA instructions with a software fallback. This is scoped to
aarch64 target dependencies, with sha2-asm 0.6.4 (MIT) added to Cargo.lock. Windows
x64 and Intel macOS feature graphs retain default/std without asm. Independent
SHA-256 vectors cover block boundaries and 25 MB inputs; stored hashes, archive
bindings and validation rules are unchanged. See final batch-5 measurements;
pre-acceleration misses are preserved separately.

Editor image inputs stop at the existing 50-image limit before extra reads or
native imports. Oversized picker results are discarded without altering the
current draft; closed editors stop walking dropped-file lists.


## Security dependency remediation (2026-11-10, batch 6)

A fresh official RustSec snapshot (d9cb059f3217db87aeccd190b81eaffe8cc29cb9)
found nine vulnerability entries. Direct dependencies now use rusqlite 0.41.1
with libsqlite3-sys 0.39.1 / bundled SQLite 3.54.1 and ZIP 9.0.0. Targeted parent
updates select quick-xml 0.41 through plist/Wayland; anyhow, Tokio, rand 0.8 and
two previously yanked dependencies were also updated. No whole-graph update or
vulnerability ignore list was used. SQLite counts now read signed integers with
checked size conversion; ZIP filename decoding is fallible and errors preserve
the library. Physical archive preflight and all existing bounds remain.

Storage schema remains version 2 and portable format remains version 1.
`storage/compatibility_tests.rs` embeds original synthetic fixtures made using an
independent SQLite 3.51.3 engine and Python stdlib ZIP/PNG generation. It proves
old data can be read/migrated/saved and preserves original bytes on migration or
truncated archive failure. Fixtures and generators are test-only.

The pinned cargo-audit CLI replaces the action wrapper. CI retains lock/database
hashes and evaluates all warnings using exact IDs, packages and versions plus
macOS arm64/Intel and Windows x64 feature graphs. GLib and Linux-only warnings
must remain inactive; Rand 0.7 must have its log feature disabled. Six framework
CSS/URL Unicode/hash maintenance warnings remain explicit, with reviews expiring
2026-12-10. Unknown/changed/expired warnings fail; no vulnerability is excepted.
Daily scheduled runs execute only the dependency audit job. CI no longer grants
checks-write permission or passes a check-writing token to an audit action.

The initial registry/yanked scan had timeouts. Advisory-only checks use an
independently identified clean official snapshot; known yanked versions are
banned, but complete registry health is not claimed. Full native platform/installer
and accessibility acceptance, performance budgets and final third-party notice/
SBOM review remain gates. LICENSE and NOTICE are now bundled as license resources;
NOTICE preserves upstream credit and includes the new sha2-asm MIT notice.

Workspace New/Search/Sidebar shortcuts are suppressed while any editor dialog is
active, preventing accidental draft replacement and focus behind the dialog.
Control and Command variants are covered by browser regressions.


## Preservation and concurrent edits (batch 6 continuation)

`storage/schema_validation.rs` validates a bounded exact catalog before integrity,
load, raw-copy counts and writes. Only shipped schema 1/2 shapes are supported;
missing folder index is repaired transactionally. Unknown tables, triggers, views,
changed constraints and future migration markers are preserved for recovery.
SQLite SQL/column/value limits bound hostile schemas while allowing bound prompt
text. Appearance numbers normalize finite defaults/ranges before load/export;
archives serialize the validated model, preventing NaN/infinity from yielding
an unusable successful backup.

Missing databases plus prior backups/recovery material (or images without legacy
JSON) fail into recovery. Saves require an existing database. Recovery starting
fresh first renames automatic backups outside rotation; interrupted renames are
idempotent and preserve bytes. Normal Clear Library retains its separate safety
backup and rotation policy. Original data.json is discoverable as a read-only
recovery source, captured privately with the JSON limit and never removed.

Image stores reject linked/replaced directories before writes or cleanup. Cleanup
collects a complete bounded inventory before deleting anything. Setup still opens
recovery if the image directory is unusable. Retry Cleanup refuses to run while
either renderer draft owns pending images or image work.

`edits.rs` checks a detached expected prompt before update/delete; folder delete
checks the reviewed name and complete prompt-ID set under the mutation lock.
Rename compares its original name. `renderer/drafts.js` owns immutable baselines;
failed stale saves refresh committed rows while preserving the draft and dialog
focus. This is optimistic comparison, not a persistent revision protocol; native
cross-window acceptance remains pending.

Live database loads also bound each table's row count and cumulative stored text
bytes before collecting rows or applying migrations. Over-limit data stays intact
for recovery; this shares the 50 MiB content budget and 2,000-folder/20,000-prompt
limits, with a bounded settings count. SQL byte-length checks avoid returning large
text into the application before rejection. A focused regression covers rejection
and unchanged on-disk bytes.

Operation toasts now use neutral information styling and a polite atomic live
region for both outcomes. A newer notice replaces its hide timer.

Save transactions enforce the same aggregate read limits after inserting staged
rows and before commit. Oversized writes roll back rather than creating a library
that startup would reject; the previous database and backup remain unchanged.
