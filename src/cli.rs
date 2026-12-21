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

    /// Command and arguments to run (everything after `--`)
    #[arg(last = true, value_name = "CMD", num_args = 0..)]
    pub command: Vec<std::ffi::OsString>,
}
