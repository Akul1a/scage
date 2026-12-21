use crate::cli::CheckArgs;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::io::IsTerminal;

#[derive(Debug, Serialize)]
pub struct CheckReport {
    pub kernel: String,
    pub arch: String,
    pub user_namespaces: bool,
    pub user_namespaces_detail: String,
    pub landlock_abi: u32,
    pub landlock_label: String,
    pub pid_namespaces: bool,
    pub network_namespaces: bool,
    pub seccomp_available: bool,
    pub cgroup_v2: bool,
}

fn read_kernel_version() -> String {
    nix::sys::utsname::uname()
        .map(|u| u.release().to_string_lossy().into_owned())
        .unwrap_or_else(|_| "unknown".to_string())
}

fn detect_arch() -> String {
    std::env::consts::ARCH.to_string()
}

fn probe_user_namespaces() -> (bool, String) {
    // Probe in a short-lived child so this process is not permanently unshared.
    match unsafe { nix::unistd::fork() } {
        Ok(nix::unistd::ForkResult::Child) => {
            let ok = nix::sched::unshare(nix::sched::CloneFlags::CLONE_NEWUSER).is_ok();
            std::process::exit(if ok { 0 } else { 1 });
        }
        Ok(nix::unistd::ForkResult::Parent { child }) => {
            match nix::sys::wait::waitpid(child, None) {
                Ok(nix::sys::wait::WaitStatus::Exited(_, 0)) => {
                    (true, "CLONE_NEWUSER available".to_string())
                }
                _ => (
                    false,
                    "CLONE_NEWUSER failed (kernel.unprivileged_userns_clone?)".to_string(),
                ),
            }
        }
        Err(e) => (false, format!("probe fork failed: {e}")),
    }
}

fn detect_landlock() -> (u32, String) {
    let rc = unsafe { probe_landlock_abi() };
    match rc {
        v if v > 0 => (v as u32, format!("ABI v{v} available")),
        -95 => (0, "not enabled (EOPNOTSUPP; check CONFIG_LSM)".to_string()),
        -38 => (0, "not implemented by kernel (ENOSYS)".to_string()),
        v => (0, format!("unavailable (rc={v})")),
    }
}

/// Raw `landlock_create_ruleset(NULL, 0, LANDLOCK_CREATE_RULESET_VERSION)` probe.
unsafe fn probe_landlock_abi() -> i64 {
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

fn ns_present(entry: &str) -> bool {
    std::path::Path::new(&format!("/proc/self/ns/{entry}")).exists()
}

fn seccomp_available() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .map(|s| s.contains("Seccomp:"))
        .unwrap_or(false)
}

fn cgroup_v2_mounted() -> bool {
    std::fs::read_to_string("/proc/self/mounts")
        .map(|m| m.contains("cgroup2"))
        .unwrap_or(false)
}

pub fn collect_report() -> CheckReport {
    let (userns, userns_detail) = probe_user_namespaces();
    let (landlock_abi, landlock_label) = detect_landlock();
    CheckReport {
        kernel: read_kernel_version(),
        arch: detect_arch(),
        user_namespaces: userns,
        user_namespaces_detail: userns_detail,
        landlock_abi,
        landlock_label,
        pid_namespaces: ns_present("pid"),
        network_namespaces: ns_present("net"),
        seccomp_available: seccomp_available(),
        cgroup_v2: cgroup_v2_mounted(),
    }
}

pub fn run_check(args: CheckArgs) -> Result<()> {
    let report = collect_report();

    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let tick = if color {
        "YES".bright_green().to_string()
    } else {
        "YES".to_string()
    };
    let cross = if color {
        "NO ".bright_red().to_string()
    } else {
        "NO ".to_string()
    };
    let mark = |ok: bool| if ok { tick.clone() } else { cross.clone() };

    println!("{}", "scage check".bold());
    println!("  kernel:          {}", report.kernel);
    println!("  arch:            {}", report.arch);
    println!(
        "  user namespaces: {}  ({})",
        mark(report.user_namespaces),
        report.user_namespaces_detail
    );
    println!(
        "  landlock:        {}  ({})",
        mark(report.landlock_abi > 0),
        report.landlock_label
    );
    println!("  pid namespaces:  {}", mark(report.pid_namespaces));
    println!("  net namespaces:  {}", mark(report.network_namespaces));
    println!("  seccomp:         {}", mark(report.seccomp_available));
    println!("  cgroup v2:       {}", mark(report.cgroup_v2));

    if report.landlock_abi == 0 {
        println!(
            "\n{} Landlock unavailable; scage falls back to mount-based isolation.",
            "warning:".yellow().bold()
        );
    }
    if !report.user_namespaces {
        println!(
            "\n{} unprivileged user namespaces are disabled; scage cannot run.",
            "warning:".yellow().bold()
        );
    }
    Ok(())
}
