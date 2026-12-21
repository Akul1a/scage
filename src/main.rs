use anyhow::Result;
use clap::Parser;
use scage::cli::{Cli, Commands};

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("scage: {err:#}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Some(Commands::Run(args)) => scage::sandbox::run_sandboxed(args),
        Some(Commands::Check(args)) => scage::check::run_check(args),
        Some(Commands::Init) => scage::config::run_init(),
        None => anyhow::bail!("no command given; try `scage --help`"),
    }
}
