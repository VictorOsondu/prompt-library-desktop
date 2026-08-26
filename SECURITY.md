# Security Policy

## Reporting a vulnerability

Report privately through GitHub's
[private vulnerability reporting](https://github.com/VictorOsondu/prompt-library-desktop/security/advisories/new).
Please do not open a public issue for a security problem.

Expect an acknowledgement within a week. This is a small project maintained by
one person, so a fix may take longer than that, but you will not be left without
an answer.

If you would like credit in the release notes, say so in the report.

## Supported versions

Only the most recent release receives security fixes. There is no long-term
support branch.

## Threat model

Prompt Library Desktop makes no network requests. There is no account, no server,
no sync, and no telemetry, so the usual web attack surface does not apply. What
remains is everything the app is willing to read from your machine.

Realistic attack routes, in rough order of how likely they are:

**A malicious backup archive.** Sharing prompt libraries is the point of the
`.promptlibrary.zip` format, so "try my prompt pack" is a plausible way to hand
someone a hostile file. Restore treats every archive as untrusted: it caps entry
count and expanded size, rejects paths that escape the attachments directory,
re-validates every image, and refuses values that could inject markup into the
window. Backups are the highest-value target here.

**A malicious image attachment.** Images are validated by content rather than by
file extension, bounded in both bytes and pixels before decoding, and stored
under a content-addressed name so a file cannot choose where it lands.

**Prompt content rendered in the window.** The app renders prompt text, names,
tags, and folder names in a webview that has access to the application's own
command surface. Anything interpolated into the page is escaped.

**A tampered database or attachments directory.** The app validates SQLite
integrity and foreign keys at startup and refuses to load a library that fails,
rather than repairing it in place.

Out of scope: an attacker who already has code execution or filesystem write
access as your user. At that point the library is theirs regardless of what the
app does.

## Hardening history

The pre-release audit tightened validation of restored backups and attachment
names, and closed a markup-injection path in the window. No signed release had
shipped at that point, so no released version was affected.

## What this app does not protect against

The library is **not encrypted at rest**. Prompts, attachments, and backups are
readable by anything running as your user account. If you keep credentials, keys,
or private client material in a prompt, treat the library file with the same care
you would treat a notes file containing the same thing.

Installers are **not code-signed yet**, so the operating system cannot verify
that a download came from this project. Until that changes, prefer building from
source if provenance matters to you.
