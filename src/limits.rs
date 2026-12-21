//! Resource limits — introduced in scage 0.3.
//!
//! Applies `RLIMIT_AS` (address space) and `RLIMIT_NPROC` (process/thread
//! count) inside the sandbox, before the target command is executed. These
//! protect against memory leaks and fork bombs.

use anyhow::{Context, Result};
use nix::sys::resource::{setrlimit, Resource};

/// The limits to enforce inside the sandbox. `None` means "leave untouched".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceLimits {
    /// Maximum address space in mebibytes (`RLIMIT_AS`).
    pub max_mem_mb: Option<u64>,
    /// Maximum number of processes/threads for the sandbox uid (`RLIMIT_NPROC`).
    pub max_pids: Option<u64>,
}

const BYTES_PER_MB: u64 = 1024 * 1024;

/// Apply the configured rlimits to the current process.
pub fn apply(limits: &ResourceLimits) -> Result<()> {
    if let Some(mb) = limits.max_mem_mb {
        let bytes = mb
            .checked_mul(BYTES_PER_MB)
            .context("--max-mem value is too large")?;
        setrlimit(Resource::RLIMIT_AS, bytes, bytes)
            .with_context(|| format!("failed to set RLIMIT_AS to {mb} MB"))?;
    }
    if let Some(pids) = limits.max_pids {
        setrlimit(Resource::RLIMIT_NPROC, pids, pids)
            .with_context(|| format!("failed to set RLIMIT_NPROC to {pids}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_limits_are_empty() {
        let limits = ResourceLimits::default();
        assert_eq!(limits.max_mem_mb, None);
        assert_eq!(limits.max_pids, None);
    }

    #[test]
    fn applying_empty_limits_is_a_noop() {
        // Should succeed without touching any rlimit.
        apply(&ResourceLimits::default()).unwrap();
    }
}
