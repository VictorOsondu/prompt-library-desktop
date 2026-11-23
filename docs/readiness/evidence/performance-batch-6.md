# Batch 6 final performance evidence — 2026-11-10

Source: `401430d53e7c040aa076f28ee236d266e0889f1cd015bc2c12ee0d59645dc10c`. Apple M1 / 8 GiB / macOS arm64, Rust 1.96,
Node 24.22.2. Sequential release-profile storage probes use disposable libraries
on the local SSD. All fixture directories were removed on normal completion.
Compiler work is outside the timings. No native app or live library was opened.

| Fixture | Save + complete snapshot p95 | Samples |
| --- | ---: | ---: |
| 1,000 prompts / 20 folders / about 5 MB text | 41.07 ms | 5 |
| 20,000 short prompts | 260.02 ms | 5 |
| 2,000 folders / 2,000 prompts | 29.97 ms | 5 |
| 1,000 prompts / 211 MiB images | 366.07 ms | 3 |
| 1,000 prompts / 461 MiB images | 800.63 ms | 3 |

The image-heavy first saves were 655.73 ms and 1,295.71 ms respectively.
The warm 211 MiB samples fall below the proposed 500 ms ordinary-save budget;
the cold save and near-limit samples exceed it. This improves on batch 5's
637.46 ms warm p95 without establishing native or cross-platform acceptance.
A three-sample percentile is preliminary; no target was relaxed.

211 MiB export/preview: 290.12 / 418.62 ms. Near-limit export/preview:
719.68 / 1,012.40 ms. Static 256-pixel preview generation medians were
46.39 / 49.63 ms. The controlled 2,000-folder / 20,000-prompt cascade rollback
probe measured 3,528.80 ms median without its folder index and 95.17 ms with it;
query plans show the scan and indexed search respectively.

Chromium with synthetic IPC and warm fonts measured workspace-render/frame
53.70 / 11.70 / 13.50 ms and search/frame p95 43.50 / 56.10 / 16.80 ms for
ordinary text, 20,000 prompts in one folder, and 2,000 folders respectively.
These are synchronous script plus a frame callback, not compositor painting,
Tauri launch/IPC, native memory, screen-reader, or long-session results.
Image fixtures are valid low-entropy BMPs, not a representative photo/animation
corpus. Complete snapshots and whole-library writes/responses still occur per
save. Backup cadence, representative/cold/native resource budgets and soak
acceptance remain open.

Machine-readable reports: `performance-text-batch-6.json`,
`performance-images-batch-6.json`, `performance-near-limit-batch-6.json`,
and `performance-renderer-batch-6.json`. Each carries this source identity.
`validation-batch-6.json` binds validation logs, reports and artifact checks.
