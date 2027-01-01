# Security Policy

Mnemosyne is a local-first personal memory server that handles private user data, bearer tokens, per-client ACLs, and secret filtering. Security reports are appreciated and taken seriously.

## Supported Versions

Only the latest release on `main` (`1.x`) receives security fixes.

## Reporting a Vulnerability

**Please do not open a public GitHub issue for security vulnerabilities.**

Instead, report vulnerabilities privately through GitHub Security Advisories:

- [Report a vulnerability](https://github.com/taylanturktekin/mnemosyne/security/advisories/new)

Include as much detail as possible:
- A clear description of the issue and its potential impact.
- Steps to reproduce or a minimal proof of concept.
- The version or commit hash you tested against.

This is a solo-maintained open-source project, so response times are best-effort, but I will acknowledge reports as quickly as I can and coordinate a fix before public disclosure.

## Threat Model & Scope

Mnemosyne is designed to run locally (binding to `127.0.0.1` by default) for a single owner with multiple governed AI clients.

**In scope:**
- Authentication or bearer-token bypasses (HTTP REST, Streamable HTTP MCP, or Web UI).
- Per-client ACL, visibility, or Privacy Mode bypasses.
- Secret guard bypasses or unintended secret persistence.
- Cascading delete / forget-request leaks (data remaining in `memory_versions`, FTS5, vectors, audit payloads, or Markdown exports after an approved forget).
- SQL injection, path traversal (import/export/backup/restore), or XSS/CSRF in the local Web UI.

**Out of scope:**
- An attacker who already has local shell or filesystem access to `~/.mnemosyne/` (SQLite files are stored locally under the user's OS account permissions).
- Vulnerabilities in third-party dependencies unless they are demonstrably exploitable through Mnemosyne.
