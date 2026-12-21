//! Execution audit summary — introduced in scage 0.3.3.
//!
//! After the sandboxed command exits, `--audit` prints the exit code, the exact
//! wall-clock runtime, peak RSS (from `getrusage`) and the isolation status for
//! networking and the filesystem. `--json` switches the same report to JSON.

use colored::Colorize;
use nix::sys::resource::{getrusage, UsageWho};
use serde::Serialize;
use std::io::IsTerminal;
use std::time::Duration;

/// A machine-readable execution summary.
#[derive(Debug, Clone, Serialize)]
pub struct AuditReport {
    pub exit_code: i32,
    pub duration_ms: u128,
    pub peak_rss_kb: i64,
    pub network_isolated: bool,
    pub filesystem_mode: String,
    pub target_dir: String,
    pub max_mem_mb: Option<u64>,
    pub max_pids: Option<u64>,
    pub timeout_secs: Option<u64>,
    pub landlock_abi: u32,
}

/// Peak resident set size of the scage process tree, in kilobytes.
fn peak_rss_kb() -> i64 {
    getrusage(UsageWho::RUSAGE_SELF)
        .map(|usage| usage.max_rss() as i64)
        .unwrap_or(0)
}

/// Build an audit report for a finished run.
pub fn build_report(
    exit_code: i32,
    elapsed: Duration,
    network_isolated: bool,
    filesystem_mode: String,
    target_dir: String,
    max_mem_mb: Option<u64>,
    max_pids: Option<u64>,
    timeout_secs: Option<u64>,
    landlock_abi: u32,
) -> AuditReport {
    AuditReport {
        exit_code,
        duration_ms: elapsed.as_millis(),
        peak_rss_kb: peak_rss_kb(),
        network_isolated,
        filesystem_mode,
        target_dir,
        max_mem_mb,
        max_pids,
        timeout_secs,
        landlock_abi,
    }
}

/// Print the audit report either as JSON or as a human-readable block.
pub fn print_report(report: &AuditReport, json: bool) {
    if json {
        match serde_json::to_string_pretty(report) {
            Ok(body) => println!("{body}"),
            Err(err) => eprintln!("scage: failed to serialize audit report: {err}"),
        }
        return;
    }

    let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let title = if color {
        "audit".bold().to_string()
    } else {
        "audit".to_string()
    };
    let ok = |v: bool| {
        if v {
            "isolated".green().to_string()
        } else {
            "SHARED".yellow().to_string()
        }
    };

    println!("\n{}", title);
    println!("  exit code:     {}", report.exit_code);
    println!(
        "  duration:      {:.3}s",
        report.duration_ms as f64 / 1000.0
    );
    println!("  peak RSS:      {} KiB", report.peak_rss_kb);
    println!("  network:       {}", ok(report.network_isolated));
    println!("  filesystem:    {}", report.filesystem_mode);
    println!("  target dir:    {}", report.target_dir);
    let mut limits = Vec::new();
    if let Some(m) = report.max_mem_mb {
        limits.push(format!("mem={m}MB"));
    }
    if let Some(p) = report.max_pids {
        limits.push(format!("pids={p}"));
    }
    if let Some(t) = report.timeout_secs {
        limits.push(format!("timeout={t}s"));
    }
    if !limits.is_empty() {
        println!("  limits:        {}", limits.join(", "));
    }
    println!(
        "  landlock:      {}",
        if report.landlock_abi > 0 {
            format!("ABI v{}", report.landlock_abi)
        } else {
            "unavailable".to_string()
        }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_serializes_to_json_with_expected_fields() {
        let report = build_report(
            7,
            Duration::from_millis(1234),
            true,
            "read-write".to_string(),
            "/tmp/work".to_string(),
            Some(2048),
            Some(256),
            Some(30),
            7,
        );
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("\"exit_code\":7"));
        assert!(json.contains("\"duration_ms\":1234"));
        assert!(json.contains("\"network_isolated\":true"));
        assert!(json.contains("\"filesystem_mode\":\"read-write\""));
        assert!(json.contains("\"landlock_abi\":7"));
    }

    #[test]
    fn peak_rss_is_non_negative() {
        assert!(peak_rss_kb() >= 0);
    }
}
