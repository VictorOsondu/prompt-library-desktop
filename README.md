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

> **Installers are not code-signed yet.** macOS reports the app as unidentified
> (right-click → Open to bypass) and Windows SmartScreen warns on first run
> (More info → Run anyway). Signing certificates are on the roadmap. If you would
> rather not bypass those prompts, build from source — the instructions below are
> the whole story.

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
- Back up and restore the complete library from Settings
- Character counter with token-limit warnings
- Dark and light theme

---

## Install

### Build from source

You need [Rust](https://rustup.rs), [Node.js 18+](https://nodejs.org), and `cargo install tauri-cli`.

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
npm run build    # produce a release installer
```

There is no `npm install` step — the app has no npm dependencies. Node is used
only for the test runner and the check scripts.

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

Settings also includes **Library health → Check Now** for a full database check,
missing-attachment count, automatic-backup count, and local storage usage.

### Cutting a release

Releases are produced by GitHub Actions (`.github/workflows/release.yml`). To publish a new version:

1. Bump the version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Commit and push the version bump.
3. Tag and push: `git tag v1.0.1 && git push origin v1.0.1`.
4. The workflow audits Rust dependencies, runs checks on macOS and Windows,
   checks the window layout, builds and smoke checks both installers, then opens
   a **draft** release only if every gate passes.
   The draft includes SHA-256 checksums and a CycloneDX dependency inventory.
   Verify the installers on clean macOS and Windows machines, then edit the notes
   and publish.

You can also trigger the workflow manually from the Actions tab (`Run workflow` → enter the tag name).

Installers are currently unsigned because the project has no macOS or Windows
signing credentials. The draft release is not a verified public release; test
installation, launch, upgrade, recovery, and uninstall on clean machines on
both platforms before publishing it. Automatic updates are not configured.
macOS may show Gatekeeper warnings, and Windows may show SmartScreen warnings.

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
│   ├── quicksave.html
│   ├── quicksave.js
│   └── fonts/             # Inter, bundled locally so the app stays offline
├── src-tauri/             # Rust backend
│   ├── src/lib.rs         # App state, commands, windows, and tray
│   ├── src/storage.rs     # SQLite, backups, restore, and recovery
│   ├── src/attachments.rs # Image validation and safe local storage
│   ├── src/starter.rs     # Optional starter prompts, original to this project
│   ├── src/main.rs        # Entry point
│   ├── tauri.conf.json    # App config
│   ├── capabilities/      # Permission definitions
│   └── Cargo.toml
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
