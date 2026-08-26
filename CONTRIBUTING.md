# Contributing

Thanks for taking a look. This is a small, deliberately boring desktop app, and
contributions that keep it that way are the most welcome kind.

## Before you start

Read [AGENTS.md](AGENTS.md) for the repository working rules and
[MEMORY.md](MEMORY.md) for the architectural decisions and safety invariants that
should survive between changes. Both are short. The data-safety rules in
`AGENTS.md` are not negotiable, and a change that breaks one will not be merged
even if every test passes.

## Setting up

You need:

- [Rust](https://rustup.rs) (stable)
- [Node.js 18+](https://nodejs.org) — for the test runner and check scripts only
- `cargo install tauri-cli`

On macOS, also `xcode-select --install`. On Windows, install
[Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
with the "Desktop development with C++" workload.

Then:

```bash
git clone https://github.com/VictorOsondu/prompt-library-desktop.git
cd prompt-library-desktop
npm run dev
```

There is no `npm install` step. The app has no npm dependencies, and keeping it
that way is intentional.

**The first build takes ten minutes or more.** Tauri compiles a large dependency
tree from source, and `cargo install tauri-cli` is itself a full build. It is not
hung. Later builds are seconds.

## Before you open a pull request

```bash
npm run check   # version sync, CSS conflicts, rustfmt, frontend syntax
npm test        # renderer tests and cargo tests
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git diff --check
```

CI runs the same commands. If you touched anything in `renderer/`, also run:

```bash
npm install --no-save playwright && npx playwright install chromium
npm run check:layout
```

Playwright is not a project dependency. It is installed on demand for this check
and by its own CI job, so building and running the app stays dependency-free.

## How the code is organised

- `renderer/` — the frontend: plain HTML, CSS, and JavaScript. No framework.
- `src-tauri/src/lib.rs` — application state, Tauri commands, windows, tray.
- `src-tauri/src/storage.rs` — SQLite, migration, backup, restore, recovery.
- `src-tauri/src/attachments.rs` — content-addressed image storage and validation.

### Testing frontend logic

Logic that can be pure should live in a small module exposed to both `window` and
CommonJS, next to a `.test.js` file that `node --test` picks up. See
`renderer/templates.js`, `renderer/onboarding.js`, and `renderer/escape.js`.

This is how the frontend gets tested without adding a framework or a build step.
If you find yourself wanting to test something buried in `app.js`, lift it out
into a module first.

### A warning about `styles.css`

It is over seven thousand lines and has accumulated overrides for years. The same
selector is often declared many times, and only source order decides which one
wins. A hard-coded `width` once pushed a button off the edge of the window and
every check in the repo passed.

Prefer editing the existing declaration over appending a new one. `npm run check`
will fail if you introduce a new conflicting layout declaration.

## Commit messages

Imperative mood, describing what the change does and why it was needed. Match the
existing history:

```
Stop the header action row overflowing its column

The search box carried three competing width declarations; the last one,
a hard-coded 412px !important, won.
```

Explain the reasoning in the body. Someone will read it in two years without any
of your context.

## Reporting bugs

Open an issue with the app version, your OS, and what you expected. If it
involves the library failing to load, do **not** delete anything — the app
preserves damaged databases in a `recovery` folder, and those files are the best
evidence.

For security issues, see [SECURITY.md](SECURITY.md) instead. Do not open a public
issue.

## Pull requests

1. Fork and branch (`git checkout -b fix/header-overflow`)
2. Make the change, with a test where the logic allows one
3. Run the checks above
4. Open a PR describing the problem it solves

Small, focused pull requests get reviewed faster than large ones.
