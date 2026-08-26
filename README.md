<p align="center">
  <img src="src-tauri/icons/icon.png" width="80" alt="Prompt Library Desktop" />
</p>

<h1 align="center">Prompt Library Desktop</h1>

<p align="center">
  A private, offline-first desktop app for saving, organizing, and reusing AI prompts.<br/>
  Built with <a href="https://v2.tauri.app">Tauri v2</a>, Rust, and vanilla JavaScript.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-blue?style=flat-square" alt="Platform" />
  <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="License" />
</p>

> **Development status:** the next release is being prepared. Official signed installers are not available yet.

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
git clone <repository-url>
cd prompt-library-desktop
npm install
npm run dev      # run in dev mode
npm run build    # produce a release installer
```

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
files. Before anything is replaced, the app creates a separate safety backup of
the current library automatically. Backups stay on your device unless you choose
to copy them elsewhere.

### If the library cannot open

Prompt Library checks the SQLite database before loading it. If the check fails,
the app opens a recovery screen instead of replacing or resetting your data. You
can restore the newest usable automatic backup, choose a portable backup file, or
start with an empty library. The existing database is moved intact into the
application's `recovery` folder before a recovered database is created. Existing
attachments are also copied into a timestamped recovery folder before recovery
changes can replace or clean them.

Settings also includes **Library health → Check Now** for a full database check,
missing-attachment count, automatic-backup count, and local storage usage.

### Cutting a release

Releases are produced by GitHub Actions (`.github/workflows/release.yml`). To publish a new version:

1. Bump the version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Commit and push the version bump.
3. Tag and push: `git tag v1.0.1 && git push origin v1.0.1`.
4. The workflow builds Windows + macOS (universal) installers and opens a **draft** release. Edit it, add notes, and publish.

You can also trigger the workflow manually from the Actions tab (`Run workflow` → enter the tag name).

### Reinstall or update on Windows

1. Close Prompt Library.
2. Run `Prompt Library_<version>_x64-setup.exe`
3. Finish the installer.
4. Open Prompt Library again from the Start menu or:

```text
C:\Users\<your-user>\AppData\Local\Prompt Library\prompt-library.exe
```

---

## Project structure

```
prompt-library/
├── renderer/            # Frontend (HTML, CSS, JS)
│   ├── index.html
│   ├── styles.css
│   ├── app.js
│   ├── onboarding.js
│   ├── templates.js
│   ├── quicksave.html
│   └── quicksave.js
├── src-tauri/           # Rust backend
│   ├── src/lib.rs       # App state, commands, windows, and tray
│   ├── src/storage.rs   # SQLite, backups, restore, and recovery
│   ├── src/attachments.rs # Image validation and safe local storage
│   ├── src/main.rs      # Entry point
│   ├── tauri.conf.json  # App config
│   ├── capabilities/    # Permission definitions
│   └── Cargo.toml
├── package.json
├── AGENTS.md            # Coding-agent operating instructions
├── MEMORY.md            # Durable decisions and architecture context
├── ROADMAP.md
├── LICENSE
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

1. Fork the repo
2. Create a branch (`git checkout -b feature/your-feature`)
3. Commit (`git commit -m 'add your feature'`)
4. Push (`git push origin feature/your-feature`)
5. Open a PR

## License

MIT — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
