//! The app's version for the SETUP page: when it was built and from which commit (std only, no crates).
//! Runs on every build (it watches a file that never exists), so the date and the commit are never stale.
use std::process::Command;

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    let commit = run("git", &["rev-parse", "--short=10", "HEAD"]).unwrap_or_default();
    // uncommitted changes in the source: the build is newer than its commit
    let dirty = run("git", &["status", "--porcelain"]).is_some_and(|s| !s.is_empty());   // new files too
    let count = run("git", &["rev-list", "--count", "HEAD"]).unwrap_or_default();   // the build number: commits so far
    let built = run("date", &["+%Y-%m-%d %H:%M"]).unwrap_or_default();
    // the repository's web address from its origin (git@github.com:a/b.git or https://github.com/a/b.git)
    let origin = run("git", &["remote", "get-url", "origin"]).unwrap_or_default();
    let web = origin.trim_end_matches(".git").replace("git@github.com:", "https://github.com/");
    // never a password or token an https origin may carry (https://user:token@host/…): it would be in the binary
    let web = match web.split_once("://") {
        Some((scheme, rest)) => match rest.split_once('/') {
            Some((host, path)) => format!("{scheme}://{}/{path}", host.rsplit('@').next().unwrap_or(host)),
            None => format!("{scheme}://{}", rest.rsplit('@').next().unwrap_or(rest)),
        },
        None => web,
    };
    println!("cargo:rustc-env=NOTELINE_COMMIT={commit}");
    println!("cargo:rustc-env=NOTELINE_DIRTY={}", if dirty { "1" } else { "" });
    println!("cargo:rustc-env=NOTELINE_BUILT={built}");
    println!("cargo:rustc-env=NOTELINE_COUNT={count}");
    println!("cargo:rustc-env=NOTELINE_REPO={web}");
    println!("cargo:rerun-if-changed=.always-rebuild-version");
}
