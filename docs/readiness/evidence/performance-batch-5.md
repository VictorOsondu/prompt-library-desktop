# Preliminary performance review — 2026-11-10

Reference: Apple M1, 8 GiB RAM, macOS arm64, pinned Rust 1.96/Node 24.22.2.
Storage fixtures use disposable local SSD paths. Jobs ran sequentially; compiler
work is outside reported timings. No live library or native app was opened.
Each JSON report carries its own source hash. These are iteration measurements,
not candidate-wide acceptance. Small 3/5-sample p95 values are preliminary.

| Fixture / storage p95 | Baseline | First optimized iteration |
| --- | ---: | ---: |
| 1,000 prompts / 20 folders / ~5 MB text, save + snapshot | 50.58 ms | ~46 ms |
| 20,000 short prompts, save + snapshot | 357.11 ms | ~247 ms |
| 2,000 folders / 2,000 prompts, save + snapshot | 201.20 ms | ~34 ms |
| 1,000 prompts plus 211 MiB images, save + snapshot | 1,250.57 ms | 1,379.58 ms before ARM acceleration; 637.46 ms after |

The controlled 2,000-folder / 20,000-prompt FK probe changed from ~3,391 ms
median with a full scan to ~100 ms with the folder index. Query plans and
migration-preservation regressions verify the index independently of timing.

ARM-accelerated image saves: 452.18 / 520.72 / 637.46 ms; cold decode-proof save
879.05 ms; export 437.32 ms; portable preview 548.80 ms. Single 256-pixel preview
generation was ~46 ms median (11 images). The 500 ms ordinary-save target is
**not met**. Complete snapshots still run on every save; separate scheduling and
consistent image pinning need design/preservation tests rather than weaker hash
or decoding checks. No target was relaxed to hide this result.

The pre-acceleration near-limit fixture used 24 valid BMPs, 483,214,608 image
bytes (~461 MiB), and ~2.9 GB retained temporary data, removed on normal exit.
Save p95 was 2,475.62 ms. A complete final near-limit/renderer/memory matrix is
pending: the fresh RustSec scan found nine vulnerability entries and security
remediation takes priority before further candidate measurement or packaging.

The image fixtures use low-entropy, valid ~20 MB BMPs; they do not establish
photo/animation decoder latency, peak native memory, cold launch, IPC, long-session
resource behavior, compositor painting or clean-machine acceptance. Baseline
renderer results use Chromium with synthetic IPC and are retained separately.

See `performance-baseline-*-batch-5.json`,
`performance-candidate-*-before-acceleration-batch-5.json`, and
`performance-candidate-images-before-image-limit-batch-5.json`. Later frontend
image-count guards do not alter storage code, but no final source-wide performance
approval is inferred. `validation-batch-5.json` records the current failed gates.
