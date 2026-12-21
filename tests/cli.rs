use clap::{CommandFactory, Parser};
use scage::cli::Cli;

#[test]
fn cli_definition_is_valid() {
    // Ensures the clap derive config is internally consistent.
    Cli::command().debug_assert();
}

#[test]
fn parses_run_with_double_dash() {
    let cli = Cli::try_parse_from(["scage", "run", "--net", "--", "echo", "hi"]).unwrap();
    match cli.command {
        Some(scage::cli::Commands::Run(args)) => {
            assert!(args.net);
            assert_eq!(args.command.len(), 2);
        }
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn parses_check_json() {
    let cli = Cli::try_parse_from(["scage", "check", "--json"]).unwrap();
    assert!(matches!(cli.command, Some(scage::cli::Commands::Check(a)) if a.json));
}
