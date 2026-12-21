use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "scage",
    version,
    about = "Instant, rootless Linux sandbox for untrusted scripts and binaries",
    long_about = "scage cages untrusted commands inside an unprivileged user namespace\n\
                  with Landlock filesystem rules. No root, no daemons, no images.",
    disable_help_subcommand = true,
    subcommand_required = false,
    arg_required_else_help = false
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Run a command inside the sandbox
    Run(RunArgs),
    /// Print kernel / sandbox diagnostics
    Check(CheckArgs),
    /// Create the default profiles.toml in ~/.config/scage
    Init,
}

#[derive(clap::Args, Debug, Default)]
pub struct CheckArgs {
    /// Emit the report as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(clap::Args, Debug)]
pub struct RunArgs {
    /// Allow network access inside the sandbox (default: fully isolated)
    #[arg(long)]
    pub net: bool,

    /// Grant read access to an additional path
    #[arg(long = "allow-read", value_name = "PATH")]
    pub allow_read: Vec<PathBuf>,

    /// Grant read-write access to an additional path
    #[arg(long = "allow-write", value_name = "PATH")]
    pub allow_write: Vec<PathBuf>,

    /// Read-only mode: forbid ALL writes, including the current directory
    #[arg(long)]
    pub ro: bool,

    /// Ephemeral review: run in a throwaway copy, then diff and ask to apply
    #[arg(long, visible_alias = "ephemeral")]
    pub review: bool,

    /// Kill the sandboxed command after SEC seconds
    #[arg(long, value_name = "SEC")]
    pub timeout: Option<u64>,

    /// Cap address space with RLIMIT_AS to MB mebibytes
    #[arg(long = "max-mem", value_name = "MB")]
    pub max_mem: Option<u64>,

    /// Cap process/thread count with RLIMIT_NPROC to N
    #[arg(long = "max-pids", value_name = "N")]
    pub max_pids: Option<u64>,

    /// Load a preset from ~/.config/scage/profiles.toml
    #[arg(long, value_name = "NAME")]
    pub profile: Option<String>,

    /// After exit, print an execution audit summary
    #[arg(long)]
    pub audit: bool,

    /// Emit machine-readable JSON (for --audit and `check`)
    #[arg(long)]
    pub json: bool,

    /// Command and arguments to run (everything after `--`)
    #[arg(last = true, value_name = "CMD", num_args = 0..)]
    pub command: Vec<std::ffi::OsString>,
}
