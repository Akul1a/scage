use scage::config::{default_profiles, save_profiles, Profiles};

#[test]
fn default_profiles_roundtrip_toml() {
    let profiles = default_profiles();
    let body = toml::to_string_pretty(&profiles).expect("serialize");
    let parsed: Profiles = toml::from_str(&body).expect("deserialize");
    assert!(parsed.profiles.contains_key("strict"));
    assert!(parsed.profiles.contains_key("build-script"));
    assert!(parsed.profiles.contains_key("wine-mod"));
    assert_eq!(parsed.profiles["build-script"].max_mem_mb, Some(2048));
}

#[test]
fn save_then_load_profiles_roundtrip() {
    let dir = std::env::temp_dir().join(format!("scage-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("profiles.toml");
    save_profiles(&path, &default_profiles()).unwrap();
    let raw = std::fs::read_to_string(&path).unwrap();
    let parsed: Profiles = toml::from_str(&raw).unwrap();
    assert_eq!(parsed.profiles.len(), 3);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn profiles_parse_from_toml_with_limits() {
    let body = r#"
[strict]
net = false

[build-script]
net = true
max_mem_mb = 1024
max_pids = 128
timeout_secs = 300
"#;
    let parsed: Profiles = toml::from_str(body).unwrap();
    let build = &parsed.profiles["build-script"];
    assert!(build.net);
    assert_eq!(build.max_mem_mb, Some(1024));
    assert_eq!(build.max_pids, Some(128));
    assert_eq!(build.timeout_secs, Some(300));
    assert!(!parsed.profiles["strict"].net);
}
