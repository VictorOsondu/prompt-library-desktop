<p align="center">
  <img src="src-tauri/icons/icon.png" width="80" alt="Prompt Library Desktop" />
</p>

<h1 align="center">Prompt Library Desktop</h1>

<p align="center">
  An offline-first desktop app to save, organize, and reuse your AI prompts.<br/>
  A local prompt manager for ChatGPT, Claude, and any other LLM &mdash; no account,
  no cloud, no telemetry.<br/>
  Built with <a href="https://v2.tauri.app">Tauri v2</a>, Rust, and vanilla JavaScript.
</p>

<p align="center">
  <img src="https://github.com/VictorOsondu/prompt-library-desktop/actions/workflows/ci.yml/badge.svg" alt="CI" />
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-blue?style=flat-square" alt="Platform" />
  <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="License" />
</p>

<p align="center">
  <img src="docs/screenshots/library-light.png" width="820" alt="The library window showing the Personal folder with prompt cards, tags, and Fill &amp; Copy buttons" />
</p>

<table>
  <tr>
    <td width="33%"><img src="docs/screenshots/fill-in-fields.png" alt="Dialog asking for the detail that replaces a {{position}} field before the prompt is copied" /></td>
    <td width="33%"><img src="docs/screenshots/library-dark.png" alt="The same library in the dark theme" /></td>
    <td width="33%"><img src="docs/screenshots/backup-and-restore.png" alt="Settings showing Back Up Library, Restore a Backup, and the library health check" /></td>
  </tr>
  <tr>
    <td align="center">Fill in the blanks, then copy</td>
    <td align="center">Dark theme</td>
    <td align="center">Backup, restore, and health check</td>
  </tr>
</table>

<p align="center"><sub>Screenshots show the optional starter pack.</sub></p>

> **Installers are not signed by a verified publisher yet.** macOS reports the app as unidentified
> (right-click → Open to bypass) and Windows SmartScreen warns on first run
> (More info → Run anyway). Signing certificates are on the roadmap. If you would
> rather not bypass those prompts, build from source — the instructions below are
> the whole story.

macOS builds use a local ad hoc signature to seal the app's bundled resources.
This does not establish a verified publisher or notarization; installers remain
for private validation and releases stay drafts. Configuration follows
[Tauri's ad hoc signing guidance](https://v2.tauri.app/distribute/sign/macos/#ad-hoc-signing).

---

## Privacy

Prompt Library Desktop makes **no network requests**. There is no account, no
sync, no telemetry, and no analytics. Your prompts, folders, and attachments live
in a local SQLite database on your own device, and backups stay there unless you
copy them somewhere else.

The library is not encrypted at rest, so anything running as your user account
can read it. See [SECURITY.md](SECURITY.md) for the full threat model.

---

## Features

**Organization**
- Folders with custom colors, drag-and-drop reordering
- Tag prompts, star your favorites
- Move prompts between folders by dragging cards to the sidebar

**Productivity**
- One-click copy to clipboard
- Guided fill-in fields for reusable `{{variables}}`
- Global quick-save shortcut (`Ctrl+Shift+S`)
- Quick copy: click the menu bar or system tray icon, or press `Cmd+Shift+Space`
  (macOS) / `Ctrl+Alt+Space` (Windows), to search and copy a prompt without
  opening the main window. Change or turn off the shortcut in Settings.
- Search across names, text, and tags
- Sort by name, date, or last edited
- Keyboard shortcuts: `Ctrl+N` new prompt, `Ctrl+F` search, `Ctrl+B` sidebar

**Easy first use**
- A guided empty-library screen makes the first action obvious
- Optional starter pack: 24 ready-made prompts for personal, work, and team use,
  every one built around fill-in `{{variables}}`
- The library starts empty; starter prompts are only ever added if you ask for
  them, and Settings can clear everything for a fresh start
- Prompt name and text stay front and center; tags and images appear only when needed
- Data remains private by default and is stored on the user's device

**Extras**
- Attach images to prompts (paste, drag, or browse)
- Validate images before saving and avoid storing duplicate copies
- Load small still-image previews as they come into view; cards show up to three images, with the rest available in the editor. Select an image to open the original.
- Back up and restore the complete library from Settings
- Character counter with token-limit warnings
- Dark and light theme

Images are limited to 25 MB and 40 million pixels. Animated GIF, PNG and WebP
images must decode completely and have at most 200 frames and 80 million total
decoded animation pixels. Damaged or excessive animations are rejected before
storage or restore changes live data; existing originals are preserved.


Settings now shows whether Quick Save is actually available, including any
fallback shortcut, and warns when automatic backups or unused-image cleanup
fail. Changing to a conflicting shortcut keeps the working shortcut active.
Retry Cleanup checks unused app-stored images while preserving referenced images.
Library health checks decode referenced images and report missing or unreadable
files without changing them.

Open **Settings → Help & About** for offline usage, privacy, backup and manual
update guidance, plus the installed app version. **Review Support Report** is
also available from startup recovery. It previews the exact local report before
**Save a Copy** opens a file picker. Reports include only version, platform,
architecture, readiness, library counts and operational status. They exclude
prompt text, names, tags, images, clipboard contents, paths, error details and
custom shortcut keys. Recovery reports leave unavailable library counts blank.
Nothing is sent automatically; you choose whether to save or share a report.
Report exports cannot overwrite files inside the app's library folder.

Use **Manage Retained Copies** in Settings, or **Choose a Retained Copy** during
startup recovery, to find local automatic backups, safety copies and preserved
originals. The list shows origin, file date and file size. Contents are not assumed
healthy: **Preview Restore** validates a portable backup and shows its counts and
any missing images before the usual replacement confirmation.

For a preserved database, older JSON backup or original migration source, choose its image folder explicitly
and use **Prepare Restore**. The app reads a private copy of the database, keeps
the original unchanged, and saves a new portable recovery copy even if you cancel
replacement. A damaged original may be unusable; it remains preserved. Image
folders alone cannot replace a library. **Keep Current Copy** saves a complete
local recovery backup without clearing or restoring the library; it is available
only while the library is open and healthy.

**Review Removal** shows exactly which retained copy would be permanently removed.
The backend checks its contents again after confirmation. The current library
and live images cannot be removed here; the original migration source is available
for recovery but cannot be removed. Automatic
backups still rotate to ten after a complete snapshot succeeds; separately retained
copies are never rotated. Removal requires another verified complete portable
recovery copy outside automatic rotation, which may contain different data.
Interrupted removals remain visible so they can be reviewed again.

Recognized-copy totals exclude unknown entries, which are left untouched. An
incomplete or unsafe directory scan disables the inventory rather than offering
controls based on partial results. Inventory supports up to 4,096 entries and
100,000 files per preserved image folder; restore preparation and reviewed removal
are limited to 512 MB per copy. These checks can take time for large copies.



---

Clearing the library first creates and verifies a complete portable backup in
its local recovery folder. If that backup fails or images are missing, clearing
stops without replacing your library. To undo a clear, open **Settings → Restore
backup** and choose a `before-clear-…promptlibrary.zip` file; the chooser opens
the recovery folder. These safety copies are kept outside automatic backup rotation.

## Install

### Build from source

Use [Rustup](https://rustup.rs) with the version in `rust-toolchain.toml`,
[Node.js](https://nodejs.org) matching `.node-version`, and
`cargo install tauri-cli --locked --version 2.11.4`. CI uses the same pinned versions.

On macOS, also install Xcode Command Line Tools:
```
xcode-select --install
```

On Windows, install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the "Desktop development with C++" workload.

Then:

```bash
git clone https://github.com/VictorOsondu/prompt-library-desktop.git
cd prompt-library-desktop
npm run dev      # run in dev mode
npm run build -- -- --locked    # produce an installer using Cargo.lock
```

There is no `npm install` step — the app has no npm dependencies. Node is used
only for the test runner, check scripts and developer build tooling. Browser
checks use the separate, locked package in `tools/browser`; those dependencies
are excluded from the desktop bundle. See CONTRIBUTING.md for their setup.

**The first build takes ten minutes or more**, because Tauri compiles a large
dependency tree from source and `cargo install tauri-cli` is itself a full build.
It is not hung. Later builds take seconds.

Installers are generated here:

```text
src-tauri/target/release/bundle/
```

Typical files:

- Windows: `src-tauri/target/release/bundle/nsis/Prompt Library_1.0.0_x64-setup.exe`
- macOS: `src-tauri/target/release/bundle/dmg/Prompt Library_1.0.0_*.dmg`

### Back up your library

Open **Settings → Backup & Restore**, then choose **Back Up Library**. The app
creates a versioned `.promptlibrary.zip` file containing your prompts, folders,
preferences, and referenced attachments.

Choose **Restore a Backup** to replace the current library from one of these
files. The app shows folder, prompt, and image counts before you confirm, and
asks for a separate confirmation if the backup is missing images. When replacing
a healthy library, it first creates and verifies a complete safety backup. During
startup recovery, it preserves the damaged database and attachments instead.
Backups stay on your device unless you choose to copy them somewhere else.
The restore preview uses a temporary local copy of the selected backup, so it
needs free space up to the size of that file in addition to restore staging.
Cancelling the confirmation removes the temporary copy. If the selected source
file changes before confirmation, choose it again; confirmed restore reads the
same bytes that were previewed.

### If the library cannot open

Prompt Library checks the SQLite database before loading it. If the check fails,
the app opens a recovery screen instead of replacing or resetting your data. You
can restore the newest usable automatic backup, choose a portable backup file, or
start with an empty library. The existing database is moved intact into the
application's `recovery` folder before a recovered database is created. Existing
attachments are also copied into a timestamped recovery folder before recovery
changes can replace or clean them.

If a selected backup cannot be restored, the damaged database stays in place
and the recovery screen remains available. If recovery is interrupted after the
database has been preserved, the next launch resumes recovery rather than
opening a new empty library. Automatic snapshots include referenced images;
older JSON-only snapshots are offered only when their images are still intact.

A missing library file with remaining backups, recovery copies or images also
opens recovery. The app never creates an empty replacement over that evidence.
Starting fresh from recovery keeps earlier automatic backups outside rotation.
Incomplete, unexpected or newer database structures are left unchanged for recovery.

If another window changes a prompt while its editor is open, saving keeps your
draft open and asks you to review the change. Folder deletion also checks that its
name and prompt list still match the confirmation before removing anything.

Settings also includes **Library health → Check Now** for a full database check,
missing-attachment count, automatic-backup count, and local storage usage.

### Cutting a release

Releases are produced by GitHub Actions (`.github/workflows/release.yml`). To publish a new version:

1. Bump the version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Commit and push the version bump.
3. Tag and push: `git tag v1.0.1 && git push origin v1.0.1`.
4. The workflow audits Rust dependencies, runs checks on macOS and Windows,
   checks the window layout, builds and smoke checks both installers and the
   Windows portable zip, then opens
   a **draft** release only if every gate passes.
   The workflow resolves the tag once and pins every job to that commit.
   The draft includes SHA-256 checksums, a CycloneDX dependency inventory, and a
   `release-source.json` record identifying the commit, tag object and lockfile.
   Assembly rechecks the downloaded installers against those checksums, rejects
   unexpected files, and binds the dependency review to the checked-out lockfile.
   The macOS bundle check verifies both ARM and Intel binaries and bundled notices.
   Remote tag checks run immediately before and after draft creation. A changed or
   deleted tag fails the run; a draft already created must remain unpublished for
   review. These checks do not lock tags against later changes.
   Verify the installers and the portable zip on clean macOS and Windows
   machines, then edit the notes
   and publish.

You can also trigger the workflow manually from the Actions tab (`Run workflow` → enter the tag name).

Installers are currently unsigned because the project has no macOS or Windows
signing credentials. The draft release is not a verified public release; test
installation, launch, upgrade, recovery, and uninstall on clean machines on
both platforms before publishing it. Automatic updates are not configured.
macOS may show Gatekeeper warnings, and Windows may show SmartScreen warnings.

### Portable version for Windows

For PCs where you cannot install software, download the file whose name ends
in `x64-portable.zip`, unzip it somewhere you can save files (Documents or a
USB drive), and open `prompt-library.exe`. Nothing is installed and no
administrator rights are needed.

- Your library is saved in the `data` folder next to the program. Closing the
  window keeps the program running, so before you move, copy or delete the
  folder, choose **Quit** from its icon in the system tray. To move your
  library to another computer, copy the whole folder.
- The portable version and the installed version keep separate libraries. Use
  **Back Up Library** in one and **Restore a Backup** in the other
  (**Settings → Backup & Restore**) to move prompts between them.
- If the folder is somewhere that cannot be written to, the program says so
  and closes without changing anything. Move the folder and open it again.
- Only one copy can run at a time: if the installed version is already open,
  opening the portable one brings that window forward instead.
- The download is unsigned, so Windows may show a SmartScreen notice.
  Workplaces that block unapproved programs will block it too.
- Windows 10 needs Microsoft Edge WebView2 (already present on most PCs and
  built into Windows 11).

The portable build has not yet been tested on a clean Windows machine.

### Reinstall or update on Windows

1. Close Prompt Library.
2. Run `Prompt Library_<version>_x64-setup.exe`
3. Finish the installer.
4. Open Prompt Library again from the Start menu or:

```text
C:\Users\<your-user>\AppData\Local\Prompt Library Desktop\prompt-library.exe
```

---

## Project structure

```
prompt-library-desktop/
├── renderer/              # Frontend (HTML, CSS, JS) — no framework, no build step
│   ├── index.html
│   ├── styles.css
│   ├── app.js
│   ├── escape.js          # HTML escaping, tested
│   ├── onboarding.js      # First-run and editor copy, tested
│   ├── templates.js       # {{variable}} parsing and filling, tested
│   ├── tags.js            # Adds typed tags to a prompt, tested
│   ├── operations.js      # Local operational status copy, tested
│   ├── recovery.js        # Retained-copy guidance and summaries, tested
│   ├── quicksave.html
│   ├── quicksave.js
│   ├── quickcopy.html     # Tray/shortcut search-and-copy window
│   ├── quickcopy.js
│   ├── quickcopy-model.js # Prompt ranking and filtering, tested
│   └── fonts/             # Inter, bundled locally so the app stays offline
├── src-tauri/             # Rust backend
│   ├── src/lib.rs         # App state, commands, windows, and tray
│   ├── src/storage.rs     # SQLite, backups, restore, and recovery
│   ├── src/storage/recovery_inventory.rs # Retained copy discovery and retention
│   ├── src/operations.rs  # Actual shortcut status and safe replacement
│   ├── src/support.rs     # Private, explicitly reviewed diagnostics
│   ├── src/attachments.rs # Image validation and safe local storage
│   ├── src/starter.rs     # Optional starter prompts, original to this project
│   ├── src/portable.rs    # Windows portable mode: data folder beside the program
│   ├── src/quickcopy.rs   # Quick copy window placement beside the tray icon
│   ├── src/main.rs        # Entry point
│   ├── tauri.conf.json    # App config
│   ├── capabilities/      # Permission definitions
│   └── Cargo.toml
├── packaging/portable/    # Marker and read-me shipped in the Windows portable zip
├── scripts/               # Check scripts run by npm run check
├── .github/workflows/     # CI and release
├── package.json
├── AGENTS.md              # Coding-agent operating instructions
├── MEMORY.md              # Durable decisions and architecture context
├── CONTRIBUTING.md
├── SECURITY.md
├── ROADMAP.md
├── LICENSE
├── NOTICE
└── README.md
```

## Tech stack

| | |
|---|---|
| Framework | [Tauri v2](https://v2.tauri.app) |
| Backend | Rust |
| Frontend | HTML / CSS / JS (no framework) |
| Storage | Local SQLite database with automatic and portable backups |
| Attachments | Local, content-addressed files with image validation |
| Recovery | Startup integrity checks with preserved-file recovery |
| Font | [Inter](https://fonts.google.com/specimen/Inter) |

## Roadmap

See [ROADMAP.md](ROADMAP.md).

## Maintaining the codebase

Before making changes, read [AGENTS.md](AGENTS.md) for repository working rules
and [MEMORY.md](MEMORY.md) for the architectural decisions, safety invariants,
implemented milestones, and known debt that should persist between sessions.

Use these checks before handing off a completed change:

```bash
npm run check
npm test
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git diff --check
```

Update `MEMORY.md` when storage formats, security boundaries, core product
decisions, test expectations, or major limitations change. Update `ROADMAP.md`
only when a listed outcome is genuinely complete.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, the checks to run before
opening a pull request, and how frontend logic gets tested without a framework.

Security issues go through [SECURITY.md](SECURITY.md), not the public issue
tracker. Participation is covered by the
[Code of Conduct](CODE_OF_CONDUCT.md).

## License

MIT — see [LICENSE](LICENSE) and [NOTICE](NOTICE).

This project builds on [prompt-library](https://github.com/Leonxlnx/prompt-library)
by Leon Lin, also MIT licensed. [Inter](https://rsms.me/inter/) is bundled under
the [SIL Open Font License 1.1](renderer/fonts/OFL.txt).

### Performance measurements

`npm run measure:storage` measures release-profile storage against disposable
synthetic libraries. Add `-- --images 200` or `-- --images 450` for image-heavy
fixtures; allow several GB of temporary disk space. Fixtures are removed when
the probe finishes normally. `npm run measure:renderer` uses the separately
installed Playwright tooling and synthetic IPC to measure rendering/search.
Reports include the source hash, samples and limitations. These commands never
launch the native application or access your library. They do not establish
native startup, peak-memory, installer or cross-platform acceptance.


### Dependency security review

CI audits the exact lockfile on pull requests, main pushes and a daily schedule.
It uses cargo-audit 0.22.2, a freshly cloned official advisory snapshot, and
macOS/Windows dependency metadata. Vulnerability findings, unknown warning IDs,
changed warning versions, expired reviews, or newly reachable soundness conditions
fail the job. Reviewed warnings remain visible in the retained JSON report.
Current reviews expire on 2026-12-10; this is maintainer work, not app setup.

For a local review, install the pinned scanner with
`cargo install cargo-audit --locked --version 0.22.2 --no-default-features`, run
`cargo fetch --locked --manifest-path src-tauri/Cargo.toml`, clone
`https://github.com/RustSec/advisory-db.git` into a new temporary directory with
`git clone --depth 1 --single-branch`, then run
`npm run audit:dependencies -- --database <that-directory>`.
The report identifies the lock hash, scanner, database commit and feature graphs.
Registry yanked checks are skipped because the scanner timed out; the two known
previously yanked versions are explicitly rejected. No complete registry-health
claim is made. These developer tools do not add network activity to the app.

Installers include the project license and attribution under their license
resources. A complete third-party notice/SBOM review remains a distribution gate;
including these files does not certify that inventory as complete.

## Support

Prompt Library Desktop is free. If it saves you time, you can
[buy me a coffee](https://victor.osondu.co.uk/products/buy-me-coffee).
