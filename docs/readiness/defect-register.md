# Readiness defect and dependency register

Created 2026-11-09. Implementation owner: Codex unless a different owner is
specified. Existing audit findings A1–A9 are implemented in the dirty baseline;
the audit and acceptance matrix retain their verification scope and native gaps.

| ID | Severity/type | Reproduction/evidence | Required fix | Status / acceptance |
| --- | --- | --- | --- | --- |
| R-001 | Medium, data portability | Export sums library/image data but not final ZIP headers/central directory; near-limit output may exceed the 512 MB restore-file limit | Check final archive length before replacing the destination; boundary regression preserves old backup | Closed in local automated evidence / SAFE-05 |
| R-002 | Medium, confirmation consistency | Original external path is hashed, then opened again later by restore; a file can change in the gap | Preview and restore a private bounded snapshot, verify source changes, clean abandoned selections | Closed in local automated evidence; native picker still pending / SAFE-06 |
| R-003 | High, attachment preservation | Archive references `Photo.png` and `photo.png`; a case-insensitive extraction path can overwrite one with the other | Reject portable case aliases and create staged attachments exclusively | Case-alias fix verified locally; native alias verification pending / SAFE-07 |
| R-004 | Medium, archive/resource coverage | Missing max-prompt starter, failed-save rollback and durable-save/failed-backup regressions | Add tests for both limits and failure semantics | Named coverage gaps closed in local automated evidence / SAFE-08, SAFE-09 |
| R-005 | High, testing gap | Original crash-boundary tests only simulated files | Added 26 actual subprocess termination cases plus injected I/O/rollback failures; test-only hooks excluded from shipped binary | Local process/restart and scoped failure matrix verified; native Windows locks and physical power-loss testing remain open / SAFE-04 |
| R-006 | Medium, cross-platform names | Device aliases/normalization and collision behavior require broader coverage than simple path-separator checks | Extend filename corpus; reject collisions before live replacement | Case-alias fix verified locally; native alias verification pending / SAFE-07 |
| R-007 | High, validation bypass | zip 8.6.0 builds an internal name map that silently collapses duplicate physical entries; the old duplicate/count check could not detect these | Bounded ZIP/ZIP64 central-directory preflight before decoder allocation; compare physical counts and reject duplicate names | Closed in local automated corpus and ZIP64 evidence / SAFE-05 |
| R-008 | High, filesystem preservation | Export to an existing directory could rename it aside before publishing a file | Reject directory destinations; clean staged files after failed publication; report preserved copy if rollback fails | Closed in local automated preservation evidence / SAFE-05 |
| R-009 | Medium, resource bounds | Legacy/recovery JSON and image reads could allocate complete files before checking size; a picked image could grow after metadata checks | Shared bounded reads before allocation and during streaming; aggregate actual selected bytes | Closed in local bounded-read evidence; animation review remains open / SAFE-05, SEC-02 |
| R-010 | Medium, export/restore consistency | Export could serialize a structurally invalid model or cosmetic references that restore normalizes away, producing an unrestorable archive | Validate against restore rules before writing, and reject normalization that would orphan attachment entries; malformed test fixtures bypass exporter intentionally | Closed in local automated export/model preservation evidence / SAFE-05 |
| R-011 | High, uncertain-state writes | A failed restore rollback could leave a readable replacement DB and pending journal while old in-memory data stayed writable | Refuse reload with a pending journal; replacement errors recheck storage and gate commands; show recovery after command errors | Backend regressions verified; new browser recovery-transition assertion pending approval / SAFE-02, SAFE-04 |
| R-012 | High, reset rollback portability | Reset rollback ignored rename errors; Windows cannot rename the preserved DB over a newly installed replacement | Remove incomplete replacement first, restore preserved original explicitly and report rollback failures | Real reset interruption and injected failure matrix verified locally; Windows runner pending / SAFE-04 |
| R-013 | Medium, animated-image validation | First-frame decode did not validate later animation frames; a corrupt later GIF frame was accepted | Decode GIF/APNG/WebP frames sequentially, cap 200 frames and 80M decoded animation pixels | Exact/over-limit GIF/APNG/WebP, cumulative budget and later-frame preservation regressions pass / SEC-02 |
| R-014 | High, preservation completeness/durability | Incomplete directory scans could be skipped; copied data was not explicitly synced, and read-only handles cannot flush on Windows | Fail incomplete/non-regular scans, copy to private exclusive writable files, sync files/directories, retain originals on failure | Scoped failures, unexpected entries and read-only-source regressions pass locally / SAFE-04 |
| R-015 | Medium, supply-chain drift | Mutable action refs, runtime defaults and unversioned browser installs made CI inputs drift | Verified full action commit pins, exact runtime/CLI versions, isolated browser lockfile, update proposals and lint gates | Local pinned runtime/tooling checks pass; remote platform CI and fresh RustSec evidence pending / BUILD-01, SEC-04 |
| R-016 | High, shortcut availability | Replacing a shortcut unregistered the working binding before discovering a conflict | Register replacement first; roll back if old release fails; track actual/fallback/unavailable/uncertain state separately from preference | Registrar success/conflict/rollback tests and browser status coverage; actual OS conflict journey pending / UX-05 |
| R-017 | Medium, misleading health | Existing corrupt image files were counted without decoding and could be reported healthy | Validate bounded stored bytes and report unusable references separately; never modify originals | Healthy/corrupt/missing/path preservation tests and browser status coverage / SAFE-01, OPS-02 |
| R-018 | Medium, operations/support gap | Shortcut and cleanup failures lived only in transient errors/logs; no private in-app support report | Persistent warnings, cleanup retry, offline Help/About, exact preview and token-bound allowlisted local export | Core privacy/file-preservation tests and browser cancel/error/retry/recovery flows; native dialogs pending / OPS-02 |
| R-019 | Medium, keyboard/minimum-size access | Settings lacked focus containment/restoration; expanded recovery help overflowed the minimum window | Dialog semantics, inert inactive panels, scoped keyboard handling and scrolling recovery card | Browser keyboard/minimum-window regressions; native screen-reader acceptance pending / A11Y-01, UI-01 |
| R-020 | Medium, recovery discoverability/retention | Preserved databases, separate images and safety archives lacked an in-app inventory or explicit space management | Bounded inventory, explicit raw image pairing and private conversion, selected restore, Keep Current Copy, token/digest-reviewed removal with independent complete-copy guard | Rust/Node/browser regressions and two actual removal-process interruptions; native file-lock/accessibility checks pending / OPS-01 |
| R-021 | Medium, modal focus | A recovery-status error could move focus behind a higher support/inventory dialog | Keep recovery visible without stealing focus from an active higher dialog | Browser error/recovery focus coverage; native screen reader pending / A11Y-01 |
| R-022 | High, macOS artifact integrity | Default app build had only a linker signature; strict bundle verification failed because Info.plist/resources were not bound | Set Tauri's ad hoc pseudo-identity and enforce strict resource verification in the mounted DMG smoke check | Local app/DMG rebuild and verification recorded in batch 4; publisher signing/notarization and clean-machine gates remain pending / DIST-01, DIST-02 |
| R-023 | High, UI availability | Synchronous Tauri commands performed storage/decoding/archive work on the native event path; asynchronous conversion exposes uncommitted memory to concurrent reads unless coordinated | Run library commands on blocking workers; coordinate committed reads; test failed-write visibility and worker thread | Implemented in batch 5; local validation record; real native responsiveness remains PERF-01 |
| R-024 | Medium, scale | Missing folder FK index causes full prompt scans during cascades; baseline controlled median 3,391 ms versus 100 ms with an index | Atomic versioned folder index migration and prepared inserts, preservation/query-plan tests and repeatable measurements | Implemented in batch 5; candidate distributions in evidence; full persistence/revisions remain planned |
| R-025 | High, resource availability | Up to 100 visible cards each eagerly loaded every full-size image; valid attachments could exhaust webview memory | Native serialized 256-pixel still previews, two concurrent lazy IPC loads, stale-result cancellation, offscreen unload, three card previews, explicit original-image dialog | Rust preservation/bounds and browser image-heavy fixtures; native peak-memory soak pending / SEC-02, PERF-01 |
| R-026 | Medium, async draft/image races | Editable inputs during delayed save and old import/preview responses could alter a newer editor or delete its identical pending image | Freeze pending inputs, reject duplicate actions, serialize import/cleanup, isolate view generations and settle FileReader failures | Node/browser pending/failure/stale-image regressions; native cross-window revision handling pending / UX-03, UX-04 |
| R-027 | High, large-folder usability | Browser fixture with 100 cards produced 46-pixel rows that clipped titles, copy actions and images | Use content-height implicit grid rows and prevent image gallery shrinking; assert card children fit | Implemented in batch 5; browser full-card bounds regression / UI-01, PERF-01 |
| R-028 | Medium, keyboard access | Card actions and image removal used zero opacity until pointer hover, hiding focused controls from keyboard users | Reveal contextual actions on focus within their container and assert focused opacity | Implemented in batch 5; browser regression / A11Y-01 |
| R-029 | Medium, input integrity | Delayed editor autofocus could fire between field selection and typing, redirecting text into the name field | Focus synchronously on dialog entry; Quick Save respects an already focused control | Implemented in batch 5; browser rapid field-fill regression / UX-03, A11Y-01 |
| R-030 | Medium, image-heavy save latency | A 211 MiB fixture took up to 1.38 s despite decode caching; sha2 0.10.9 defaults to software on ARM | Enable the official runtime-detected ARM backend only for aarch64; lock the added crate; prove reference digests and unchanged x64 feature graphs; remeasure | Implemented in batch 5; pre-fix measurements preserved; final evidence determines budget status / PERF-01 |
| R-031 | Medium, draft resource limits | Repeated browse/paste/drop could accumulate more than 50 draft images before backend save rejected them; closed drop loops kept reading | Enforce room before reads/imports, stop closed drop loops, clean excess picker results while preserving existing draft | Implemented in batch 5; browser limit/cleanup regressions / SEC-02, UX-03 |
| R-032 | High, bundled dependency security | Fresh RustSec DB d9cb059f reports nine entries: SQLite 0.35, quick-xml 0.38/0.39 and zip 8.6; informational soundness warnings and two yanked versions also found | Upgrade the affected direct and parent dependencies, preserve archive/storage validation, rerun full failure/crash checks and current exact-lockfile audit | Patched versions scan with zero vulnerability entries; old-engine/format preservation tests pass; final candidate validation and native acceptance pending / SEC-04 |
| R-033 | Medium, audit enforcement | Fresh advisories and unknown/changed informational warnings were not fully reviewed by source/target/feature; action wrapper used checks-write | Pinned scanner, daily audit, exact warning reviews with 30-day expiry, supported-target feature conditions, security version floors, retained lock/DB identities and read-only workflow permissions | Implemented in batch 6; policy rejection tests and local scoped review pass; remote CI pending / BUILD-01, SEC-04 |
| R-034 | Medium, modal draft/focus safety | New/Search/Sidebar workspace shortcuts remained active inside the editor; New could replace an unsaved draft and Search moved focus behind the dialog | Suppress these workspace actions while a modal editor is active; preserve normal text keys, Save and Escape | Implemented in batch 6; browser Control/Command draft/focus regressions / UX-03, A11Y-01 |
| R-035 | High, database availability/data preservation | Unexpected schema objects or missing tables could reach library queries or be silently repaired | Validate bounded shipped catalog and migration markers before integrity, counts and writes; preserve unsupported files | Implemented; schema and raw-copy rejection regressions / DATA-01, SEC-02 |
| R-036 | High, missing-file recovery | Missing DB plus old files could initialize an empty library; fresh recovery could rotate earlier automatic copies | Enter recovery, require existing DB for saves, protect automatic copies before recovery replacement, expose read-only migration source | Implemented; missing-file, interrupted rename and original-source regressions / DATA-01, OPS-01 |
| R-037 | High, stale edits/destructive scope | Delayed editors and folder confirmations could overwrite newer saved changes or delete newly added prompts | Compare detached reviewed values under the mutation coordinator; preserve failed draft and refresh rows | Implemented; Rust comparison and browser draft/focus regressions; native multiwindow pending / UX-03 |
| R-038 | Medium, attachment preservation | Linked/replaced image folders and incomplete scans were unsafe; Retry Cleanup could remove a pending background | Reject directory links, collect bounded complete candidates before removal, block renderer cleanup with pending image work | Implemented; filesystem failure and browser pending-background regressions / DATA-01, UX-03 |
| R-039 | Medium, backup validity | Non-finite cosmetic numbers serialized as null and made successful exports unrestorable | Normalize cosmetic values and serialize validated data | Implemented; invalid-settings load/export/restore preservation regression / DATA-02 |
| R-040 | High, bounded live reads | Live database loads lacked aggregate allocation bounds applied to recovery imports | Check bounded table cardinalities and cumulative byte lengths before row collection/migration | Implemented; over-limit reads preserve database bytes / DATA-01, SEC-02 |
| R-041 | Low, operation feedback | Failure notices used a green success check and were not live announcements; an earlier timer could hide a newer notice | Use neutral information styling and a polite status region; replace the previous hide timer | Implemented; browser notice semantics checked / A11Y-01, UX-03 |
| EXT-01 | Release dependency | No signing credentials recorded in project memory | Project owner arranges credential ownership; retain unsigned drafts | Awaiting external credentials / DIST-01 |
| EXT-02 | Release verification dependency | No clean Windows/Intel/minimum-macOS test evidence available locally | Assign QA owner and environments; run final native matrix | Pending external environment / DIST-02, A11Y-01 |
| EXT-03 | Release security dependency | Fresh lockfile audit now attached and fails with nine entries | Remediate dependency versions and review residual warnings against supported targets | Local remediation/audit/policy pass; final candidate and remote CI evidence required / SEC-04 |
| EXT-04 | User acceptance dependency | Trial owner/participants not assigned | Project owner schedules controlled non-technical user trial | Pending / UAT-01 |

A defect closes only with a reproduction/regression result for the fixed source.
A task may be implemented while native evidence remains pending. Every newly
found regression is added here; retries never convert an unexplained failure
into a passing result. Dependencies do not block unrelated repository work.

## First-batch evidence

Local automated validation: 16 Node/tooling tests, 63 Rust tests, full project
checks, clippy with warnings denied, and browser layout/interaction/cancellation
checks passed. `evidence/source.json` identifies the tested application source;
`evidence/validation.json` binds the results to that fingerprint and log hashes.
R-005 and the broader R-006/native checks remain open. No installer, signing,
clean-machine, screen-reader, performance-budget or user-trial sign-off is implied.

## Second-batch evidence

See `evidence/validation-batch-2.json`, `evidence/source-batch-2.json` and the
referenced per-command logs. The candidate has 19 Node/tooling tests and 76 Rust
tests plus the child fixture executed by its parent matrix. Both runtimes were
installed at their exact pinned versions for validation.

macOS arm64 DMG packaging succeeded outside the sandbox with Cargo locked.
`hdiutil verify`, read-only mount inspection, app identifier/version/architecture
and absence of test-only environment hooks passed. This is local artifact
inspection, not clean-machine installation, signed publisher verification or
native interaction acceptance.

Browser revalidation for this batch is pending explicit approval. Automatic
permission review timed out twice before launching Chrome; the safe in-sandbox
attempt could not launch it. The prior batch's browser pass is not current
coverage for the new recovery transition. Default/CI-mode in-sandbox DMG builds
failed at `hdiutil create` with “Device not configured”; the outside-sandbox build
and read-only inspection succeeded without changing the product configuration.


## Second-batch browser follow-up

The user's continuation authorized the pending browser run. It passed against
batch 2's unchanged source; see `evidence/browser-batch-2-approved.txt` and the
follow-up entry in its validation record. The approval-related pending status
above is historical, not an outstanding browser gate.

## Third-batch verification

Operational UX/support changes and related regressions are recorded in
`evidence/source-batch-3.json` and `evidence/validation-batch-3.json`. During
iteration a report-field-count assertion was corrected to the intended 12-field
allowlist, a test-script syntax error was corrected, clippy required simplifying
the fault-injection publish expression, and browser checks found actual recovery
help overflow. The overflow is fixed with a bounded scrolling card. Failed checks
were diagnosed rather than discarded as flakiness. Native/platform gates remain
open; no production approval is implied.

Final visual review also found an undefined report-preview background variable
and inherited low-contrast action styling. The report now uses defined, opaque
theme surfaces and scoped button styles; light/dark text and action contrast
checks and minimum-height screenshots supplement the interaction checks.


## Fourth-batch verification

Batch 4 adds retained-copy management and two real removal interruption cases,
without changing the portable backup format, application identity or capability
scope. Validation is bound by `evidence/source-batch-4.json` and
`evidence/validation-batch-4.json`. A clippy boolean-expression finding was fixed;
preview caches now discard stale selections before a new check; inventory refresh
failures clear all actions. Screenshots use explicit evidence prefixes so reruns
do not rewrite historical batch records.

During batch-4 iteration, the full suite exposed fixture mistakes: noncanonical
background names were correctly normalized/rejected by existing export rules,
and a byte-preservation assertion took its baseline before unrelated successful
saves. Fixtures now use real content-addressed images and capture the baseline
immediately before the failure under test. Validation was not relaxed. The
inventory footer was made sticky and initial scroll anchoring reset so Close and
maintenance actions stay visible without hiding the heading at minimum height.

The raw-image fixture also initially expected an error for a damaged source
image. The existing portable-export contract omits unreadable image bytes and
reports missing attachments; incomplete restoration requires an explicit choice.
The regression now asserts the missing count and absence of damaged bytes, then
verifies a separately selected preserved image folder produces a complete copy.
This preserves the existing partial-recovery contract rather than weakening image
validation.

Artifact review of the first batch-4 app found an unsealed bundle. The failed
identity/structure record is preserved as `macos-app-batch-4-unsealed.json`.
Official Tauri ad hoc signing configuration is applied and release smoke checks
now require resource verification. No publisher credentials or account were used.
Source: [Tauri macOS ad hoc signing](https://v2.tauri.app/distribute/sign/macos/#ad-hoc-signing).

The final storage-location cross-check found that pre-existing before-restore
archives live in backups/, outside the automatic rotation prefix. Inventory now
recognizes them there, keeps automatic entries protected, and also recognizes
interrupted removals in that location. A regression uses the actual restore path
to create, discover and safely remove such a copy while retaining another complete
source.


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

R-042 (batch 7): the final review found that new aggregate read bounds were not
yet enforced before save commit. The same SQL limits now run inside the write
transaction; a two-row 52 MiB text fixture proves rollback preserves the database,
automatic backup and reopen behavior. This follow-up supersedes batch-6 packaging
for the final source.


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


## Release assembly integrity correction

| ID | Severity / evidence | Fix | Validation and remaining scope |
| --- | --- | --- | --- |
| R-043 | Medium, release integrity: metadata job checked only file presence/count; it never recomputed downloaded installer digests. macOS smoke did not verify the promised universal architectures or bundle version/notices. | Verify exact asset inventory, streamed SHA-256 against one-entry safe manifests, release version/architecture filenames, basic CycloneDX contents and clean audit lock hash before draft upload. Check both Mach-O slices, bundle version and bundled LICENSE/NOTICE in macOS smoke. | Five regression groups cover tampering, missing/extra files, unsafe manifests, wrong identity, symlinks, empty/malformed SBOM and unrelated/failing audit. Remote universal/Windows jobs, clean machines, complete notice/SBOM review and publisher signing remain pending. |


| ID | Severity / evidence | Fix | Validation and remaining scope |
| --- | --- | --- | --- |
| R-044 | Medium, release source consistency: supply, checks, build and assembly checked out the mutable tag independently; equal versions/lockfiles could mask different source revisions. | Resolve once to a commit after version, push-event and main-ancestry validation; pin and assert every downstream checkout; retain and verify source identity; check remote lightweight/annotated tag before and after draft creation. | Synthetic Git and mocked API regression coverage, source-record assembly checks and enforced workflow graph. Remote CI and native platform execution remain pending. Post-check is not a remote tag lock; a failed already-created draft requires owner review before publication. |
