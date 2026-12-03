use std::path::Path;
use std::process::Command;

/// Provides the first 8 digits of the current commit hash as `GIT_HASH`.
/// It is empty if git or the repository are not available.
fn main() {
    let hash = git(&["rev-parse", "HEAD"])
        .and_then(|hash| hash.get(..6).map(str::to_string))
        .unwrap_or_default();
    println!("cargo:rustc-env=GIT_HASH={hash}");

    // Run again after a commit or checkout. Cargo would rerun on every build for a missing path.
    println!("cargo:rerun-if-changed=build.rs");
    for name in ["HEAD", "refs", "packed-refs"] {
        if let Some(path) = git(&["rev-parse", "--git-path", name])
            && Path::new(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }

    Some(String::from_utf8(output.stdout).ok()?.trim().to_string())
}
