use crate::error::ScageError;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Filesystem access granted to the sandboxed command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum FsAccess {
    #[serde(rename = "ro")]
    ReadOnly,
    #[serde(rename = "rw")]
    ReadWrite,
}

/// A named sandbox preset stored in profiles.toml.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Profile {
    #[serde(default)]
    pub net: bool,
    #[serde(default)]
    pub allow_read: Vec<PathBuf>,
    #[serde(default)]
    pub allow_write: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_mem_mb: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_pids: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub read_only: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ephemeral: bool,
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Profiles {
    #[serde(flatten)]
    pub profiles: BTreeMap<String, Profile>,
}

/// ~/.config/scage/profiles.toml
pub fn profiles_path() -> Result<PathBuf> {
    let cfg_dir = dirs_scage()?;
    Ok(cfg_dir.join("profiles.toml"))
}

fn dirs_scage() -> Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("$HOME is not set")?;
    Ok(home.join(".config").join("scage"))
}

pub fn load_profiles() -> Result<Profiles> {
    let path = profiles_path()?;
    if !path.exists() {
        return Ok(Profiles::default());
    }
    let raw =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    toml::from_str(&raw).with_context(|| format!("cannot parse {}", path.display()))
}

pub fn save_profiles(path: &Path, profiles: &Profiles) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    let body = toml::to_string_pretty(profiles).context("cannot serialize profiles")?;
    fs::write(path, body).with_context(|| format!("cannot write {}", path.display()))
}

/// The built-in profiles written by `scage init`.
pub fn default_profiles() -> Profiles {
    let mut map = BTreeMap::new();
    map.insert("strict".to_string(), Profile::default());
    map.insert(
        "build-script".to_string(),
        Profile {
            net: true,
            max_mem_mb: Some(2048),
            max_pids: Some(256),
            timeout_secs: Some(600),
            ..Profile::default()
        },
    );
    map.insert(
        "wine-mod".to_string(),
        Profile {
            net: true,
            max_mem_mb: Some(4096),
            max_pids: Some(512),
            timeout_secs: Some(3600),
            ..Profile::default()
        },
    );
    Profiles { profiles: map }
}

pub fn run_init() -> Result<()> {
    let path = profiles_path()?;
    if path.exists() {
        anyhow::bail!(
            "{} already exists; remove it first to regenerate",
            path.display()
        );
    }
    save_profiles(&path, &default_profiles())?;
    println!("created {}", path.display());
    Ok(())
}

/// Look up a profile by name, mapping an unknown name to a friendly error.
pub fn lookup_profile(name: &str) -> Result<Profile> {
    let profiles = load_profiles()?;
    if let Some(profile) = profiles.profiles.get(name).cloned() {
        Ok(profile)
    } else {
        Err(ScageError::UnknownProfile(name.to_string(), profiles_path()?).into())
    }
}
