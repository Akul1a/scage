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
        timeout: None,
        max_mem: None,
        max_pids: None,
        profile: None,
        audit: false,
        json: false,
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
    assert_eq!(
        plan.command,
        vec![OsString::from("echo"), OsString::from("hi")]
    );
    assert_eq!(plan.fs_access, FsAccess::ReadWrite);
}

#[test]
fn cli_limits_flow_into_plan() {
    let mut args = run_args(&["true"], false);
    args.max_mem = Some(512);
    args.max_pids = Some(64);
    args.timeout = Some(30);
    let plan = build_plan(args).unwrap();
    assert_eq!(plan.limits.max_mem_mb, Some(512));
    assert_eq!(plan.limits.max_pids, Some(64));
    assert_eq!(plan.timeout_secs, Some(30));
}
