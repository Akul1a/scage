//! Ephemeral (diff-review) execution — introduced in scage 0.2.
//!
//! The target directory is copied to a throw-away location, the sandboxed
//! command runs against the copy, and the before/after state is compared by
//! SHA-256. The user is then asked whether to apply the detected changes to
//! the real directory.

use crate::sandbox::{exit_code_for, spawn_with_timeout, SandboxPlan};
use anyhow::{bail, Context, Result};
use colored::Colorize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Write};
use std::os::unix::fs as unix_fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Relative path (as a string, valid on Unix) -> content hash.
pub type Snapshot = BTreeMap<String, String>;

/// The changes detected between two snapshots.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub removed: Vec<String>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.modified.is_empty() && self.removed.is_empty()
    }
}

/// Hash a single file's contents with SHA-256 (streamed, low memory).
fn hash_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    use std::io::Read;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Build a snapshot of every regular file below `dir`.
/// Symlinks are recorded by their link target, not their contents.
pub fn snapshot(dir: &Path) -> Result<Snapshot> {
    let mut out = Snapshot::new();
    for entry in WalkDir::new(dir).follow_links(false) {
        let entry = entry.with_context(|| format!("cannot walk {}", dir.display()))?;
        if entry.depth() == 0 {
            continue; // the root itself
        }
        let rel = entry
            .path()
            .strip_prefix(dir)
            .with_context(|| format!("{} is outside {}", entry.path().display(), dir.display()))?
            .to_string_lossy()
            .into_owned();
        let file_type = entry.file_type();
        if file_type.is_file() {
            let digest = hash_file(entry.path())?;
            out.insert(rel, format!("file:{digest}"));
        } else if file_type.is_symlink() {
            let target = fs::read_link(entry.path())?;
            out.insert(rel, format!("symlink:{}", target.display()));
        }
        // Directories carry no hash; they are recreated implicitly on apply.
    }
    Ok(out)
}

/// Compute the difference between a "before" and an "after" snapshot.
pub fn diff(before: &Snapshot, after: &Snapshot) -> Diff {
    let mut d = Diff::default();
    for (path, hash) in after {
        match before.get(path) {
            None => d.added.push(path.clone()),
            Some(old) if old != hash => d.modified.push(path.clone()),
            Some(_) => {}
        }
    }
    for path in before.keys() {
        if !after.contains_key(path) {
            d.removed.push(path.clone());
        }
    }
    d
}

/// Print the diff in a colored, human-readable form.
pub fn print_diff(diff: &Diff) {
    if diff.is_empty() {
        println!("{} no changes detected", "✔".green().bold());
        return;
    }
    for path in &diff.added {
        println!("  {} {}", "+".green().bold(), path);
    }
    for path in &diff.modified {
        println!("  {} {}", "~".yellow().bold(), path);
    }
    for path in &diff.removed {
        println!("  {} {}", "-".red().bold(), path);
    }
    println!(
        "\n  {} added, {} modified, {} removed",
        diff.added.len().to_string().green(),
        diff.modified.len().to_string().yellow(),
        diff.removed.len().to_string().red(),
    );
}

/// Recursively copy `src` to `dst`, preserving file permissions and symlinks.
pub fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("cannot create {}", dst.display()))?;
    for entry in WalkDir::new(src).follow_links(false).min_depth(1) {
        let entry = entry?;
        let rel = entry.path().strip_prefix(src)?;
        let target_path = dst.join(rel);
        let file_type = entry.file_type();
        if file_type.is_dir() {
            fs::create_dir_all(&target_path)?;
        } else if file_type.is_symlink() {
            let link_target = fs::read_link(entry.path())?;
            unix_fs::symlink(&link_target, &target_path).ok();
        } else if file_type.is_file() {
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target_path)
                .with_context(|| format!("cannot copy {}", entry.path().display()))?;
            let meta = fs::metadata(entry.path())?;
            let _ = fs::set_permissions(&target_path, meta.permissions());
        }
    }
    Ok(())
}

/// Create a unique throw-away directory for the ephemeral run.
fn make_workdir() -> Result<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = std::env::temp_dir().join(format!("scage-ephemeral-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&base).with_context(|| format!("cannot create {}", base.display()))?;
    Ok(base)
}

/// Ask `[y/N]` on stdin. Anything other than y/yes means no.
fn confirm_apply() -> bool {
    print!("Apply changes to the original directory? [y/N] ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    match io::stdin().lock().read_line(&mut line) {
        Ok(n) if n > 0 => matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"),
        _ => false,
    }
}

/// Copy only the changed files back into `target` and delete removed ones.
pub fn apply_changes(work: &Path, target: &Path, diff: &Diff) -> Result<()> {
    for rel in diff.added.iter().chain(diff.modified.iter()) {
        let src = work.join(rel);
        let dst = target.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, &dst).with_context(|| format!("cannot apply {rel}"))?;
    }
    for rel in &diff.removed {
        let dst = target.join(rel);
        if dst.symlink_metadata().is_ok() {
            fs::remove_file(&dst).with_context(|| format!("cannot remove {rel}"))?;
        }
    }
    Ok(())
}

/// Run the sandboxed command inside an ephemeral copy, show the diff and ask
/// whether to apply it.
pub fn run_ephemeral(plan: SandboxPlan) -> Result<()> {
    let target_dir = plan.target_dir.clone();
    let before = snapshot(&target_dir)?;

    let work_root = make_workdir()?;
    let work_dir = work_root.join("root");
    copy_tree(&target_dir, &work_dir)?;

    let ephemeral_plan = SandboxPlan { target_dir: work_dir.clone(), ..plan };
    let status = spawn_with_timeout(ephemeral_plan)?;
    let code = exit_code_for(status);

    let after = snapshot(&work_dir)?;
    let changes = diff(&before, &after);
    println!("\n{}  {}\n", "Diff for".bold(), target_dir.display());
    print_diff(&changes);

    if !changes.is_empty() && confirm_apply() {
        apply_changes(&work_dir, &target_dir, &changes)?;
        println!("{} changes applied", "✔".green().bold());
    } else {
        println!("{} working copy discarded", "·".dimmed());
    }

    let _ = fs::remove_dir_all(&work_root);
    if code != 0 {
        bail!("sandboxed command exited with code {code}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tempdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "scage-ephemeral-test-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn snapshot_and_diff_detect_add_modify_remove() {
        let dir = tempdir("diff");
        fs::write(dir.join("keep.txt"), "same").unwrap();
        fs::write(dir.join("mod.txt"), "old").unwrap();
        fs::write(dir.join("del.txt"), "bye").unwrap();

        let before = snapshot(&dir).unwrap();

        fs::write(dir.join("mod.txt"), "new").unwrap();
        fs::remove_file(dir.join("del.txt")).unwrap();
        fs::write(dir.join("add.txt"), "hi").unwrap();

        let after = snapshot(&dir).unwrap();
        let d = diff(&before, &after);
        assert_eq!(d.added, vec!["add.txt".to_string()]);
        assert_eq!(d.modified, vec!["mod.txt".to_string()]);
        assert_eq!(d.removed, vec!["del.txt".to_string()]);
        assert!(!d.is_empty());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn identical_tree_has_empty_diff() {
        let dir = tempdir("same");
        fs::write(dir.join("a.txt"), "content").unwrap();
        let snap = snapshot(&dir).unwrap();
        assert!(diff(&snap, &snap).is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn copy_tree_clones_files() {
        let src = tempdir("copy-src");
        let dst = tempdir("copy-dst");
        fs::write(src.join("a.txt"), "hello").unwrap();
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("sub/b.txt"), "world").unwrap();
        copy_tree(&src, &dst).unwrap();
        assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "hello");
        assert_eq!(fs::read_to_string(dst.join("sub/b.txt")).unwrap(), "world");
        fs::remove_dir_all(&src).ok();
        fs::remove_dir_all(&dst).ok();
    }
}
