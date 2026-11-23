# Production readiness audit — 2026-11-09

**Decision: keep distribution in draft.** The reviewed features are substantially
safer after the fixes below, but public production readiness is not established.
The dependency fixes now scan with zero vulnerability entries; reviewed warning conditions and expiry are enforced. Signing credentials, real macOS/Windows application testing, and clean-machine
installation/upgrade/recovery evidence remain outstanding. Passing automated
checks is not proof that the application has no defects.

Scope: working tree based on `247c1e6`, emphasizing the optional starter pack,
Clear Library, recovery/portable backups, attachment handling, frameless windows,
and release checks. Reviewed backend, renderer, permissions/CSP, storage and
attachment modules, tests, CI/release workflows, and product documentation.
The pre-existing untracked `AGENT.md` was left untouched. No commits, releases,
installer publication, or modifications to the user's live library were made.

## Executive summary and scorecard

Scores are engineering judgments on a 0–10 scale, not measured certifications.
A release blocker overrides the average.

| Perspective | Score after fixes | Assessment |
| --- | ---: | --- |
| Security | 7 | The nine dependency vulnerability entries are remediated; current scan has zero entries. Scoped, expiring warning reviews and target/feature guards are enforced. Native verification and complete registry/notice review remain gates. |
| Backend/data safety | 8 | Transactions, integrity/relationship checks, staged restore, crash rollback, and complete snapshots are strong. Recovery mutation guards and app-restorable clear backups now close concrete gaps. |
| Backend scale/API | 6 | Serialized mutations avoid overlapping writes. Library commands run on blocking workers with committed reads. Whole-library rewrites, archive creation per save and full-folder IPC responses still limit scale. |
| Frontend/usability | 7 | Optional onboarding, bounded card rendering and confirmation focus work. Duplicate save and starter visibility defects fixed. Full native accessibility and cross-window behavior still need coverage. |
| DevOps/distribution | 5 | Platform CI, clippy, RustSec gate, draft release, checksum/SBOM jobs and verified tooling/action pins exist. Unsigned installers and incomplete native install/upgrade evidence remain release gates. |
| **Overall** | **6.6** | **Suitable for further private validation; public production release remains blocked.** |

The app's intended architecture fits a private, single-user desktop prompt
library. Authentication, multi-tenant isolation, network rate limiting, hosted
infrastructure and cloud monitoring are intentionally unnecessary. Adding them
would conflict with the product contract. Encryption at rest is explicitly absent
and disclosed; local accounts must protect sensitive libraries and backups.

## High-impact findings and fixes

No confirmed remotely exploitable critical vulnerability was established. The
following are verified defects or concrete hardening gaps; severity reflects this
application's local/import threat model.

| ID / severity | Evidence and affected files | Specific fix / status |
| --- | --- | --- |
| A1 / High | `src-tauri/src/attachments.rs::valid_filename` previously rejected separators but accepted `C:photo.png`, `photo.png:stream`, `CON.png`, and reserved device names. Archives are exchanged between macOS and Windows. | **Fixed:** apply Windows device, stream, drive, invalid-character and trailing-dot/space rules on both platforms. Regression covers unsafe names and legitimate Unicode/legacy filenames. No claim of a demonstrated arbitrary-file-write exploit. |
| A2 / High | `reset_library` preserved `.sqlite3` plus raw images, while the UI promised restore-based reversal. `choose_backup_for_restore` accepts ZIP archives, not those raw files. | **Fixed:** `storage.rs::backup_before_clear` exports and verifies a complete `before-clear-*.promptlibrary.zip` in recovery, outside automatic rotation, before moving live files. Missing images or backup failure stop clearing. Restore picker starts in recovery. Raw preservation remains. Round-trip and failure-preservation regressions added. |
| A3 / High | Normal commands mutated in-memory state before `save()` checked recovery readiness. `discard_attachments` had no readiness check at all; startup recovery uses placeholder `AppData`. Cleanup could therefore assess references against the wrong library. | **Fixed:** `lib.rs::begin_library_change` checks readiness while holding the mutation guard. Normal writes, image writes and explicit cleanup use it; internal cleanup also checks readiness. Recovery commands retain a separate guard. Regression proves recovery blocks cleanup and preserves bytes. |
| A4 / High | `AppState::save` attempted reload after a failed write but ignored reload failure, allowing continued use of unconfirmed memory. | **Fixed:** failed save plus failed reload marks recovery required and blocks subsequent changes. Regression corrupts the test database and verifies its original bytes survive. |
| A5 / Medium | `app.js::saveModal` disabled its button, but keyboard shortcuts called the function directly. Folder creation had no pending guard. Cancel could discard editor attachments while saving. `quicksave.js::savePrompt` had no pending guard. | **Fixed:** one in-flight save per editor; block editor close/reopen during saving; guard Quick Save through its success-close delay. Failed Quick Save retains the draft and permits retry. Browser regression exercises main-editor overlap/cancel; Node regressions cover Quick Save success/failure. |
| A6 / Medium | `apply_recovery`, `restore_library`, and `reset_library` propagated shortcut-registration errors after storage replacement. Both preferred and default shortcuts can be unavailable. | **Fixed:** shortcut activation/fallback is best effort after committed recovery. The library remains usable and its saved preference is retained. Actual OS shortcut conflicts still require native verification; actual/fallback/unavailable status is now shown persistently in the app (R-016/R-018). |
| A7 / Medium | `add_starter_prompts` bypassed normal total folder/prompt limits and merged directly into live memory. | **Fixed:** `starter.rs::merge_with_limits` merges into a clone, validates it, then replaces memory. A folder-limit regression verifies no partial merge. Existing idempotency/non-overwrite tests remain. |
| A8 / Medium | First-run starter addition left active `My Prompts` empty, hiding the newly added content. Its error path had no status element on the empty-state button. Reset left appearance/settings state stale in the open Settings panel. | **Fixed:** select a populated folder after starter addition, surface failures in a toast, hydrate settings and close the panel after reset. Browser regression verifies starter visibility. |
| A9 / Medium hardening | `storage.rs::prepare_portable_restore` checked declared ZIP entry sizes before unbounded `read_to_end`. Expanded total omitted `library.json`. | **Fixed:** bound actual reads to each limit plus one byte, reject excess JSON, retain image-byte validation, and include library data in the expanded total. Existing malformed/incomplete/traversal/failed-commit restore tests pass. |

## Remaining release risks and missing systems

| Missing or incomplete capability | Evidence | Required outcome |
| --- | --- | --- |
| Verified platform distribution | `MEMORY.md`, `ROADMAP.md`, `.github/workflows/release.yml` | Keep drafts; validate installation, launch, upgrade, data preservation, recovery, tray/second launch and uninstall on clean macOS and Windows machines. Current workflow checks bundle/install structure but does not exercise the running UI. |
| Signing, notarization, trusted updates | Release decision and unsigned warning in README | Obtain credentials, sign and notarize macOS builds, sign Windows builds, verify artifacts and document update/recovery behavior. Signed automatic updates remain roadmap work. |
| Complete native accessibility assurance | Roadmap; browser tests only cover selected focus/layout paths | Test keyboard-only use, zoom/contrast, reduced motion, VoiceOver and Windows screen-reader behavior across every dialog, image control, recovery and frameless window. |
| Reproducible CI tooling — implemented locally | Workflows now use verified action commit IDs, exact runtime/CLI pins and a separate frozen browser lockfile; Dependabot proposes updates | Local pin gates pass. Actual remote jobs/platform results remain pending; commit provenance does not constitute a complete action-internals audit. |
| Current release dependency evidence — locally verified | Patched batch-6 lockfile: zero vulnerability entries; 13 exact-version, scoped warning reviews with target/feature enforcement and expiry; browser tooling audit is clean | Retain final source/artifact evidence, run remote CI, refresh expiring reviews and complete registry/notice inventory review. No blanket ignore list is used. |
| Performance budgets and representative load testing | `storage.rs::save_database_at`, `write_backup`; `lib.rs` sync commands | Measure realistic text/image libraries, maximum imports, repeated edits, backup disk usage and UI stalls. Incremental writes plus separately scheduled complete snapshots need design and recovery tests. |
| Database access-path tuning — implemented locally | Schema-2 `prompts.folder_id` index, atomic migration/rollback and query-plan tests; ~34 ms vs ~201 ms large-folder save p95 | Retain preservation tests and measure the final security-remediated candidate on supported platforms. |
| Automatic native end-to-end/fault testing | Unit tests and Chromium stubs do not invoke native dialogs or real Tauri IPC | Add executable integration tests for commands, multiple windows, file-picker cancellation, disk-full/permission failure and process termination during reset/restore. |
| Recovery-copy lifecycle and discoverability — implemented locally | Settings/recovery inventory, explicit raw image selection/conversion, selected restore, Keep Current Copy and reviewed removal | Bounded scans and a last-independent-complete-copy guard protect retained sources. Counts/completeness require selected preview. Native acceptance and scale testing remain pending. |
| User-visible operational diagnostics — implemented locally | Runtime status, persistent backup/shortcut/cleanup warnings, cleanup retry, offline Help/About and backend-allowlisted local report preview/export | Core privacy/preservation and browser regressions added. Native dialogs and non-technical user acceptance remain pending. Normal operation remains offline. |

## Top 20 fixes and improvements by ROI

Ordered by expected reduction in user harm per implementation effort. Effort is
relative: S = small, M = moderate, L = substantial. Completed fixes are included
so the impact of this audit is reviewable.

| Rank | Action | Benefit | Effort | Status |
| ---: | --- | --- | --- | --- |
| 1 | Block library mutations and cleanup during recovery | Prevent changes based on placeholder/unconfirmed state | S | Fixed A3 |
| 2 | Create a verified app-restorable backup before Clear Library | Make reversal real and stop on incomplete preservation | M | Fixed A2 |
| 3 | Reject Windows stream/device/drive attachment names everywhere | Close a cross-platform import validation hole | S | Fixed A1 |
| 4 | Require recovery when save and reload both fail | Prevent subsequent writes based on unconfirmed data | S | Fixed A4 |
| 5 | Guard editor/Quick Save overlap and pending cancellation | Prevent duplicate prompts and attachment races | S | Fixed A5 |
| 6 | Decouple committed recovery from shortcut conflicts | Avoid apparent failure after successful data replacement | S | Fixed A6 |
| 7 | Validate starter merge limits before replacing memory | Keep large libraries recoverable and merges atomic in memory | S | Fixed A7 |
| 8 | Show added starters and refresh settings after reset | Make first-use/reset behavior understandable | S | Fixed A8 |
| 9 | Bound actual ZIP reads and count the whole expanded archive | Strengthen import memory/disk bounds | S | Fixed A9 |
| 10 | Run and record clean-machine platform acceptance tests | Establish actual install/use/upgrade readiness | M | Release gate |
| 11 | Obtain signing credentials and verify signed artifacts | Establish publisher identity and reduce installation friction | M + credentials | Pending |
| 12 | Pin CI actions, browser test tooling and build toolchains | Reduce supply-chain drift and improve reproducibility | S–M | Implemented; local pin gates verified, remote CI pending |
| 13 | Add native cross-window and command integration tests | Catch stale folders/settings and real IPC/window regressions | M | Pending |
| 14 | Audit all native keyboard/screen-reader flows | Establish usability for supported accessibility needs | M | Pending |
| 15 | Surface shortcut/backup/cleanup diagnostics inside the app | Make degraded operation actionable for non-technical users | S–M | Implemented with local tests; native/UAT pending |
| 16 | Inventory preserved libraries and manage retention in-app | Improve recovery selection and prevent uncontrolled disk growth | M | Implemented within documented bounds; local tests, native acceptance pending |
| 17 | Benchmark representative and maximum libraries; tune FK indexes | Identify and reduce long saves/deletes | S–M | Schema-2 index and repeatable synthetic probes implemented; budget/native acceptance pending |
| 18 | Use incremental persistence and a deliberate snapshot schedule | Reduce whole-library I/O and synchronous UI stalls | L | Pending |
| 19 | Add safe import merge/duplicate modes and destructive-action undo | Reduce replacement mistakes and repeated restores | L | Pending |
| 20 | Split backend commands/renderer concerns and shrink CSS conflicts | Lower change risk; retain existing recovery/security invariants | L | Pending |

## Validation and review loop

Baseline: 13 Node/tooling tests and 40 Rust tests passed. Subsequent passes added
regressions for portable clear recovery, failure preservation, Windows filenames,
recovery mutation/cleanup guards, failed-save reload, starter limits, Quick Save
concurrency/failure, main-editor concurrency/cancel, and starter visibility.

Final checks:

- `npm run check`: passed (version consistency, existing CSS conflict baseline,
  Rust formatting and frontend syntax).
- `npm test`: 15 Node/tooling tests and 46 Rust tests passed.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`:
  passed after correcting a new test fixture's initialization style.
- `git diff --check`: passed.
- `npm run check:layout`: passed using local Chrome at 800, 900, 1000, 1100,
  1280, 1440 and 1920 pixels, including pagination, confirmation focus,
  editor save/cancel concurrency and starter visibility. The final browser pass
  repeated successfully after the additional regressions.
- Syntax checks for the expanded layout script and new Quick Save test: passed.

The final review/check cycle found no remaining failing automated check. This
is bounded assurance for the reviewed paths, not a claim of zero defects.

Browser tests use a local Chrome executable through `PLAYWRIGHT_EXECUTABLE_PATH`; they test actual renderer code
with selected backend stubs, not the native Tauri runtime. The initial bundled
Chromium check could not start because the browser was absent and the sandbox
blocked downloading it. Local Chrome ran successfully outside that sandbox.

No installer/release configuration was changed, and no new installer was built.
Windows execution, clean-machine checks, screen-reader testing, a live dependency
audit and real OS shortcut-conflict scenarios were not performed in this session.
These are explicit limits of the readiness decision, not passing checks.

## Implementation follow-up

The audit above records its original source/check baseline. Implementation has
since begun under `OPERATIONAL_READINESS_PLAN.md`. Current source fingerprints,
validation evidence, defect status and platform gaps are recorded in
`docs/readiness/acceptance-matrix.md`, `docs/readiness/defect-register.md` and
`docs/readiness/evidence/`. These records supersede the audit's test counts for
later source candidates; the release decision remains draft-only.


## Operational UX follow-up (batch 3)

R-016 through R-019 in `docs/readiness/defect-register.md` record shortcut
replacement safety, true image-health validation, private diagnostics and
minimum-window/keyboard fixes. Evidence is bound to the working-source fingerprint
in `docs/readiness/evidence/source-batch-3.json` by
`docs/readiness/evidence/validation-batch-3.json`. The validation section above
records the initial audit batch and is historical; current counts/results are in
the batch-3 record. The previously pending batch-2 browser run also passed before
these new changes. Production distribution remains draft; score changes reflect
local engineering improvements, not completion of native release gates.


## Retained-copy follow-up (batch 4)

R-020/R-021 add in-app copy discovery, validated selected restore, explicit raw
conversion, keeping a current copy and reviewed removal without generic filesystem
permissions. Two new subprocess exits cover removal quarantine discoverability.
See `docs/readiness/evidence/validation-batch-4.json` for exact-source local
verification and remaining native/performance gates. Production approval and the
scorecard's release decision remain unchanged.

Batch-4 artifact inspection also found R-022: the default macOS bundle had no
sealed resource envelope. Tauri's ad hoc signing identity and strict DMG smoke
verification now address local artifact integrity. Verified publisher identity,
notarization and clean-machine acceptance remain separate outstanding gates.


## Fifth-batch follow-up

Performance work adds a versioned FK index, prepared SQL, bounded content-hash
validation proofs and blocking workers with serialized committed reads. Review
of image-heavy libraries found eager full-resolution decoding and collapsed grid
rows. Bounded lazy previews, explicit original viewing and content-height rows
address those defects; pending saves/imports now preserve drafts across delayed
responses. See defect entries R-023–R-031 and batch-5 evidence.

The existing readiness score is provisional and is not raised by code changes
alone. Phase 5 remains incomplete: full-library persistence and IPC, stale-edit
revisions, backup cadence, native startup/memory/soak measurements and platform
acceptance still need work. Signing, clean-machine, current dependency-audit and
non-technical user-trial evidence remain release gates.


## Fresh dependency audit — 2026-11-10

The exact batch-5 lockfile fails against the latest official RustSec database
commit `d9cb059f3217db87aeccd190b81eaffe8cc29cb9` (1,430 advisories). Nine
vulnerability entries cover libsqlite3-sys 0.35, quick-xml 0.38/0.39 and zip 8.6.
The SQLite advisory describes process-memory disclosure from a crafted DB/WAL
pair; the app bundles SQLite. ZIP advisories affect bulk extraction APIs that this
app does not use; its bounded manual extraction remains, and the dependency will
still be upgraded. XML parent chains are plist and Wayland build tooling.

The first registry/yanked check timed out for some packages; the reproducible
advisory scan explicitly skips yanked checks and uses the independently fetched
DB snapshot. Its findings are complete for that snapshot, not a complete registry
health result. Two yanked packages and soundness/maintenance warnings require
follow-up. `npm audit` reports zero vulnerabilities in isolated browser tooling.
Batch 6 prioritizes dependency remediation before packaging or further acceptance.


## Dependency remediation follow-up — batch 6

The patched lockfile has zero vulnerability entries against the same identified
snapshot. SQLite/ZIP/XML and soundness/yanked dependency updates are narrowly
scoped. Independent old-engine and format-1 fixtures extend preservation coverage.
The remaining 13 warnings are explicit: Linux-only components are absent on the
three supported target graphs; Rand 0.7 logging is disabled; six framework hash/
Unicode maintenance warnings have exact-version reviews expiring 2026-12-10.
CI fails new or changed warnings and invalidated reachability conditions, and
runs the audit daily. There is no blanket vulnerability suppression.

See `dependency-policy-batch-6.json` and final batch-6 validation. Native platform,
performance/soak, clean-machine, publisher signing, full notices/SBOM and user
acceptance remain outstanding. The passing advisory scan does not prove absence
of unknown vulnerabilities or complete registry/yanked status.


## Preservation and stale-edit follow-up — batch 6

The review found additional local data-loss/availability paths: missing databases
could be reinitialized over older material; an unexpected database schema could
be queried before rejection; recovery starting fresh could rotate earlier copies;
stale editor/confirmation state could overwrite newer window changes; cleanup
could remove unsaved background images; and non-finite appearance values could
produce an archive that failed to restore. These now have explicit guards and
focused preservation tests. Original migration JSON is recoverable through the UI.
Image directory links and incomplete cleanup inventories fail before mutation.
The candidate still requires the native, performance and distribution evidence
listed above; automated passing checks do not establish production readiness.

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
[final validation](docs/readiness/evidence/validation-batch-6.json) and
[performance scope and measurements](docs/readiness/evidence/performance-batch-6.md).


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
See [final validation](docs/readiness/evidence/validation-batch-7.json) and
[final performance scope](docs/readiness/evidence/performance-batch-7.md).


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
See [source-bound validation](docs/readiness/evidence/validation-release-integrity.json).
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
[Source-bound evidence](docs/readiness/evidence/validation-release-consistency.json).
Remote CI and native acceptance remain pending.
