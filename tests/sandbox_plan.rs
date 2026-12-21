use scage::cli::RunArgs;
use scage::config::FsAccess;
use scage::sandbox::build_plan;
use std::ffi::OsString;

fn run_args(command: &[&str], net: bool) -> RunArgs {
    RunArgs {
        net,
        allow_read: vec![],
        allow_write: vec![],
        ro: false,
        review: false,
        command: command.iter().map(OsString::from).collect(),
    }
}

#[test]
fn empty_command_is_rejected() {
    let plan = build_plan(run_args(&[], false));
    assert!(plan.is_err());
}

#[test]
fn plan_captures_net_and_command() {
    let plan = build_plan(run_args(&["echo", "hi"], true)).unwrap();
    assert!(plan.net);
    assert_eq!(plan.command, vec![OsString::from("echo"), OsString::from("hi")]);
    assert_eq!(plan.fs_access, FsAccess::ReadWrite);
}
