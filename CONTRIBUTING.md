# Contributing to Mnemosyne

Contributions are welcome — bug reports, documentation fixes, tests, and focused pull requests.

## Project Principles

Before proposing a larger change, keep Mnemosyne's core design boundaries in mind:

- **Local-first & single binary:** Zero external database or cloud dependencies. SQLite WAL + FTS5 must remain self-contained out of the box (optional integrations like Ollama stay optional).
- **Governance & safety first:** Writes, updates, and deletes must respect Privacy Mode, per-client ACLs, the secret guard, and optimistic concurrency.
- **Keep it lean:** Avoid unnecessary dependencies or abstractions.

If you plan to make a significant change (new protocol operations, schema changes, or new crates in `Cargo.toml`), please open an issue first to discuss the approach.

## Local Development

Requires a recent stable Rust toolchain.

```bash
git clone https://github.com/taylanturktekin/mnemosyne.git
cd mnemosyne

# Run the test suite
cargo test

# Lint and formatting checks
cargo clippy --all-targets
cargo fmt --check
```

## Pull Requests

1. Fork the repository and create a branch from `main`.
2. Keep changes focused on a single bug or feature.
3. Add or update tests for behavior changes — especially around ACLs, secret filtering, versioning, and cascading delete.
4. Make sure `cargo test`, `cargo clippy --all-targets`, and `cargo fmt --check` pass.
5. Never commit personal data, real tokens, or local `.mnemosyne` databases.

## Reporting Bugs & Security Issues

- For bugs or feature ideas, open a [GitHub Issue](https://github.com/taylanturktekin/mnemosyne/issues) with reproduction steps and your OS / Rust version.
- For security vulnerabilities, please follow [SECURITY.md](SECURITY.md) instead of opening a public issue.
