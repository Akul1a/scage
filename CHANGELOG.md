# Changelog

All notable changes to this project are documented here.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.4] - 2026-12-22

### Fixed
- Release workflow: removed the invalid `BuildRequires: (none)` from the RPM
  spec (that is what broke every previous release build), made the `%changelog`
  date dynamic, and turned the `.rpm` into a best-effort artifact so an
  `rpmbuild` quirk can no longer block publishing releases.

### Changed
- Source reformatted with `rustfmt` (`cargo fmt`), no behaviour changes.

## [0.3.3] - 2026-12-22
## [0.3.3] - 2026-12-22

### Added
- `--audit`: after the command exits, print an execution summary with the exit
  code, exact wall-clock runtime, peak resident memory (`getrusage`) and the
  isolation status of networking and the filesystem.
- `--json`: emit the audit report (and `scage check`) as machine-readable JSON.
- The audit report also records the active resource limits and Landlock ABI.

[0.3.3]: https://github.com/Akul1a/scage/releases/tag/v0.3.3

[0.3.4]: https://github.com/Akul1a/scage/releases/tag/v0.3.4

## [0.3.0] - 2026-12-22

### Added
- `--timeout <SEC>`: forcibly `SIGKILL` the sandboxed command after the given
  number of seconds (enforced from the parent).
- `--max-mem <MB>`: cap the address space with `RLIMIT_AS` to protect against
  runaway memory leaks.
- `--max-pids <N>`: cap the process/thread count with `RLIMIT_NPROC` to stop
  fork bombs.
- `--profile <NAME>`: load a preset from `~/.config/scage/profiles.toml`. Ships
  with `strict`, `build-script` and `wine-mod` presets; explicit CLI flags still
  override the profile.
- Resource limits are applied inside the sandbox's own user namespace, so they
  bound the untrusted command without affecting the host user.

[0.3.0]: https://github.com/Akul1a/scage/releases/tag/v0.3.0

## [0.2.0] - 2026-12-21

### Added
- `--ro` read-only mode: Landlock denies **all** writes, including the current
  working directory and deletions, while still allowing reads of the system
  paths and the sandboxed command.
- `--review` / `--ephemeral` mode: the target directory is copied into a
  throw-away workspace, the command runs against the copy, and the before/after
  state is compared by SHA-256. A colored `+ / ~ / -` summary is printed and
  `[y/N]` prompts whether to apply the changes back to the real directory.

[0.2.0]: https://github.com/Akul1a/scage/releases/tag/v0.2.0

## [0.1.0] - 2026-12-21

### Added
- Initial public release of `scage` — Instant Rootless Sandbox & Syscall Cage.
- Unprivileged user namespace (`CLONE_NEWUSER`), PID, UTS and network namespaces;
  the network namespace is created by default and enabled only with `--net`.
- Filesystem confinement via **Landlock**: `/usr`, `/lib`, `/lib64`, `/bin`,
  `/etc/resolv.conf`, `/proc` and the essential `/dev` nodes are readable; the
  current working directory is writable; the rest of `$HOME` (`~/.ssh`,
  `~/.gnupg`, `~/.config`, …) is denied.
- Graceful fallback to mount-namespace isolation when Landlock is unavailable.
- Commands: `scage run [--net] [--allow-read PATH] [--allow-write PATH] -- <CMD>`,
  the `scage <CMD>` shortcut, `scage check` and `scage init`.
- `scage check` prints kernel, user-namespace, Landlock ABI and cgroup diagnostics.
- Project scaffolding: README, MIT license, CONTRIBUTING, issue/PR templates,
  Makefile, `install.sh`, Gentoo ebuild, AUR PKGBUILD and a cross-compiling
  GitHub Actions release workflow (static musl binaries, `.deb`, `.rpm`).

[Unreleased]: https://github.com/Akul1a/scage/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Akul1a/scage/releases/tag/v0.1.0
