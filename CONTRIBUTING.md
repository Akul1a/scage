# Contributing to scage

Thanks for your interest in making `scage` better! This document explains how to
set up a development environment, run the tests and submit changes.

## Development setup

scage targets Linux and is written in Rust (edition 2021, MSRV 1.77).

```sh
git clone https://github.com/Akul1a/scage
cd scage
cargo build
cargo test
```

To try the binary against the current kernel:

```sh
cargo run -- check
cargo run -- run -- echo "hello from the cage"
```

## Building a release binary

```sh
cargo build --release
./target/release/scage --version
```

The `release` profile enables LTO, symbol stripping, single codegen unit and
`panic = "abort"` to keep the binary small.

## Guidelines

- Keep the modules in `src/` focused: `cli`, `sandbox`, `ephemeral`, `limits`,
  `audit`, `config`, `check`, `error`.
- No `unwrap()` / `expect()` in the main code paths — propagate errors with
  `anyhow` in the application layer and typed errors with `thiserror`.
- Every user-visible change needs a `CHANGELOG.md` entry under `[Unreleased]`.
- Add or update tests in `tests/` when you touch plan building, config or CLI
  parsing.
- Run `cargo fmt` and `cargo clippy -- -D warnings` before opening a PR.

## Commit messages

We follow [Conventional Commits](https://www.conventionalcommits.org/):
`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`.

## Reporting bugs

Please include the output of `scage check --json`, your kernel version
(`uname -r`) and the exact command you ran. Use the issue templates.
