# Operational readiness implementation plan

Date: 2026-11-09

Resume checkpoint (2026-11-10): work paused at the user's request. Read
[the handoff](docs/readiness/resume-handoff.md) before continuing. Historical
execution entries below describe their own batches; the handoff identifies the
latest validation and outstanding work. No phase is newly marked complete.

Baseline: working tree following `PRODUCTION_READINESS_AUDIT.md` (based on
`247c1e6`), including nine groups of fixes that have not yet been committed.

## Execution status — first batch begun

The acceptance matrix and defect register now exist under `docs/readiness/`.
Candidate source identity can be captured with `npm run readiness:snapshot`.
Initial Phase 1 work covers bounded restore selections, physical ZIP/ZIP64
preflight, archive overhead, attachment case aliases, bounded file reads and
additional preservation/failure regressions. See the acceptance matrix for
current evidence and unfinished scope. No full phase or release gate is claimed
complete by starting this batch.

## Execution status — second batch

Added a real subprocess crash matrix, scoped rollback/preservation fault tests,
full animation validation/resource limits, failed-replacement readiness gates and
recovery-status UI handling. CI/tooling now uses verified commit pins, exact
runtime/CLI versions, a separate frozen browser package and drift checks. The
macOS arm64 DMG builds and passes read-only artifact inspection. Browser
revalidation awaits explicit permission after two review timeouts; native
platform, signing, security-audit and clean-machine gates remain outstanding.
Details and source-bound evidence are recorded in `docs/readiness/`.

## Intended outcome

A non-technical user can install Prompt Library Desktop, create and reuse
prompts, maintain a private local library, recover from failures, and upgrade
without a terminal, account, API key, or manual configuration. Both macOS and
Windows are supported release platforms.

Readiness is established by recorded acceptance evidence for the release
candidate. A numerical readiness score or passing unit suite alone cannot
approve distribution. Keep installers/releases in draft under the current
unsigned-release decision until the release gates below are satisfied. This plan
does not authorize commits, tags, publishing, credential purchases, or changes
to the user's live library.

The current fixes remain the starting point: do not repeat or discard them.
The pre-existing untracked `AGENT.md` is outside this work. Do not change the
application identifier, backup format, licensing, offline behavior, or empty
first-run contract without an explicit migration/product decision.

## Priorities and execution order

| Phase | Outcome | Depends on | Suggested accountable role | Planning effort |
| --- | --- | --- | --- | --- |
| 0 | Traceable baseline and release acceptance matrix | Existing audit fixes | Engineering lead | 1–2 engineer-days |
| 1 | Hardened imports, mutation failures and crash recovery | Phase 0 | Backend/security engineer | 4–7 engineer-days |
| 2 | Repeatable builds and enforced security checks | Phase 0; can overlap Phase 1 | Release engineer | 2–4 engineer-days |
| 3 | Complete native workflows, accessible UX and useful diagnostics | Phase 1 command contracts | Frontend engineer with QA | 5–8 engineer-days |
| 4 | Usable in-app recovery inventory and safe retention | Phases 1 and 3 | Backend/frontend engineer | 3–5 engineer-days |
| 5 | Predictable performance and maintainable implementation | Phases 1 and 2; baseline measurements can start earlier | Backend/frontend engineer | 6–10 engineer-days |
| 6 | Verified installers, safe upgrades and support procedures | Phases 2–5; signing preparation starts in Phase 0 | Release engineer with platform QA | 4–7 engineer-days |
| 7 | Acceptance trial, final audit and release decision | Phases 1–6 | Engineering lead/product owner | 2–4 engineer-days plus trial time |
| 8 | Additional recovery convenience and remaining audit improvements | Stable accepted release candidate | Product/engineering | 5–10 engineer-days |

These are planning estimates, not commitments: approximately 27–47 engineer-days
through the readiness gate, plus trial time, credential lead time and newly found
defects. Phase 8 adds approximately 5–10 engineer-days. Re-estimate after Phases
0 and 1. Named people, hardware availability and delivery dates must be assigned
before turning this into a calendar schedule.

Critical path: baseline → data/failure safety → native workflows/recovery →
performance stabilization → packaged acceptance → trial/sign-off. Signing
credentials, a Windows test environment and macOS test coverage are external
dependencies to arrange immediately; they must not stop independent code work.

## Phase 0 — establish the acceptance baseline

1. Inventory the current diff and associate each audit fix A1–A9 with its tests.
   Record the actual candidate source revision/tree identity when available;
   commit only when explicitly requested.
2. Create `docs/readiness/acceptance-matrix.md` and
   `docs/readiness/defect-register.md`. Each test/result must identify source and
   artifact hashes, OS/architecture, test fixture, expected result, observed
   result, date, tester and linked defect. Use synthetic data in all evidence.
3. Define a supported OS/architecture matrix based on bundle configuration,
   supported toolchains and available verification. Include Apple Silicon and
   Intel macOS for the universal installer and Windows x64. Verify the declared
   macOS minimum, currently 10.15; if it cannot be supported/tested, resolve the
   support promise explicitly before release.
4. Arrange clean platform machines/VMs and VoiceOver/Windows screen-reader
   testing. Identify the release owner and signing credential owner; record
   availability and lead time without putting credentials in the repository.
5. Record baseline launch, search, save, backup, restore, peak memory and disk
   usage using the fixtures in Phase 5.

Exit: all audit items have an owner, acceptance test and disposition. Previously
fixed items are marked implemented/verified, not silently treated as released.

## Phase 1 — prove data and security boundaries under failure

Primary files: `src-tauri/src/lib.rs`, `storage.rs`, `attachments.rs`,
`starter.rs`, capabilities and Tauri security configuration.

- Inspect every command that can mutate data, attachments, preferences or
  recovery files. Make readiness checks, serialization, transactional commit,
  in-memory rollback and event emission consistent. A failed mutation must not
  become visible as saved data. Recovery must stay usable when normal commands
  are blocked.
- Extend the existing regressions to command-level behavior: max prompts as well
  as max folders when adding starters; repeated submissions; cleanup during
  recovery; save failure with successful reload; failure with unsuccessful
  reload; stale requests after reset/restore; backup failure after a durable save.
- Add deterministic fault injection around restore/reset/migration boundaries:
  staging, file sync, preservation, journal creation, rename, commit, journal
  removal and rollback. Restart the process at every boundary. Verify either a
  complete old library or a complete new library, or an explicit recovery screen
  with preserved originals. Never accept a mixed database/image set as healthy.
- Test disk-full, read-only directory, locked-file, missing-directory and
  interrupted attachment-write failures on both platforms. Do not use the real
  user data directory or fill the host's disk; use isolated fixtures and bounded
  fault injection, then targeted native file-lock tests.
- Extend the hostile archive corpus: duplicate library/attachment entries,
  traversal, Windows drive/UNC/stream/device aliases, invalid Unicode/name
  handling, unsupported versions, unexpected entries, missing references,
  corrupt CRCs, deceptive ZIP size metadata and limits just below/at/above each
  boundary. Every rejected restore must leave live bytes/references unchanged.
- Verify that export never reports success for an archive that the same version
  cannot preview/restore, including final ZIP overhead at the 512 MB boundary.
  Confirm digest-bound preview/restore behavior if the selected file changes;
  use a stable validated source snapshot if the current implementation leaves
  a meaningful change-between-check-and-use gap.
- Exercise image decoders with truncated files, extreme dimensions, animation
  and decompression limits, incorrect extensions, corrupted hashes and shared
  references. Document whether animation validation covers every frame and
  bound its resource use. Reject unsupported input without weakening checks.
- Review all HTML/URL/style sinks, asset scope, CSP, window navigation and command
  access. Keep renderer permissions minimal. Test malicious names/text/tags and
  verify literal rendering. Test normal use offline and watch native process
  traffic as well as browser requests.

Exit: success and preservation-on-failure evidence exists for every changed
storage/cleanup path; no unresolved critical/high data-loss or security defect;
no permission expansion without a documented necessity and review.

## Phase 2 — secure and reproduce validation/builds

Primary files: `.github/workflows/ci.yml`, `release.yml`, `package.json`,
`Cargo.lock`, tooling scripts and a new toolchain/test-tool manifest as needed.

- Pin reviewed GitHub Actions to full commit identities; record their upstream
  versions. Pin Rust, supported Node, Tauri build tooling and Playwright/browser
  versions. Keep browser/test dependencies separate from the shipped app.
- Use lockfiles and frozen dependency resolution wherever applicable. Remove
  meaningless install steps; ensure fresh source builds and CI use documented
  tooling. Add deliberate dependency update automation and lockfile review.
- Run current RustSec auditing for the exact candidate lockfile. Remediate
  exploitable advisories; document reachability and expiry for any exception.
  A high/critical unresolved exploitable advisory blocks release. Do not claim
  that an audit result remains current indefinitely.
- Enforce syntax, formatting, all tests, clippy, layout/interaction checks and
  capability-diff review on the platform matrix. Browser exceptions must fail
  functional tests; stubs must not hide native integration coverage gaps.
- Restrict job token permissions, keep signing material isolated, and ensure
  pull-request jobs cannot access release credentials. Preserve the draft-only
  publishing behavior and source/version checks.
- Generate and verify checksums and SBOM against the actual final signed
  artifacts. Retain build logs, dependency audit output and provenance/evidence
  alongside the candidate, without secrets.

Exit: fresh macOS and Windows builds pass the same required gates; the build
inputs are traceable. Repeated builds need functional/version equivalence;
bit-for-bit reproducibility is a separate claim requiring evidence.

## Phase 3 — validate daily use and accessibility in the native app

Execution preparation: [native acceptance procedure](docs/readiness/native-acceptance.md)
and [per-platform results template](docs/readiness/native-result-template.md)
now define 21 repeatable journeys, isolated fixture/checkpoint setup and explicit
failure/retest evidence. Native execution still requires a disposable OS account
or VM; the existing user's account is not an isolated test environment.

Primary files: `renderer/app.js`, `quicksave.*`, `index.html`, pure renderer
modules, `styles.css`, and backend command/event handlers.

Create native integration coverage using a platform-supported harness plus a
manual script where automation is unavailable. Exercise real Tauri commands,
native dialogs and OS behavior; retain Chromium tests as fast complementary
checks.

Required journeys:

1. Clean launch stays empty; create the first prompt; optionally add starters;
   repeat starter addition without duplicates or overwritten edits.
2. Create/rename/reorder/delete folders; create/edit/move/favorite/delete prompts;
   search, sort, use variables and copy; verify literal text and Unicode.
3. Paste/select/drop images, remove/reuse shared images, cancel editors/settings,
   fail saves, close windows mid-operation and relaunch. Preserve drafts when
   saving fails and prevent a cancelled operation from deleting referenced data.
4. Save from Quick Save while the main window changes folders or restores data.
   Broadcast committed revisions consistently. Handle stale edits explicitly;
   preserve the draft and offer reload/retry rather than silently overwriting a
   newer edit. Verify second launch, tray hide/show/quit and opt-in autostart.
5. Back up, cancel file pickers, preview/restore, clear/restore the cleared
   library, recover corrupt data and start empty after preservation.
6. Test preferred/default shortcut conflicts, clipboard unavailability, locked
   files and missing images. Show actionable local status in Settings; a
   successful library restore must remain successful if a shortcut is unavailable.

Accessibility and usability work:

- Audit focus order, focus trap/restoration, labels, dialog semantics, announced
  validation/status errors, keyboard-only actions and visible focus in every
  overlay and both windows. Test VoiceOver and a Windows screen reader.
- Verify minimum-size windows, OS display scaling, high contrast where supported,
  reduced motion, long names/translations and representative zoom/text scaling.
  Confirm native dragging, maximize/restore and system window controls.
- Give persistent failures a persistent message with what happened, whether data
  is safe and a clear next action. Do not rely on a short toast or stderr alone.
- Add Help/About with version, local-data/privacy explanation, backup/recovery
  guidance and support route. Add a local, explicit diagnostic export that
  excludes prompt text, names/tags, images, clipboard data, file paths and
  secrets by default; show users what is included before saving it.

Exit: all journeys pass on the native platform matrix; keyboard/screen-reader
users can complete essential journeys; no unresolved task-blocking usability or
accessibility defect. Do not replace native evidence with stubbed browser passes.

Local implementation progress (2026-11-09, batch 3): register-before-release
shortcut replacement/status, persistent backup/cleanup warnings and retry,
content-validating image health, offline Help/About and explicitly previewed
private diagnostics export are implemented. Focus/keyboard/minimum-height
regressions have browser coverage; native dialog, shortcut-conflict and
screen-reader journeys remain required. See the defect register and batch-3
source/validation evidence. This does not complete Phase 3's native exit gate.

## Phase 4 — make retained recovery data manageable

Primary files: storage/recovery backend module, Settings/recovery UI and tests.

- Add a recovery inventory showing date, origin, completeness, counts and size
  for automatic, before-clear, before-restore and raw preserved libraries.
  Distinguish a usable backup from forensic/damaged material.
- Provide preview and restore from the inventory using the existing staged,
  validated restore path and an explicit replacement confirmation. Where raw
  preserved data is readable, provide a safe conversion/recovery flow without
  editing the preserved original. Explain damaged material that cannot be opened.
- Add clear disk-usage reporting and explicit retention controls. Automatic
  rotation must not silently remove before-clear safety copies or the last
  verified recovery source. Require an explicit user choice for deleting
  preserved copies and show what will be lost.
- Treat inventory paths and metadata as untrusted. Restrict operations to known
  app-owned entries; defend against path substitution/symlinks and partial scans.
  Never make a live-library reference decision from an incomplete scan.

Exit: a non-technical user can find and restore the prior library entirely in
app, understand retained disk usage, and manage old copies without deleting live
attachments or the only recovery source unintentionally.

Local implementation progress (2026-11-09, batch 4): in-app inventory,
selected validated restore, private raw/legacy conversion with explicit image
choice, Keep Current Copy, and reviewed retention are implemented. Unknown/unsafe
material stays untouched; completeness/counts are shown after explicit preview.
Removal preserves an independent complete non-rotating copy and interrupted
removals remain discoverable. Bounds and support limitations are documented.
Local verification is recorded in batch-4 evidence; native platform acceptance
and representative-scale timing remain required before Phase 4 release sign-off.

## Phase 5 — establish performance and reduce maintenance risk

First measure, then implement changes justified by the results. The following
are proposed acceptance targets to confirm during Phase 0, not current measured
capabilities. Record test hardware; start with an SSD and 8 GB RAM reference
machine on each platform.

| Workload | Proposed target |
| --- | --- |
| Typical: 1,000 prompts, 20 folders, about 5 MB text and 200 MB images | Interactive cold launch within 3 seconds; search results within 150 ms p95; durable ordinary mutation within 500 ms p95 |
| Large: 20,000 short prompts and separately 2,000 folders | First usable page within 5 seconds; search within 500 ms p95; ordinary durable mutation within 1 second p95 |
| Backup/restore near supported aggregate limits, using valid fixtures below 50 MB JSON/512 MB archive limits | UI remains responsive, progress/error feedback is visible, memory is bounded by design; cancellation only at proven safe boundaries |
| Repeated saves/clear/restore and a multi-hour editing session | No unbounded memory, file-handle, staging-file or retained-backup growth outside documented retention choices |

Do not combine every per-prompt maximum into one unrealistic fixture. Include
boundary-rejection fixtures separately, and use 450 MB aggregate image fixtures
for near-limit performance tests to leave format overhead headroom.

Implementation sequence:

1. Benchmark foreign-key cascades and queries; add a versioned
   `prompts(folder_id)` index if beneficial. Inspect query plans and migration
   preservation, not just elapsed time on a tiny fixture.
2. Move expensive archive/decoding/storage work off the UI event path while
   retaining one serialized mutation coordinator. Add busy/progress state where
   work is long. Do not hold unrelated UI reads behind avoidable expensive work.
3. Replace whole-library rewrites with per-operation transactional persistence
   and committed revision numbers. Update in-memory state/events only after
   commit; define stale-edit handling. Retain the SQLite recovery and legacy
   preservation invariants, including migration tests.
4. Design backup scheduling separately from durable saves. Proposed policy:
   latest committed revision snapshotted within 60 seconds during normal use,
   plus mandatory verified safety backups before destructive replacement.
   Document that snapshot cadence is separate from the durability of an
   acknowledged save. Capture a consistent revision and its referenced images;
   coordinate cleanup so an in-progress snapshot cannot lose them. Surface
   backup failures and retry without claiming the snapshot succeeded.
5. Keep paginated/bounded DOM rendering; avoid full-library IPC copies for
   single-row changes when measurements show a bottleneck. Retain logical focus
   and search/sort behavior as data refreshes.
6. Split Rust command/state, backup/recovery and attachment ownership along the
   existing boundaries. Extract pure frontend state/validation into small tested
   modules. Adopt TypeScript incrementally only with a reproducible build and a
   demonstrated benefit; a framework rewrite is unnecessary for readiness.
7. Move touched CSS into clear component boundaries, remove the 57 known layout
   conflicts incrementally, and tighten inline-style/CSP dependencies where
   practical. Re-run visual, keyboard and reduced-motion checks after each slice.
   Replace hand-written date handling with a reviewed approach and test leap
   dates, boundaries and local display without changing stored UTC semantics.

Exit: targets pass or the product's supported capacity is explicitly revised
with user-visible limits and documentation. No performance change may weaken
preservation, validation, offline behavior or backup integrity. Remaining harmless
refactoring can continue in Phase 8 with a named owner and acceptance criteria.

## Phase 6 — verify installation, updates and operational support

Prepare signing early, perform final artifact tests after code stabilization.

- Obtain project-controlled Apple and Windows signing credentials, configure
  least-privilege release access and document renewal/revocation/key custody.
  Verify macOS signing/notarization and Windows signatures on final downloaded
  artifacts. Do not promise removal of reputation-based OS warnings solely
  because a binary is signed.
- Build the release candidate through the pinned workflow and test installation,
  first launch, prompts/images/clipboard, native window controls, shortcuts,
  autostart, tray, second launch, offline use and uninstall on clean machines.
- Test upgrade from the available previous installer and legacy JSON fixtures,
  including customized preferences and attachments. Verify the app-data
  identifier/location stays stable, backup files survive, and uninstall/reinstall
  behavior matches documentation. Handle running-app upgrades and file locks.
- Define a manual signed-installer update path for the first accepted release.
  Provide in-app Help explaining how to find the version and update safely.
  This permits normal operation to remain offline.
- Treat automatic updates as a separate optional network feature: explicit UI
  disclosure/choice, narrow CSP/network permissions, signed metadata/artifacts,
  interruption/tamper tests and stable/beta separation. Keep it disabled unless
  all of these are implemented and validated. Do not accidentally enable it by
  adding an updater plugin.
- Write support runbooks for failed launch, save failure, missing/corrupt images,
  failed backups, corrupted library, shortcut conflicts, low disk space, upgrade
  failure and signature/installer problems. Prefer in-app recovery instructions.
- Document rollback: retain the previous signed artifact and verified backup;
  never install an older app over a newer incompatible database. Restore a copy
  into an isolated test profile first. Test the documented rollback procedure.

Exit: final installer hashes, signatures, SBOM and clean-machine acceptance
records agree on the candidate version; update/reinstall/rollback procedures are
usable and proven. If credentials remain unavailable, retain draft/private
unsigned testing status under the existing release decision.

## Phase 7 — close the review loop and approve user operations

Use the exact packaged candidate, not a later working tree.

1. Run all mandatory local/CI checks and the native acceptance matrix. Re-audit
   security, backend, frontend and release behavior after the final fixes.
2. Run a controlled trial with representative non-technical users using synthetic
   or explicitly approved data: install, create, reuse, back up, clear/recover and
   update without terminal assistance. Proposed trial: five working days; expand
   it if meaningful defects or platform gaps appear.
3. Record every defect with severity, reproduction, affected platform, preservation
   impact, owner and regression. Fix, repeat the failed test, run adjacent
   journeys, then run the whole release gate. Never retry away a flaky failure:
   identify and resolve its cause or keep the gate failed.
4. Repeat until critical/high defects and task-blocking medium defects are zero,
   no validation failures remain, and all required evidence is current. Cosmetic
   low-severity defects may be explicitly accepted with owner/rationale; if the
   chosen scope is literally zero known issues, fix them before approval as well.
5. Engineering and product owners record readiness against the criteria below.
   Publishing remains a separate explicitly authorized action.

Release approval requires:

- All A1–A9 regressions pass and all remaining audit items have evidence of
  completion or a justified non-blocking follow-up disposition.
- No unaccepted data-loss, corruption, security, essential accessibility,
  installation, upgrade or recovery defect.
- Native macOS/Windows and supported architecture evidence is complete.
- Current dependency/build/security checks pass for the exact candidate.
- Signing/distribution conditions under the project release decision are met.
- Common operation and recovery require no account, terminal or cloud service.
- Privacy, support, backup cadence, limits, retention and update documentation
  match the actual behavior; a user can recover and obtain help through the app.

## Phase 8 — finish remaining audit improvements

These items remain in scope for closing the full improvement list. They need
not delay an otherwise safe first release when the existing replacement/import
workflow and architecture pass all acceptance gates.

- Add import merge/duplicate/replace modes with a preview of name/ID conflicts,
  settings impact, attachment counts and storage requirements. Define conflict
  rules before coding; use new identities where appropriate, transactional
  changes and mandatory safety backups. Test cancel, collisions, missing images,
  capacity overflow, repeated import and failure preservation.
- Add undo for prompt/folder deletion with bounded retention and clear expiry.
  Preserve image references until the undo window expires, handle undo after
  another window edits data, and prevent resurrection of stale relationships.
- Finish remaining backend/frontend/CSS modularization in behavior-preserving
  slices. Retire the CSS conflict baseline only when each conflict is removed
  and its layouts verified. Close the TypeScript/date-handling decisions with
  recorded rationale rather than assuming a rewrite is mandatory.
- If automatic updates are desired, complete the optional network/update design
  and verification from Phase 6 before enabling it. Manual signed updates remain
  the supported fallback.

Exit: each follow-up is implemented/tested or explicitly declined as a product
choice with rationale. Unfinished work stays visible in the roadmap.

## Audit coverage and mandatory checks

| Audit item | Implementation/verification location |
| --- | --- |
| A1–A4; ROI 1–4 | Phase 1; regression/native verification again in Phases 6–7 |
| A5–A8; ROI 5–8 | Phases 1 and 3; native conflicts/concurrency in Phases 6–7 |
| A9; ROI 9 | Phase 1 hostile archive and resource-limit corpus |
| ROI 10–11: platform acceptance and signing | Phases 0, 6 and 7 |
| ROI 12: pinned supply chain | Phase 2 |
| ROI 13–15: native tests, accessibility, diagnostics | Phase 3 |
| ROI 16: recovery inventory/retention | Phase 4 |
| ROI 17–18: indexes, scale and persistence/backups | Phase 5 |
| ROI 19: import choices and undo | Phase 8 |
| ROI 20: modularization and CSS | Phases 5 and 8 |

For every implementation handoff, run the smallest relevant checks while
iterating, then:

```bash
npm run check
npm test
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git diff --check
```

Also run browser interaction/layout checks for UI work, focused Rust success and
preservation-on-failure tests for persistence/recovery/cleanup work, and
`npm run build` plus platform installer testing for release/installer changes.
Keep native acceptance evidence distinct from browser stubs. Review generated
Tauri schemas only when legitimate configuration changes require regeneration.
Update README for user-visible behavior, MEMORY for durable invariants and
ROADMAP only when an outcome is actually complete. Keep release versions in sync
when a release is explicitly requested.


## Execution status — fifth batch (performance, partial)

Measured text/image workloads and the folder foreign-key access path before
optimization. Implemented the versioned folder index and prepared statements,
bounded SHA-256 validation proofs, worker-based native library commands with
committed reads, pending-operation input guards and isolated image import cleanup.
The follow-up review found full-resolution image galleries and clipped large-grid
cards; bounded lazy previews and content-height rows address those defects.

Phase 5 remains partial. Full-library persistence/IPC, revision-based stale-edit
handling and separate backup scheduling are unchanged. Measure the candidate
with the included runners and retain baseline/candidate evidence; native launch,
peak memory, long-session soak and platform journeys still require acceptance.
No phase, installer or release is approved by these repository changes.


## Execution status — dependency audit reopened (batch 6)

The verified official cargo-audit 0.22.2 tool found nine vulnerability entries in
the batch-5 lockfile using the latest RustSec DB snapshot. Dependency remediation
now takes priority over further performance acceptance or packaging. SQLite,
quick-xml parent chains and ZIP must be upgraded with storage/restore/crash
regressions retained. Soundness/yanked warnings receive target-specific review;
none are silently suppressed. Browser tooling npm audit is clean. The 500 ms
image-save budget still misses at ~637 ms after ARM acceleration and remains open.


Batch-6 follow-up: patched versions now yield zero vulnerability entries.
Independent old-engine/backup fixtures and a scoped warning policy have been
added. CI uses the pinned scanner and a fresh shallow DB snapshot, runs daily,
retains source identities and fails unknown/expired/changed warning conditions.
Native, performance, distribution and complete notice/SBOM gates remain open.


## Execution status — preservation review continuation

Implemented bounded schema validation before library queries/writes, missing-file
recovery, protection of older automatic backups before recovery starts fresh, and
read-only recovery of original migration JSON. Image-directory links and incomplete
cleanup scans stop before deletion. Non-finite cosmetic settings normalize before
load/export. Prompt/folder mutations compare the reviewed baseline under the
mutation lock; stale editor failures preserve drafts and refresh committed rows.
Focused success/preservation tests and browser regressions accompany these fixes.
Persistent revisions and full native cross-window acceptance remain outstanding.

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
