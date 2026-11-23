# Resume handoff — 2026-11-10

Work is paused at the user's request. The next session should continue the
existing audit and fixes, preserving all uncommitted work. Production readiness
is **6.6/10, private validation only**. No production approval, native acceptance,
commit, tag, release, publication or environment purchase is implied.

## Latest completed work and evidence

- R-043 verifies release asset checksums, exact asset inventory and metadata.
- R-044 resolves one release commit, pins all downstream jobs to it, retains a
  source record and checks the remote tag around draft creation. Those checks
  are not an atomic tag lock; a failed post-check can leave an unpublished draft
  requiring owner review.
- Last implementation validation: **46 Node + 132 Rust tests = 178 passed**;
  two Rust fixtures are intentionally ignored in the default suite. Code checks,
  Clippy with warnings denied, workflow checks, macOS ARM app-only build and
  resource/license inspection passed. Remote API coverage used mocks; remote CI
  was not executed.
- [Validation record](evidence/validation-release-consistency.json) and
  [source manifest](evidence/source-release-consistency.json) bind the tested
  source fingerprint
  `6fc79f52ddb2f37636b1ca592bc36457f49a57f734a1251c5c6d52c1540ea8fd`.
  This handoff updates documentation afterward; recapture source identity before
  the next candidate build. Do not claim that prior evidence binds new edits.
- The current app-only build is not a newly built DMG. The last DMG remains the
  historical batch-7 ARM artifact, SHA-256
  `b54bbf5b99d8bb3df58fa75b27173d49d5879f63836f0d015dd13a58210791dc`.
  See [native acceptance](native-acceptance.md) for its original source identity.
- No application was installed or launched against the user's live library.
  macOS resource sealing is ad hoc, with no verified publisher signature or
  notarization. Windows and universal native results remain pending.

## Next work and ownership

Engineering can continue reviewing code and failure paths, expanding meaningful
automated coverage, reviewing the complete third-party license/notice and SBOM
inventory, and fixing/retesting newly demonstrated defects. That work does not
all depend on the user. Full-library write/snapshot costs, native memory/startup
and soak measurements, and persistent revision design remain open engineering
topics; do not treat synthetic timings as native acceptance.

The user can provide a disposable desktop environment and later representative
usability participants. Signing/notarization require publisher credentials;
remote workflow execution requires authorized repository/CI access. Keep secrets
out of chat and the repository. Neither credentials nor purchases are authorized
by this handoff. Native checks use synthetic data only.

Run the 21 journeys in [native-acceptance.md](native-acceptance.md), recording
actual observations in a copy of [native-result-template.md](native-result-template.md).
Cover macOS ARM, Intel/minimum supported macOS and Windows x64, including real
shortcuts, clipboard, tray/autostart, cross-window edits, accessibility, offline
operation, installation, upgrade, recovery and uninstall. Fix failures and rerun
affected checks; final sign-off requires the final candidate's full matrix.

## Environment options discussed, not selected

Checked against official provider pages on 2026-11-10; recheck terms before
purchase. No service was provisioned and no account was created.

1. Start free with a separate Standard macOS user named `Prompt Library Test`:
   System Settings → Users & Groups → Add User. Log out of the personal account
   before the test session. This isolates per-user library data but shares the
   OS and machine-wide installation state; it is not a clean-machine or older-OS
   test. [Apple instructions](https://support.apple.com/en-ie/guide/mac-help/mchl3e281fc9/27/mac/27).
2. For Windows, borrow an Intel/AMD Windows 11 PC or consider
   [Windows 365 Business](https://www.microsoft.com/en-us/windows-365/business/windows-365-free-trial).
   Microsoft advertised a one-month trial with a credit card and automatic paid
   renewal. Confirm the actual Windows edition, x64 architecture, installation
   rights and reset options before using it as acceptance evidence.
3. [Parallels](https://www.parallels.com/products/desktop/download/) advertised a
   14-day trial; Windows licensing is separate. On this M1 Mac, the ordinary
   Windows ARM guest adds coverage but does not replace native Windows x64.
4. For additional Mac configurations, consider a
   [MacinCloud Dedicated Server](https://checkout.macincloud.com/select), advertised
   from US$49/month with admin access. Confirm CPU, required macOS version,
   installation rights and reset options before paying. Cheaper managed plans
   lacked administrator access.

Remote desktops may intercept shortcuts or redirect clipboard contents, so
record the connection method and corroborate those behaviors locally. No
environment choice has been received; ask what is available when resuming,
without assuming any subscription or access exists.

## Resume safely

Read AGENTS.md, MEMORY.md, ROADMAP.md and relevant source/diffs first. The
worktree contains extensive earlier changes and an unrelated untracked
`AGENT.md`; preserve it. Do not launch the existing user's library, change the
application identifier, publish artifacts or create commits/tags without an
explicit request. Recheck toolchain and evidence paths; temporary tools may
have disappeared between sessions.

Use the [audit](../../PRODUCTION_READINESS_AUDIT.md),
[implementation plan](../../OPERATIONAL_READINESS_PLAN.md),
[acceptance matrix](acceptance-matrix.md) and [defect register](defect-register.md)
as the working backlog. Full application changes require the repository's
validation commands; this pause handoff is documentation only and does not
claim a new application test run.
