# Operational acceptance matrix

Created 2026-11-09. Execution owner for repository work: Codex. Platform trial,
signing and release owners: project owner to assign. This is a working register,
not release approval. No real user library is used for automated tests.

Baseline HEAD: `247c1e6b5975694a755b3d11fba60565e21e9aff`; existing audit fixes
are uncommitted. Capture the exact candidate with
`node scripts/readiness-snapshot.mjs > docs/readiness/evidence/source.json`.
The manifest includes a SHA-256 of tracked content and new application/test/tooling
source, including dirty changes. It excludes generated evidence and unrelated
untracked root files, including user-owned `AGENT.md`. A new implementation change
invalidates prior candidate-wide sign-off; rerun affected tests and refresh evidence.

## Evidence rules

Execute [the native acceptance procedure](native-acceptance.md) in a disposable
account or VM and use [a separate results record](native-result-template.md) for
each platform/candidate. Its 21 journeys specify fixtures, expected observations,
failure handling and retesting; preparation alone does not verify any native row.

Every result records candidate source hash, date, environment, fixture, command
or journey, expected and observed behavior, and defect IDs. Packaged tests also
record artifact filename/hash, version, architecture, signature verification and
installer origin. Do not record credentials or private library contents.

Statuses: implemented = code exists; verified = stated test passed in stated
environment; pending = no current evidence; blocked = a named external dependency
prevents this particular check. Browser/Node/Rust evidence cannot mark native
installer or screen-reader checks verified.

Local environment: macOS 26.6.2 (25G83), arm64; Rust/cargo 1.96.0; Node 20.12.2.
This machine is not a clean-machine installation environment.

## Platform coverage

| Platform | Automated core tests | Native app journeys | Clean install/upgrade/recovery/uninstall | Accessibility | Dependency/owner |
| --- | --- | --- | --- | --- | --- |
| macOS arm64, local 26.6.2 | Re-run for each source candidate | Pending | Pending, clean environment needed | VoiceOver pending | Codex for local checks; native QA owner to assign |
| macOS Intel, universal artifact | Pending platform CI evidence | Pending | Pending | Pending | Intel environment/QA owner to arrange |
| macOS minimum declared 10.15 | Pending compatibility verification | Pending | Pending | Pending | Confirm supported toolchains/OS or explicitly revise support promise |
| Windows x64 | Pending platform CI evidence | Pending | Pending | Windows screen-reader checks pending | Windows machine/VM and QA owner to arrange |

## Data and security acceptance

| ID | Required result | Fixture/test evidence | State / owner |
| --- | --- | --- | --- |
| SAFE-01 | Damaged DB opens recovery, never resets or deletes originals | Corrupt DB; failed-save/reload; integrity/foreign-key tests | Verified locally in current automated suite / Codex |
| SAFE-02 | Recovery blocks normal mutations and attachment cleanup | Recovery placeholder + referenced files | Verified locally in current automated suite / Codex |
| SAFE-03 | Clear can be reversed entirely through the app | Full portable before-clear copy with images; failed copy preserves DB | Core regressions exist; native journey pending / Codex + platform QA |
| SAFE-04 | Restore crash leaves old/new complete library or explicit recovery | Existing commit-boundary fixtures; extend real process/fault scenarios | 26 subprocess interruption cases and scoped rollback/preservation failures verified locally; OS lock/power-loss cases pending / Codex |
| SAFE-05 | An oversized/malformed archive cannot replace live data | Archive overhead, CRC, duplicates, invalid paths, versions and size metadata | Expanded corpus verified locally; further resource/native scenarios pending / Codex |
| SAFE-06 | Confirmed restore consumes exactly the previewed bytes | Private snapshot + source replacement/missing/failed-copy fixtures | Verified locally; native journey pending / Codex |
| SAFE-07 | Attachments cannot alias or escape on supported filesystems | Windows reserved/stream/drive names, case aliases, extraction collisions | Verified locally; native journey pending / Codex |
| SAFE-08 | Limits reject starter overflow with no partial mutation | Both folder and prompt maximum fixtures | Both limits verified locally / Codex |
| SAFE-09 | Failed DB save reverts memory; failed snapshot preserves durable save | SQL failure; missing/blocked backup directory | Transaction rollback and backup-failure regressions verified locally / Codex |
| SEC-01 | Imported text is literal and capabilities remain narrow | Renderer sink/CSP/navigation review and hostile values | Prior escaping tests; complete native review pending / Codex |
| SEC-02 | Decoding rejects truncated/excessive/mismatched images safely | Byte/pixel bounds, hash mismatch, animation/decompression corpus | Full-frame GIF/APNG/WebP and cumulative resource-limit regressions verified locally; memory profiling/native matrix pending / Codex |
| SEC-03 | Normal operation is offline | Blocked-network native journeys + process traffic observation | Pending / platform QA |
| SEC-04 | Exact lockfile has current reviewed dependency audit | RustSec result attached to source candidate | Batch-6 patched lock has zero vulnerability entries and scoped warning reviews; remote CI and complete registry review pending / Codex + release owner |

## Functional and operational acceptance

| ID | Required journey/outcome | Evidence required | State |
| --- | --- | --- | --- |
| UX-01 | Empty first run → create → fill/copy; starter choice stays optional/idempotent | Browser/pure tests plus native journey | Partial automated coverage |
| UX-02 | Folder/prompt edit, move, search, sort, favorite and delete preserve data | Native journey + command regressions | Pending full coverage |
| UX-03 | Repeated save/cancel/failure preserves draft/images without duplicates | Editor and Quick Save regressions + native journey | Partial automated coverage |
| UX-04 | Main/Quick Save, restore/reset and stale edits remain consistent | Native cross-window test | Pending |
| UX-05 | Shortcuts, clipboard failures, tray, second launch and autostart work | Real OS checks including conflicts | Pending |
| A11Y-01 | All essential flows work by keyboard and screen reader | VoiceOver/Windows screen reader, focus/labels/announcements | Selected browser focus verified previously; native pending |
| UI-01 | Minimum widths, scaling, theme, contrast and reduced motion work | Browser widths + native display/window controls | Browser subset exists; native pending |
| OPS-01 | User can find retained copies, preview/restore and safely manage space | In-app recovery inventory/retention tests | Implemented within documented limits; batch-4 local regressions; native validation pending |
| OPS-02 | Persistent failures are actionable; help/version and safe local diagnostics exist | Settings/help UI and redaction tests | Implemented; Rust/Node/browser verification in batch 3; native dialog/user journey pending |
| PERF-01 | Proposed typical/large library budgets pass | Repeatable fixture/hardware timings and resource measurements | Baseline and candidate synthetic probes in batch 5; native startup/memory/soak budgets remain pending |
| BUILD-01 | Pinned tooling/actions and traceable source/artifacts | Fresh platform CI logs and source manifest | Source manifest, verified action/tool pins and browser lock implemented; local checks pass; remote platform CI pending |
| DIST-01 | Downloaded signed/notarized final artifacts verify | Artifact hashes/signature evidence/SBOM | Blocked on credentials and final artifacts |
| DIST-02 | Clean install, launch, upgrade, recovery and uninstall pass | Per-platform record using final installer | Pending environments/artifacts |
| DIST-03 | Manual update, rollback and support runbooks work | Tested prior-version/legacy migration fixtures and user instructions | Pending |
| UAT-01 | Non-technical users complete main/recovery/update tasks unaided | Controlled trial, proposed five working days, defects resolved | Pending trial owner/participants |

## Audit traceability

| Existing audit group | Acceptance rows |
| --- | --- |
| A1 filenames | SAFE-07 |
| A2 clear safety backup | SAFE-03, OPS-01 |
| A3 recovery guards | SAFE-02 |
| A4 failed save/reload | SAFE-01, SAFE-09 |
| A5 overlapping saves | UX-03, UX-04 |
| A6 shortcut after restore | UX-05, OPS-02 |
| A7 starter limits | SAFE-08 |
| A8 starter visibility/reset settings | UX-01, UX-03 |
| A9 bounded ZIP reads | SAFE-05 |

The remaining ROI items map to native acceptance/signing (DIST), supply chain
(BUILD/SEC-04), accessibility/diagnostics (A11Y/OPS), retention (OPS-01), performance
(PERF-01), and Phase 8 import/undo/modularization. Follow-up improvements remain
visible in the operational plan; no roadmap item is marked complete by this file.

## First implementation batch

Added `archive_safety.rs`, `backup_selection.rs` and `bounded_io.rs`; enforced
completed archive size and exclusive staging; covered real SQL rollback,
starter prompt-limit overflow, backup-warning recovery and directory-preserving
export failure. Browser checks now initialize a defined backend contract, fail
on unhandled page errors and check restore-cancellation cleanup.

Microsoft's [file naming rules](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file)
confirm the case, device-name and forbidden-character assumptions behind the
portable filename checks. Native filesystem alias behavior still needs the
platform matrix; the staging guard rejects actual collisions before live data
changes.

Phase 0 remains partial until external owners/environments and performance
baselines are assigned/recorded. Phase 1 remains partial: true process crash/fault
injection across all reset/migration boundaries, animated-image resource coverage,
complete renderer/native security review and native lock/permission tests remain.
Phases 2–8 have not been marked complete.

## Recorded local result

All required project checks passed for this batch: 16 Node/tooling and 63 Rust
tests, clippy with warnings denied, syntax/format/version/CSS checks and
`git diff --check`. Browser checks passed at 800–1920 pixels, including real
workspace initialization against a defined stub contract, pagination/focus,
save/cancel concurrency, starter visibility and restore-selection cancellation.
See `evidence/validation.json` and its referenced logs and source fingerprint.
There are no packaged artifacts or native platform sign-offs in this result.

Next work: complete Phase 1 fault-injection and decoder/security review, then
pinned CI/tooling and native workflow coverage. External credential/platform
needs remain recorded separately and do not block this repository work.

## Second implementation batch — local evidence

- Node 24.22.2 and Rust 1.96.0 were installed and used for validation; Tauri CLI
  is pinned to 2.11.4, Playwright to 1.62.1. Action ref resolution is recorded in
  `scripts/tooling-pins.json` and `evidence/action-pins.json`.
- 26 real test-process exits cover healthy/startup restore, reset, migration and
  SQLite transactions. Scoped I/O injection checks rollback failure, copied-image
  preservation and incomplete directory handling. Production binaries omit the
  hooks and test environment variables.
- Later animation frames are decoded in all supported animated formats, with
  exact and exceeded frame/pixel budgets tested. Original files survive rejection.
- Failed replacement rollback now blocks writes and exposes recovery through
  status. The browser test adds this transition; its new run remains pending
  permission rather than inheriting the prior source's passing status.
- The ARM64 DMG built with `--locked` and passed checksum/structure inspection
  via a temporary read-only mount. The mount was detached. No app was launched
  or installed; no user library was opened. This is not universal/Intel/Windows
  or clean-machine evidence, and the app is only ad hoc signed.
- Runtime and workflow pins are enforced by `npm run check`; frozen browser tools
  live outside the app bundle. Dependabot proposes updates without merging them.
  YAML syntax checks passed; these do not substitute for executing GitHub jobs.

Current records are `evidence/validation-batch-2.json` and its scoped source
fingerprint and log hashes. The first-batch records above remain historical.
Browser review timed out twice before execution outside the sandbox. The
in-sandbox run failed to launch Chrome; explicit approval remains pending.
Phase 1 and Phase 2 are therefore still partial, with native platform/security
coverage and release gates shown in this matrix remaining open.

Sources used for build/tooling decisions: [Node release index](https://nodejs.org/dist/index.json),
[GitHub action pinning guidance](https://docs.github.com/en/actions/reference/security/secure-use),
and [Windows flush-handle requirements](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-flushfilebuffers).
GitHub commit identities were resolved through the original repositories' API;
this records provenance and does not claim an exhaustive audit of action internals.


## Third implementation batch — operational UX and support

- Shortcut replacement preserves a working binding on registration conflicts;
  rollback uncertainty requires restart. Actual registration status is separate
  from the stored preference and appears persistently in the app.
- Failed automatic backup and cleanup warnings have a Settings route. Cleanup
  retry respects recovery/readiness and current attachment references.
- Health checks decode referenced images, distinguishing damaged/unreadable from
  missing files without modifying either the database or images.
- Offline Help/About explains version, privacy, backup/recovery and manual
  updates. A local diagnostics preview/save flow works in Settings and recovery.
  Backend-only 12-field reports exclude library text/names/tags, image names or
  bytes, clipboard data, paths, raw errors and custom shortcuts. Failure-injection
  export tests preserve previous files; library-tree/alias destinations are refused.
- Settings/support/recovery keyboard scope, recorder cancel, return focus,
  cancellation, failed-save retry and minimum-height recovery help are covered by
  browser fixtures. These are complementary to pending native accessibility and
  real file-picker/OS shortcut checks.
- The previously pending batch-2 browser run passed before these changes; its
  record now contains the follow-up result. Batch-3 evidence identifies the new
  source. No existing installer is claimed to represent this new source.

Phase 3 remains partial until the native matrix passes. Phase 4 recovery
inventory/retention, Phase 5 scale/performance work, dependency audit, clean-machine
platform evidence, signing/distribution requirements and user trials remain open.


## Fourth implementation batch — retained copies

Inventory and retained-copy operations now have backend-only paths/IDs, bounded
complete scans, literal DOM rendering, explicit raw image pairing and private
conversion. Restore uses the existing snapshot-bound confirmation path. Keep
Current Copy creates a complete portable snapshot outside rotation. Removal
requires a reviewed token, unchanged bytes and another verified complete
non-rotating copy; pending restore journals block removal. Failure/crash remnants
stay visible. See batch-4 logs/source validation and fixture screenshots.

Counts/completeness are checked on selected preview. Unknown entries are excluded
from byte totals and left untouched. The 512 MB per-copy and directory-count limits
are documented; oversized/unsafe forensic material remains support work. Native
Windows locks, real dialogs, screen readers, performance budgets and release/UAT
gates remain pending. No installer was built or installed for this source.

The first batch-4 app failed strict resource-envelope verification despite a
linker-generated executable signature. Tauri now seals macOS bundles ad hoc and
the DMG smoke check enforces strict verification. The pre-fix record is preserved;
new app/DMG records distinguish integrity from absent publisher trust/notarization.
Local build/container inspection does not substitute for clean-machine tests.


## Fifth implementation batch — performance and image availability

See `evidence/source-batch-5.json`, `validation-batch-5.json` and
`performance-batch-5.md`. Baseline probes preceded optimization. The candidate
adds schema-2 FK indexing, prepared inserts, bounded byte-hash validation proofs,
worker commands with committed reads, pending-input guards, generation-isolated
image imports and serialized bounded previews. A 100-card image-heavy browser
fixture also exposed collapsed implicit grid rows; content-height rows preserve
all card children. Native originals are opened only on explicit selection.

Local Rust/Node/browser evidence covers the stated invariants. Synthetic renderer
measurements stub IPC; storage measurements omit native IPC and startup. Small
sample distributions are preliminary. Neither these results nor static resource
bounds establish a native peak-memory or multi-hour soak pass. Incremental writes,
revision/stale-edit handling and separate snapshot scheduling remain open.
Previously built batch-4 artifacts represent older source; final batch-5 artifact
status, if built, belongs in its own evidence record. Platform, screen-reader,
dependency-audit and user-trial release gates remain pending.

Batch-5 fresh security evidence fails: see `evidence/rustsec-batch-5.json` and
`validation-batch-5.json`. No batch-5 installer was built after these findings.


## Sixth batch — dependency remediation

SQLite, ZIP, XML parent chains and patchable soundness/yanked versions are updated.
Independent older-engine and portable-format fixtures cover successful reading,
writing and restoration plus byte preservation on failure. An explicit pinned
scanner/target-feature gate replaces the action wrapper; warnings remain visible,
unknown changes fail, reviews expire 2026-12-10, and daily scheduled checks run.
See batch-6 source, validation and policy evidence. Zero current vulnerability
entries are scoped to that DB/lock; registry timeouts, native acceptance and full
third-party notice/SBOM review remain explicit limitations.


## Sixth batch continuation — preservation and stale edits

Schema validation, missing-library recovery, interrupted protection of automatic
copies, read-only original JSON recovery, linked image directories, complete
cleanup scans, finite appearance export and stale edit comparisons have focused
regressions. Browser checks cover draft retention/focus after stale rejection and
blocking cleanup while a background draft owns an image. Native multiwindow,
platform accessibility and clean-machine evidence remain required.

Live database loads also bound each table's row count and cumulative stored text
bytes before collecting rows or applying migrations. Over-limit data stays intact
for recovery; this shares the 50 MiB content budget and 2,000-folder/20,000-prompt
limits, with a bounded settings count. SQL byte-length checks avoid returning large
text into the application before rejection. A focused regression covers rejection
and unchanged on-disk bytes.


## Final batch-6 verification — 2026-11-10

The final frozen candidate passes 33 Node/tooling tests and 131 Rust tests,
including the parent crash matrices (28 actual child terminations); two dedicated
fixtures are excluded from ordinary test discovery and invoked explicitly. Full
checks, clippy with warnings denied, diff checks and browser regressions pass.
The exact lockfile has zero vulnerability entries and 13 explicitly scoped,
expiring warnings against the identified official RustSec snapshot. Registry
yanked completeness is not claimed.

macOS arm64 app/DMG packaging passes. Strict ad hoc resource verification, DMG
verification, read-only mounted resource comparison and bundled LICENSE/NOTICE
checks pass; the app was never launched or installed. Publisher signing,
notarization, Windows/Intel/minimum-OS and clean-machine evidence remain absent.

Final synthetic warm save-plus-backup p95: 41 ms ordinary text, 260 ms for 20,000
prompts, 30 ms for 2,000 folders, 366 ms with 211 MiB images, and 801 ms with
461 MiB images. The 211 MiB first save took 656 ms. Warm ordinary-image samples
now fall below the proposed 500 ms budget; cold/near-limit/native/resource/soak
acceptance remains open. Full snapshots and whole-library persistence remain.

The production decision and provisional score remain unchanged: **6.6/10, private
validation only**. Native cross-window/platform/accessibility, user acceptance,
complete notice/SBOM review and distribution gates still require evidence. See
[final validation](evidence/validation-batch-6.json) and
[performance scope and measurements](evidence/performance-batch-6.md).


## Batch 7 — final read/write consistency correction

The final review found a mismatch introduced by aggregate read limits: a write
could commit content that startup would subsequently reject. Save now runs those
same limits inside its transaction before commit. The 52 MiB regression confirms
rollback preserves the old database, automatic backup and reopen behavior.

The final source passes **33 Node/tooling and 132 Rust tests**, full checks, clippy,
browser regressions and the exact-lockfile dependency policy (zero vulnerability
entries, 13 scoped warnings). The macOS arm64 app and DMG rebuilt and passed strict
ad hoc seal/resource/license and read-only container checks. The previous draft
is preserved; batch 7 supersedes batch 6 for the current generated artifacts.
No app was launched, installed or published and no live library was accessed.

Final synthetic warm save p95: 46 ms ordinary text, 252 ms at 20,000 prompts,
31 ms at 2,000 folders, 342 ms with 211 MiB images and 732 ms with 461 MiB images.
The first 211 MiB save took 620 ms. A compile-time probe timeout is recorded
separately; standalone compilation and all subsequent probes succeeded.
Native/cold/resource/soak acceptance remains open.

**Readiness remains 6.6/10, private validation only.** Native platform,
accessibility, cross-window and clean-machine tests, non-technical user acceptance,
publisher signing/notarization and full dependency notice/SBOM review remain
release gates. Full-library writes, IPC and snapshot cadence remain planned work.
See [final validation](evidence/validation-batch-7.json) and
[final performance scope](evidence/performance-batch-7.md).


## Release assembly follow-up

R-043 closes a local verification gap: draft assembly now recomputes installer
hashes after download, enforces the exact release asset set, validates basic
inventory structure and binds the dependency review to the checked-out lockfile.
The macOS smoke check also enforces universal ARM/Intel slices, version and
bundled license resources. Regression coverage rejects altered/incomplete/mixed
assets. This is release integrity work; native, remote-platform, publisher trust,
full notice/SBOM review and UAT gates remain open. Readiness remains **6.6/10**.

Local verification: **38 Node tests and 132 Rust tests passed**, full checks,
clippy, workflow syntax and macOS ARM app packaging/resource verification passed.
See [source-bound validation](evidence/validation-release-integrity.json).
No native launch, clean-machine trial or new DMG is claimed.


## Release source consistency follow-up

R-044: independent tag checkouts could mix revisions if a tag moved during a
run. One resolver now validates tag/version, push-event identity and main ancestry;
all jobs check out and verify its exact commit. A retained source record binds
commit/tag object/version/lockfile and is verified during assembly. Remote checks
bracket draft creation and peel annotated tags; failures stop the run and any
already-created draft remains unpublished for review. Checks detect movement at
those points and do not lock tags against later changes. Temporary Git fixtures,
mocked API failures and workflow policy checks cover this contract. Remote CI,
native acceptance and the other distribution gates remain pending; score **6.6/10**.

Implementation references: [GitHub workflow event SHA semantics](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows),
[Git references API](https://docs.github.com/en/rest/git/refs), and
[annotated tag API](https://docs.github.com/en/rest/git/tags).

Local result: **46 Node + 132 Rust tests passed**; full checks, clippy, workflow
validation and macOS ARM packaging/resource verification passed.
[Source-bound evidence](evidence/validation-release-consistency.json).
Remote CI and native acceptance remain pending.
