# Batch 7 final performance and consistency review

Source `64ca548b699f636fc3835fa4f8d1df095db6b4bc2b08d3e7c6ca3737b3077276`. Same Apple M1 / 8 GiB / macOS arm64 reference machine and
sequential disposable storage fixtures as batch 6. The only application change
since batch 6 is the read-limit check inside the save transaction. A 52 MiB
aggregate-text regression proves rejection rolls back without changing the prior
database or backup, and the prior library reopens.

| Fixture | Warm save + complete snapshot p95 | Samples |
| --- | ---: | ---: |
| typical_text | 45.83 ms | 5 |
| maximum_prompts | 251.75 ms | 5 |
| maximum_folders | 31.29 ms | 5 |
| 211 MiB images | 341.94 ms | 3 |
| 461 MiB images | 731.58 ms | 3 |

Image-heavy first saves: 620.39 / 1080.86 ms.
Warm ordinary-image samples fall below the proposed 500 ms save budget; the cold
ordinary-image save and near-limit workload remain above it. Small sample sizes
are preliminary, not acceptance of native or cross-platform resource budgets.

The first runner attempt timed out during compilation before producing any
measurements. Its failure log is retained as `performance-compile-timeout-batch-7.txt`.
Standalone `cargo test --release --locked --no-run` then completed successfully
(`performance-probe-compile-batch-7.txt`). All measured reruns completed with warm
build caches; compile time is excluded. No failed attempt became a timing result.
No performance fixture directories remained after normal exit.

Chromium synthetic IPC measurements are in `performance-renderer-batch-7.json`.
Storage JSON reports carry their own source identities and complete samples.
These cover warm filesystem caches and low-entropy valid BMPs, not representative
photo/animation decoding, native startup/IPC, compositor painting, peak memory,
soak, screen-reader or clean-machine acceptance. The app was never launched and
no live library was accessed. Full-library writes and snapshots still occur on
every save. Native performance/resource acceptance and snapshot scheduling remain
open.
