# scage

**Instant Rootless Sandbox & Syscall Cage** — a tiny sandbox to run untrusted
scripts, utilities, mods and binaries on Linux **without Docker, without VMs and
without root**.

[![CI](https://github.com/Akul1a/scage/actions/workflows/release.yml/badge.svg)](https://github.com/Akul1a/scage/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.77%2B-orange.svg)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](#)

---

## Why scage?

You just downloaded a random `install.sh`, a game mod, a prebuilt binary or an
AI-generated script. You want to try it, but you do **not** want it reading your
SSH keys, exfiltrating `~/.gnupg`, or touching files outside the folder you are
in.

Existing options are heavy:

| Tool        | Needs root? | Needs daemon? | Needs image? | Startup |
|-------------|-------------|---------------|--------------|---------|
| Docker      | yes         | yes           | yes          | seconds |
| Podman      | no (mostly) | no            | yes          | ~1s     |
| Firejail    | no          | no            | no           | fast (SUID) |
| **scage**   | **no**      | **no**        | **no**       | **~5 ms** |

`scage` uses only kernel primitives that unprivileged users already have:
**user namespaces**, **PID/UTS/network namespaces**, **Landlock** and
**`no_new_privs`**. No image to build, no daemon to run, no root to ask for.

```sh
scage run -- ./sketchy-installer.sh
```

## Features

- **Rootless & instant** — pure kernel primitives, no daemon, no image, ~5 ms startup.
- **Landlock filesystem cage** — read-only system paths, writable working
  directory, everything else denied (including `~/.ssh`, `~/.gnupg`, `~/.config`).
- **Network off by default** — a private network namespace with loopback only;
  opt in with `--net`.
- **`--ro` read-only mode** — forbid *all* writes, even in the current directory.
- **`--review` diff mode** — run in a throw-away copy, see a `+ / ~ / -` SHA-256
  diff and apply it only if you say `y`.
- **`--allow-read` / `--allow-write`** — punch precise holes in the cage.
- **Resource limits** — `--timeout`, `--max-mem` (RLIMIT_AS) and `--max-pids`
  (RLIMIT_NPROC) stop fork bombs, memory hogs and runaway scripts.
- **Profiles** — reusable presets (`strict`, `build-script`, `wine-mod`) in
  `~/.config/scage/profiles.toml`, selected with `--profile`.
- **Audit & JSON** — `--audit` reports exit code, runtime, peak RSS and
  isolation status; `--json` makes `--audit` and `scage check` machine-readable.
- **`scage check`** — verify kernel, user namespaces, Landlock ABI and cgroups.

## Isolation model

```
                  ┌────────────────────────── host ──────────────────────────┐
                  │  your user (uid 1000)                                    │
  untrusted CMD ─▶│  ┌────────────── scage sandbox (child) ────────────────┐ │
                  │  │  user ns     : uid 0 inside, uid 1000 outside       │ │
                  │  │  PID ns      : private PID space for children       │ │
                  │  │  UTS ns      : hostname = "scage"                   │ │
                  │  │  net ns      : loopback only  (unless --net)        │ │
                  │  │  no_new_privs: cannot gain privileges via setuid    │ │
                  │  │                                                     │ │
                  │  │  Landlock (filesystem cage):                        │ │
                  │  │    RO: /usr /lib /lib64 /bin /proc                  │ │
                  │  │        /etc/resolv.conf                             │ │
                  │  │        /dev/{null,zero,full,random,urandom,tty}     │ │
                  │  │    RW: current working directory (+ --allow-write)  │ │
                  │  │    DENY: everything else                            │ │
                  │  │        (incl. ~/.ssh ~/.gnupg ~/.config)            │ │
                  │  └─────────────────────────────────────────────────────┘ │
                  └──────────────────────────────────────────────────────────┘
```

If the kernel lacks Landlock, `scage` prints a warning and falls back to
mount-namespace isolation.

## Install

### Prebuilt binaries

Grab a static binary from the [releases page](https://github.com/Akul1a/scage/releases):

```sh
# x86_64
curl -LO https://github.com/Akul1a/scage/releases/latest/download/scage-x86_64-unknown-linux-musl.tar.gz
tar xzf scage-x86_64-unknown-linux-musl.tar.gz
sudo install -m755 scage /usr/local/bin/scage
```

### From source

```sh
git clone https://github.com/Akul1a/scage
cd scage
cargo build --release
sudo install -m755 target/release/scage /usr/local/bin/scage
```

or with the helper script:

```sh
./install.sh            # installs to /usr/local/bin
```

### Arch Linux (AUR)

```sh
git clone https://aur.archlinux.org/scage.git
cd scage && makepkg -si
```

### Gentoo

```sh
sudo mkdir -p /etc/portage/local/scage
sudo cp contrib/gentoo/scage-0.3.3.ebuild /etc/portage/local/scage/
sudo ebuild /etc/portage/local/scage/scage-0.3.3.ebuild manifest
sudo emerge --ask =app-sandbox/scage-0.3.3
```

### Debian / Ubuntu / Fedora / openSUSE

`.deb` and `.rpm` packages are attached to every release:

```sh
sudo apt install ./scage_0.3.3_amd64.deb       # Debian/Ubuntu
sudo dnf install ./scage-0.3.3-1.x86_64.rpm     # Fedora
sudo zypper install ./scage-0.3.3-1.x86_64.rpm  # openSUSE
```

## Usage

```sh
# run a command inside the cage (writable current directory, no network)
scage run -- python3 train.py

# same thing with the bare shortcut
scage python3 train.py

# allow network access
scage run --net -- curl https://example.com

# grant extra read / write paths
scage run --allow-read /data/models -- ./infer.sh
scage run --allow-write /tmp/out -- ./build.sh

# read-only: block every write, including the working directory
scage run --ro -- ./inspect-only.sh

# ephemeral review: run in a copy, then review and apply changes
scage run --review -- ./patch-my-project.sh

# resource limits: 30s timeout, 2 GB RAM, at most 256 processes
scage run --timeout 30 --max-mem 2048 --max-pids 256 -- ./untrusted.sh

# use a saved profile
scage run --profile build-script -- ./configure

# audit the run: exit code, runtime, peak RSS, isolation status
scage run --audit -- ./untrusted.sh

# machine-readable audit + diagnostics
scage run --audit --json -- ./untrusted.sh
scage check --json

# diagnostics: kernel, user namespaces, Landlock ABI, cgroups
scage check
scage check --json

# create ~/.config/scage/profiles.toml with starter profiles
scage init
```

Everything after `--` is passed verbatim to the sandboxed process, so you may
use shell features freely:

```sh
scage run -- bash -c 'seq 1 5 | sort -r'
```

## How it works

1. `scage` forks.
2. The child enters a new **user namespace** (mapping your uid/gid to root
   inside), a new **mount namespace**, a new **UTS namespace** and — unless
   `--net` is given — a new **network namespace** with only loopback.
3. `PR_SET_NO_NEW_PRIVS` is set so setuid binaries cannot escalate.
4. A **Landlock** ruleset grants the read-only system paths, the writable
   working directory and the `/dev` stubs, and denies everything else.
5. A fresh **PID namespace** is created and the target command is `execvp`'d.
6. The parent waits for the child and forwards its exit code or fatal signal.

## Troubleshooting

**`user namespaces are unavailable`** — your kernel has unprivileged user
namespaces disabled. Enable them:

```sh
# Debian/Ubuntu (older kernels)
sudo sysctl -w kernel.unprivileged_userns_clone=1
echo 'kernel.unprivileged_userns_clone=1' | sudo tee /etc/sysctl.d/99-scage.conf
```

On Ubuntu 24.04+ AppArmor restricts unprivileged user namespaces by default; the
released `scage` binaries include the needed AppArmor profile, or you can add a
local `userns` rule for the path you run from.

**`Landlock is unavailable`** — the kernel predates 5.13, or Landlock is not in
`CONFIG_LSM`. `scage check` tells you which. On 5.13+ make sure `CONFIG_LSM`
includes `landlock` (e.g. `landlock,yama,bpf`). `scage` still runs, falling back
to mount isolation, but with weaker guarantees.

**A program complains it "cannot write /tmp"** — that is by design; only the
current directory is writable. Pass `--allow-write /tmp/foo` if you need more.

**Exit codes** — `scage` mirrors the sandboxed command's exit code and reports
`128 + signal` when the command is killed by a signal.

## Security notes

`scage` is a *convenience* sandbox for untrusted-but-not-hostile code, not a
hardened multi-tenant isolation boundary. It relies on the kernel's namespace
and Landlock implementations being correct and enabled. Run `scage check` to
confirm the primitives are available on your system.

## License

MIT © 2026 [Akul1a](https://github.com/Akul1a). See [LICENSE](LICENSE).
