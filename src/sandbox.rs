use crate::cli::RunArgs;
use crate::config::FsAccess;
use crate::error::ScageError;
use crate::limits::{apply as apply_rlimits, ResourceLimits};
use anyhow::{bail, Context, Result};
use landlock::{
    path_beneath_rules, Access, AccessFs, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus,
    ABI,
};
use nix::mount::MsFlags;
use nix::sched::CloneFlags;
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
use nix::unistd::{execvp, fork, ForkResult, Pid};
use std::ffi::{CString, OsString};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Default host paths exposed read-only inside the sandbox.
const READONLY_SYSTEM_PATHS: &[&str] = &[
    "/usr",
    "/lib",
    "/lib64",
    "/bin",
    "/etc/resolv.conf",
    "/proc",
];

/// Non-persistent device nodes granted read-write so ordinary programs work.
const DEVICE_PATHS: &[&str] = &[
    "/dev/null",
    "/dev/zero",
    "/dev/full",
    "/dev/random",
    "/dev/urandom",
    "/dev/tty",
];

/// Hostname assigned inside the new UTS namespace.
const SANDBOX_HOSTNAME: &str = "scage";

/// Raw probe for the running kernel's Landlock ABI (`landlock_create_ruleset`).
/// Returns the ABI version (> 0), or a negative errno on failure.
fn probe_landlock_abi() -> i64 {
    const SYS_LANDLOCK_CREATE_RULESET: libc::c_long = 444;
    const LANDLOCK_CREATE_RULESET_VERSION: libc::c_uint = 1;
    unsafe {
        libc::syscall(
            SYS_LANDLOCK_CREATE_RULESET,
            std::ptr::null::<libc::c_void>(),
            0usize,
            LANDLOCK_CREATE_RULESET_VERSION,
        )
    }
}

/// The running kernel's Landlock ABI version, or 0 when unavailable.
pub fn current_landlock_abi() -> u32 {
    let rc = probe_landlock_abi();
    if rc > 0 {
        rc as u32
    } else {
        0
    }
}

pub struct SandboxPlan {
    pub command: Vec<OsString>,
    pub net: bool,
    pub allow_read: Vec<PathBuf>,
    pub allow_write: Vec<PathBuf>,
    pub target_dir: PathBuf,
    pub fs_access: FsAccess,
    pub limits: ResourceLimits,
    pub timeout_secs: Option<u64>,
    pub audit: bool,
    pub json: bool,
}

fn canonicalize_existing(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Resolve the effective sandbox plan from CLI arguments.
pub fn build_plan(args: RunArgs) -> Result<SandboxPlan> {
    if args.command.is_empty() {
        return Err(ScageError::MissingCommand.into());
    }
    // Start from the profile (if any); explicit CLI flags take precedence.
    let profile = match &args.profile {
        Some(name) => Some(crate::config::lookup_profile(name)?),
        None => None,
    };
    let pick = |cli: Option<u64>, from_profile: Option<u64>| cli.or(from_profile);

    let cwd = std::env::current_dir().context("cannot determine current directory")?;
    let target_dir = canonicalize_existing(&cwd);

    let (allow_read, allow_write, net, ro) = match &profile {
        Some(p) => (
            p.allow_read
                .iter()
                .chain(args.allow_read.iter())
                .map(|p| canonicalize_existing(p))
                .collect::<Vec<_>>(),
            p.allow_write
                .iter()
                .chain(args.allow_write.iter())
                .map(|p| canonicalize_existing(p))
                .collect::<Vec<_>>(),
            args.net || p.net,
            args.ro || p.read_only,
        ),
        None => (
            args.allow_read
                .iter()
                .map(|p| canonicalize_existing(p))
                .collect(),
            args.allow_write
                .iter()
                .map(|p| canonicalize_existing(p))
                .collect(),
            args.net,
            args.ro,
        ),
    };

    Ok(SandboxPlan {
        command: args.command,
        net,
        allow_read,
        allow_write,
        target_dir,
        fs_access: if ro {
            FsAccess::ReadOnly
        } else {
            FsAccess::ReadWrite
        },
        limits: ResourceLimits {
            max_mem_mb: pick(args.max_mem, profile.as_ref().and_then(|p| p.max_mem_mb)),
            max_pids: pick(args.max_pids, profile.as_ref().and_then(|p| p.max_pids)),
        },
        timeout_secs: pick(args.timeout, profile.as_ref().and_then(|p| p.timeout_secs)),
        audit: args.audit,
        json: args.json,
    })
}

/// Public entrypoint used by `scage run` and the bare `scage <CMD>` shortcut.
pub fn run_sandboxed(args: RunArgs) -> Result<()> {
    let review = args.review;
    let plan = build_plan(args)?;
    if review {
        return crate::ephemeral::run_ephemeral(plan);
    }
    let audit = plan.audit;
    let json = plan.json;
    let network_isolated = !plan.net;
    let filesystem_mode = match plan.fs_access {
        FsAccess::ReadOnly => "read-only".to_string(),
        FsAccess::ReadWrite => "read-write".to_string(),
    };
    let target_dir = plan.target_dir.display().to_string();
    let (max_mem_mb, max_pids, timeout_secs) = (
        plan.limits.max_mem_mb,
        plan.limits.max_pids,
        plan.timeout_secs,
    );

    let started = std::time::Instant::now();
    let status = spawn_with_timeout(plan)?;
    let elapsed = started.elapsed();
    let code = exit_code_for(status);

    if audit {
        let report = crate::audit::build_report(
            code,
            elapsed,
            network_isolated,
            filesystem_mode,
            target_dir,
            max_mem_mb,
            max_pids,
            timeout_secs,
            current_landlock_abi(),
        );
        crate::audit::print_report(&report, json);
    }
    std::process::exit(code);
}

/// Spawn the sandbox and, when a timeout is configured, SIGKILL the child once
/// it elapses.
pub fn spawn_with_timeout(plan: SandboxPlan) -> Result<WaitStatus> {
    let Some(seconds) = plan.timeout_secs else {
        return spawn(plan);
    };

    // SAFETY: single-threaded CLI; the child only performs setup then execve().
    match unsafe { fork() } {
        Ok(ForkResult::Child) => child_main(plan),
        Ok(ForkResult::Parent { child }) => {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
            loop {
                match waitpid(child, Some(WaitPidFlag::WNOHANG)) {
                    Ok(WaitStatus::StillAlive) => {
                        if std::time::Instant::now() >= deadline {
                            eprintln!("scage: timeout of {seconds}s reached; killing sandbox");
                            nix::sys::signal::kill(child, nix::sys::signal::Signal::SIGKILL).ok();
                            return parent_wait(child);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    Ok(status) => return Ok(status),
                    Err(nix::errno::Errno::EINTR) => continue,
                    Err(e) => return Err(e).context("waitpid failed"),
                }
            }
        }
        Err(e) => Err(e).context("fork() failed"),
    }
}

/// Translate a child's wait status into the exit code scage should report.
pub fn exit_code_for(status: WaitStatus) -> i32 {
    match status {
        WaitStatus::Exited(_, code) => code,
        WaitStatus::Signaled(_, sig, _) => 128 + sig as i32,
        _ => 1,
    }
}

/// Fork, set up namespaces + Landlock in the child, exec the command.
pub fn spawn(plan: SandboxPlan) -> Result<WaitStatus> {
    // SAFETY: single-threaded CLI; the child only performs setup then execve().
    match unsafe { fork() } {
        Ok(ForkResult::Child) => child_main(plan),
        Ok(ForkResult::Parent { child }) => parent_wait(child),
        Err(e) => Err(e).context("fork() failed"),
    }
}

fn parent_wait(child: Pid) -> Result<WaitStatus> {
    loop {
        match waitpid(child, Some(WaitPidFlag::WUNTRACED)) {
            Ok(status) => return Ok(status),
            Err(nix::errno::Errno::EINTR) => continue,
            Err(e) => return Err(e).context("waitpid failed"),
        }
    }
}

fn child_main(plan: SandboxPlan) -> ! {
    let message = match child_setup(plan) {
        Ok(()) => "scage: internal error: sandbox setup returned without exec\n".to_string(),
        Err(err) => format!("scage: {err:#}\n"),
    };
    let _ = std::io::stderr().write_all(message.as_bytes());
    std::process::exit(126);
}

fn child_setup(plan: SandboxPlan) -> Result<()> {
    // Capture the real host uid/gid *before* entering the user namespace: once
    // unshared, this process shows the overflow id (65534) until the id maps are
    // written, which would make the id_map entries invalid and fail with EPERM.
    let host_uid = nix::unistd::getuid().as_raw();
    let host_gid = nix::unistd::getgid().as_raw();

    // 1. Unprivileged user namespace, plus new mount + UTS + (optionally) net namespace.
    let mut flags = CloneFlags::CLONE_NEWUSER | CloneFlags::CLONE_NEWNS | CloneFlags::CLONE_NEWUTS;
    if !plan.net {
        flags |= CloneFlags::CLONE_NEWNET;
    }
    nix::sched::unshare(flags).map_err(|e| ScageError::UserNamespaceUnavailable(format!("{e}")))?;

    // 2. Map our host uid/gid to root inside the new user namespace.
    write_id_maps(host_uid, host_gid)?;

    // 3. Give the sandbox a stable hostname.
    nix::unistd::sethostname(SANDBOX_HOSTNAME).ok();

    // 3b. Re-apply rlimits in the sandboxed process so they bound the command.
    apply_rlimits(&plan.limits)?;

    // 4. Forbid privilege escalation from inside the sandbox.
    nix::sys::prctl::set_no_new_privs().context("prctl(PR_SET_NO_NEW_PRIVS) failed")?;

    // 5. Landlock filesystem confinement (with mount fallback on old kernels).
    apply_landlock(&plan)?;

    // 6. Enter a fresh PID namespace so spawned children get their own PID space.
    nix::sched::unshare(CloneFlags::CLONE_NEWPID).ok();

    // 7. Change into the target directory.
    std::env::set_current_dir(&plan.target_dir).ok();

    // 8. Execute the sandboxed command.
    let program = CString::new(plan.command[0].as_bytes()).context("invalid program name")?;
    let argv: Vec<CString> = plan
        .command
        .iter()
        .map(|a| CString::new(a.as_bytes()).map_err(|e| anyhow::anyhow!("invalid argument: {e}")))
        .collect::<Result<_>>()?;
    match execvp(&program, &argv) {
        Ok(infallible) => match infallible {},
        Err(e) => bail!("exec {} failed: {e}", program.to_string_lossy()),
    }
}

fn write_id_maps(uid: u32, gid: u32) -> Result<()> {
    // setgroups must be denied before gid_map for unprivileged users.
    std::fs::write("/proc/self/setgroups", b"deny").map_err(|e| ScageError::IdMap {
        map: "setgroups",
        source: e,
    })?;
    std::fs::write("/proc/self/gid_map", format!("0 {gid} 1\n")).map_err(|e| {
        ScageError::IdMap {
            map: "gid_map",
            source: e,
        }
    })?;
    std::fs::write("/proc/self/uid_map", format!("0 {uid} 1\n")).map_err(|e| {
        ScageError::IdMap {
            map: "uid_map",
            source: e,
        }
    })?;
    Ok(())
}

/// Build and enforce a Landlock ruleset based on the sandbox plan.
fn apply_landlock(plan: &SandboxPlan) -> Result<()> {
    let abi_rc = probe_landlock_abi();
    if abi_rc <= 0 {
        eprintln!(
            "scage: warning: Landlock is unavailable on this kernel; \
             falling back to mount-based isolation"
        );
        apply_mount_fallback(plan)?;
        return Ok(());
    }
    let abi = ABI::from(abi_rc as i32);

    let read_only = matches!(plan.fs_access, FsAccess::ReadOnly);
    // Always *handle* every access type: anything we do not explicitly allow
    // below is then denied. Read-only mode simply never grants write rules.
    let ruleset = Ruleset::default()
        .handle_access(AccessFs::from_all(abi))?
        .create()?;

    // Read-only system paths.
    let mut ruleset = ruleset.add_rules(path_beneath_rules(
        READONLY_SYSTEM_PATHS.iter(),
        AccessFs::from_read(abi),
    ))?;

    // User-granted read-only paths.
    ruleset = ruleset.add_rules(path_beneath_rules(
        plan.allow_read.iter(),
        AccessFs::from_read(abi),
    ))?;

    // Non-persistent device nodes (always writable, even in read-only mode).
    ruleset = ruleset.add_rules(path_beneath_rules(
        DEVICE_PATHS.iter(),
        AccessFs::from_all(abi),
    ))?;

    // Target directory: full read-write normally, but read-only with `--ro`.
    if read_only {
        ruleset = ruleset.add_rules(path_beneath_rules(
            std::iter::once(&plan.target_dir),
            AccessFs::from_read(abi),
        ))?;
    } else {
        let rw_paths: Vec<&PathBuf> = std::iter::once(&plan.target_dir)
            .chain(plan.allow_write.iter())
            .collect();
        ruleset = ruleset.add_rules(path_beneath_rules(rw_paths, AccessFs::from_all(abi)))?;
    }

    let status = ruleset
        .restrict_self()
        .map_err(|e| ScageError::Landlock(format!("{e}")))?;

    if status.ruleset != RulesetStatus::FullyEnforced {
        eprintln!(
            "scage: warning: Landlock rules are only partially enforced on this kernel \
             (status: {:?})",
            status.ruleset
        );
    }
    Ok(())
}

/// Best-effort mount-namespace fallback used only when Landlock is unsupported.
fn apply_mount_fallback(_plan: &SandboxPlan) -> Result<()> {
    // Make the mount tree private so bind mounts do not propagate to the host.
    nix::mount::mount::<Path, Path, str, str>(
        None,
        Path::new("/"),
        Some(""),
        MsFlags::MS_REC | MsFlags::MS_PRIVATE,
        None,
    )
    .ok();

    // Bind-mount / onto itself, then flip it to read-only.
    nix::mount::mount::<Path, Path, str, str>(
        Some(Path::new("/")),
        Path::new("/"),
        None,
        MsFlags::MS_BIND | MsFlags::MS_REC,
        None,
    )
    .ok();
    nix::mount::mount::<Path, Path, str, str>(
        None,
        Path::new("/"),
        None,
        MsFlags::MS_BIND | MsFlags::MS_REMOUNT | MsFlags::MS_RDONLY | MsFlags::MS_REC,
        None,
    )
    .ok();
    Ok(())
}
