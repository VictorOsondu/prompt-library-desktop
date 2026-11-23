# Native desktop acceptance procedure

Status: ready to execute; **no native journey has passed yet**. This procedure
complements the [acceptance matrix](acceptance-matrix.md). It does not replace
the automated evidence or approve a release.

## Environment and evidence

Use a disposable OS account or VM with synthetic data. The production identifier
is `com.promptlibrary.desktop`; running another copy in the same account is not
an isolated test profile. Changing `HOME`, launching from another folder, or
using a debug build does not establish isolation. Do not rename, corrupt, remove,
or open the existing user's library for these checks.

Run a separate results record for macOS ARM, macOS Intel, the minimum declared
macOS version (currently 10.15), and Windows x64. Record exact OS/build, CPU,
memory, webview version where available, display scale, input devices, screen
reader/version, tester and UTC date. Minimum-version and architecture claims
require execution on that environment; compatibility settings are insufficient.

Copy [native-result-template.md](native-result-template.md) to a new evidence
file. Record the source manifest/hash and installer SHA-256 before installation.
Keep installer and evidence copies outside the build output, which is overwritten
on rebuilding. Record install origin and security prompts. An ad hoc macOS seal
proves resource integrity only; publisher trust and notarization have separate
results. Test the real packaged app, real dialogs and real IPC throughout.

Batch 7 provides a historical macOS ARM candidate. Later release-tooling changes
have separate source-bound validation; this DMG does not represent the latest
worktree. Consult [the resume handoff](resume-handoff.md) and select/rebuild the
intended candidate before recording final acceptance:

- Source SHA-256: `64ca548b699f636fc3835fa4f8d1df095db6b4bc2b08d3e7c6ca3737b3077276`.
- Version: `1.0.0`; identifier: `com.promptlibrary.desktop`.
- DMG: `Prompt Library Desktop_1.0.0_aarch64.dmg`.
- DMG SHA-256: `b54bbf5b99d8bb3df58fa75b27173d49d5879f63836f0d015dd13a58210791dc`.
- [Build and inspection evidence](evidence/validation-batch-7.json): ad hoc
  resource integrity verified; no installation, launch or publisher verification.

Rehash the actual candidate before use. A different hash needs its own build
record. Do not infer Windows or universal-build results from this ARM candidate.

## Synthetic fixture and checkpoints

Use only original synthetic text and locally created test images. Prepare one
small PNG, one JPEG and one valid animated image, plus an invalid file named
`invalid.png`. Use the same valid image in two prompts to test shared references.
Never use real clipboard contents, personal images or imported prompt packs.

Create folders `Alpha` and `Beta`. In Alpha create `Zulu – café 😀`, text
`Hello {{person}}. Topic: {{topic}}. Repeat {{PERSON}}. <b>literal</b> & "quotes"`,
tags `acceptance` and `unicode`, and attach the shared PNG. Create `Alpha sample`
with distinct text and the same PNG. Put a third prompt in Beta. Document the
exact saved values and expected folder/prompt/image counts after construction.

Export a complete portable backup called checkpoint A. Restore it and compare
every prompt, folder, tag, favorite and attachment before using it as a known-good
checkpoint. For each later destructive scenario, start from a verified checkpoint
in the disposable environment. Keep an external copy outside app-owned storage.
Do not treat an archive's filename or presence as proof it is usable.

## Journeys

Record each row separately. A row passes only if every stated expectation is
observed. Record unsupported setup as blocked, with the missing prerequisite.

| ID / matrix mapping | Steps | Required observations |
| --- | --- | --- |
| N-01 / UX-01, DIST-02 | Install in a clean account; launch offline without developer tools. Decline starter prompts; restart using tray Quit first. | App opens without account/key/configuration; library stays empty; no starter prompts appear without consent; no unexpected autostart. Record actual installation/security prompts. |
| N-02 / UX-01 | Add starters explicitly. Edit one; add starters again. | Starter choice works, no duplicate entries, existing edited text is preserved. Record counts before/after each action. |
| N-03 / UX-02 | Restore empty checkpoint or fresh disposable account; build the fixture. Rename/reorder folders, move a prompt, favorite/unfavorite, edit, delete a test prompt and restart. | Each committed change persists exactly once; unaffected prompts/images remain; deleting the last folder is refused. |
| N-04 / UX-02, SEC-01 | Search fixture name, body and tags in the selected folder; clear search; exercise each sort. Include Unicode and markup-like text. | Correct matching and ordering within the current scope; clearing search restores cards; text remains literal in cards, editor, dialogs and previews. |
| N-05 / UX-01, UX-05 | Copy the variable prompt, cancel once, then fill fields and copy into a disposable plain-text editor. Copy a plain prompt too. | Cancel leaves clipboard unchanged; repeated case-insensitive variable is filled consistently; punctuation/Unicode survive; reported success matches actual clipboard contents. |
| N-06 / UX-03, SEC-02 | Browse, paste and drop test images; open original and close it by keyboard. Try invalid image, cancel image picker, remove an attachment and cancel the editor. Delete one of the two shared-image prompts. | Valid images survive restart; invalid input shows actionable error without losing draft; cancel creates no prompt; remaining prompt's shared image still opens; focus returns from original-image dialog. |
| N-07 / UX-03, A11Y-01 | Save twice rapidly; press Save then Cancel/Escape; try typing while save is pending. In a private fixture, make persistence fail using a scoped OS file lock/permission setup; save, restore access and retry. | No duplicate or partial save; pending input cannot change submitted content; failed save preserves draft/images/focus and previous committed data; retry works. If failure cannot be induced reliably, record that subcase blocked. Never fill the host disk. |
| N-08 / UX-04, R-037 | Open prompt editor; restore a checkpoint containing a changed copy of that prompt through a supported route, or otherwise produce a genuine concurrent change. Attempt stale save/delete. | Stale action is rejected, current saved content survives, draft remains reviewable and committed rows refresh. If UI prevents the overlap, record the actual scope tested; a blocked overlap is not evidence of conflict handling. |
| N-09 / UX-04 | Open folder-delete confirmation; use Quick Save to add to that folder before confirming. Repeat around folder rename if achievable. | Confirmation cannot delete newly added prompts or act on a renamed scope silently; refresh/review works. Record whether native modal behavior permits this ordering. |
| N-10 / UX-04, UX-05 | Activate global Quick Save while another app has focus; choose folder, save, cancel, reopen, rapid-save and save while main window changes folder. | Window appears/focuses correctly; one prompt per save in intended folder; cancellation adds none; main window reflects committed change; fresh Quick Save is usable. |
| N-11 / UX-05, OPS-02 | Choose a free shortcut, then one held by a disposable helper app. Exercise preferred/default conflicts and restore a backup containing a conflicting shortcut. | Working binding survives failed replacement; Settings reports actual active/fallback/unavailable state. Restore remains successful even when its preferred shortcut is unavailable. Remove helper registration afterwards. |
| N-12 / UX-05 | Close main window, reopen from tray, launch app again, show/hide repeatedly, then tray Quit. Enable autostart, log out/in in disposable account; disable and repeat. | Close hides consistently, second launch reveals the same instance, only one writer/tray instance exists, Quit exits. Autostart is opt-in, starts as documented and stops after disabling. |
| N-13 / SAFE-03, SAFE-06, UX-03 | Cancel backup picker, export checkpoint A, change content, preview restore and cancel. Preview again, replace external source with a different file, then confirm; finally select original A afresh and restore. | Picker/preview cancellation leaves live data unchanged; changed source requires reselection; successful restore matches preview and keeps complete pre-replacement safety copy. Verify that copy via in-app preview/restore in a separate disposable checkpoint. |
| N-14 / SAFE-05, SEC-02 | Select truncated/invalid archive, invalid-image archive and unsupported-version fixture from automated test corpus. Preview each. | Clear rejection, same live data after restart, original external archive untouched, recovery remains available if already active. Record exact fixture hash; do not weaken validation to continue. |
| N-15 / SAFE-03, OPS-01 | From A, Clear Library; find before-clear copy through app; restore it. Keep Current Copy, create a second independent complete copy, review removal, cancel, then review/remove only the selected disposable copy. | Clear creates verified safety backup first; in-app restore recovers fixture including images. Removal cancellation changes nothing; final independent copy and live library cannot be removed; only reviewed copy disappears. |
| N-16 / SAFE-01, SAFE-02, OPS-01 | Quit; preserve hashes/copies of fixture DB/images. In disposable data only, replace DB with known corrupt fixture; launch; review support report; restore A. Repeat separate trial with missing DB and existing backups; choose start fresh. | Recovery blocks normal mutations; originals remain preserved; report is accessible; restore works. Missing DB does not silently initialize; start fresh retains older copies outside rotation. Hash preserved originals after recovery. |
| N-17 / SAFE-09, OPS-02 | In disposable account, make automatic backup destination temporarily unwritable with scoped OS controls; commit a prompt; restart; restore access and save again. Run health check with one missing and one damaged synthetic attachment. | Committed prompt survives snapshot failure; persistent warning explains next action; healthy later backup clears warning. Health distinguishes missing/damaged images without rewriting originals. Record how the failure was induced and reversed. |
| N-18 / OPS-02, SEC-03 | Open Help/About offline; preview support report, cancel save, then save outside library. Inspect report for synthetic private markers. Observe app-attributable traffic during launch, copy, images, backup, restore and help with network available, then repeat disconnected. | Version/help accessible offline; saved report matches preview and contains no prompt/name/tag/path/clipboard markers. No app network request is observed within stated observation method/window; all normal actions work disconnected. Do not attribute unrelated OS traffic to app. |
| N-19 / A11Y-01, UI-01 | Keyboard-only complete create/edit/copy, Settings, backup/restore, recovery, retained-copy review, support and Quick Save. Repeat essential flows with VoiceOver or Windows screen reader. Test 800×550, display scaling, light/dark, reduced motion and available contrast settings. | Names/roles/states and status/errors announced; visible focus, sensible order, containment and return focus; no keyboard trap or clipped required controls; contextual actions visible on focus; window drag/maximize/restore work. Log reader commands and actual announcements. |
| N-20 / PERF-01 | Time cold launch after full Quit and warm launch separately; typical text fixture, representative photos/animation and near-limit fixture. Record end-to-end save/backup, UI response and total app+webview peak memory; run repeated edits/restore/image opening over a recorded soak duration. | Compare measured samples with the plan's proposed budgets; no freezes, growing resource trend or lost data; separate first-use/cold/warm results. Synthetic storage timings cannot stand in for this row. Record all samples and failures, not only averages. |
| N-21 / DIST-02, DIST-03 | In clean snapshot, install known prior package, build checkpoint A, Quit, upgrade to exact candidate; verify fixture and backup/recovery. Uninstall and reinstall under documented data-retention policy. In separate snapshot, try documented manual rollback using independently preserved portable copy. | Upgrade preserves content/settings/images without manual repair; install paths/shortcuts correct; uninstall behavior recorded explicitly. Older app never consumes newer unsupported DB silently. If no verified prior artifact or rollback procedure exists, record blocked and keep release gate open. |

## Failure handling and sign-off

On any data loss or unexpected replacement, stop that scenario, preserve the
disposable VM/account snapshot and evidence, and add a defect before retrying.
Record the failed attempt even if a later run passes. Fixes need a regression
test where practical, the full required checks, a new candidate build/hash, and
reruns of affected native rows. Revalidate the final candidate across the whole
required matrix before release approval.

Keep synthetic clipboard/shortcut/autostart changes confined to the disposable
account; undo helper registrations and test autostart settings at the end.
Keep evidence and verified external checkpoints before discarding the account.

The release owner reviews every failed/blocked/pending row, supported-platform
coverage, accessibility, UAT, dependency notices/SBOM and publisher signing.
Passing this checklist on one local Mac does not close those other gates.
