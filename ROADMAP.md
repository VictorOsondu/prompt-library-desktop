# Prompt Library Desktop — Roadmap

The product is designed for non-technical users. Installation, first use,
backups, recovery, and updates must not require a terminal or configuration
file.

## Foundation

- [x] Preserve upstream Git history and MIT attribution
- [x] Establish descriptive product branding
- [x] Start new users with an empty `My Prompts` folder
- [x] Replace the single JSON data file with transactional SQLite storage
- [x] Migrate existing JSON libraries without deleting the original
- [x] Add schema migrations and real `updated_at` timestamps
- [x] Create rotating, versioned automatic backups
- [x] Stop silently resetting corrupt libraries to sample data
- [x] Make autostart opt-in
- [x] Reduce webview permissions and restrict attachment paths
- [x] Add macOS and Windows test automation

## Data safety and portability

- [x] Add one-click **Backup library** and **Restore backup** screens
- [x] Create the versioned `.promptlibrary.zip` exchange format
- [ ] Preview imports and support merge, duplicate, or replace modes
- [x] Make a safety backup before every restore
- [x] Store new attachments by content hash and validate their real file type
- [x] Remove unused attachments after cancelled edits or deletion
- [x] Add database integrity checks and a plain-language recovery screen
- [x] Show simple backup health and storage usage in Settings

## Maintainability and security

- [ ] Split the Rust backend into storage, commands, backups, and attachments
- [ ] Convert the frontend to modular TypeScript
- [ ] Replace the accumulated stylesheet overrides with component-level CSS
- [ ] Add unit, integration, accessibility, and installer smoke tests
- [x] Bundle fonts and remove required third-party network requests
- [x] Remove inline-script allowances from the content security policy
- [ ] Add dependency and supply-chain auditing

## Non-technical user experience

- [x] Add a short first-run flow with **Create your first prompt** as the main action
- [x] Keep prompt name and text primary; reveal optional fields progressively
- [ ] Add purpose, notes, custom tags, and prompt detail views
- [ ] Add AND/OR tag filtering and `Cmd/Ctrl+K` search
- [x] Add `{{variable}}` fill-in before copying
- [ ] Add recent, edited, alphabetical, and most-used sorting
- [ ] Add undo for destructive actions where practical
- [ ] Add complete keyboard, focus, and screen-reader support
- [ ] Add in-app Help, About, backup, and update controls

## Distribution

Current release decision: installers remain without verified publisher signatures
(macOS uses ad hoc resource sealing) and releases remain drafts
while signing credentials are unavailable. Complete the clean-machine checks
below before publishing; signing, notarization, and signed updates remain pending.

- [ ] Add signed automatic updates with stable and beta channels
- [ ] Sign and notarize official macOS builds
- [ ] Sign official Windows builds
- [ ] Publish checksums and a software bill of materials
- [ ] Test installation, upgrade, recovery, and uninstall on clean computers
- [ ] Publish clear source-build and downstream-rebranding documentation

## Explicitly out of scope

- Accounts or required sign-in
- Community voting, comments, or public profiles
- Cloud sync
- Bundled third-party prompt packs
- Required AI-provider API keys
