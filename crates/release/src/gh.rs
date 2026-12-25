//! What GitHub has, through its own command `gh`, which knows who the owner is.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::Result;

const REPOSITORY: &str = "anaremore/zoomer";
/// What makes the downloads there.
const WORKFLOW: &str = "anaremore/zoomer/.github/workflows/release.yml";

pub struct Draft {
    pub body: String,
    pub commit: String,
}

fn say(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).output().map_err(|e| format!("{program} doesn't run: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Only drafts are signed, so that nobody gets a release before it is complete.
pub fn draft(tag: &str) -> Result<Draft> {
    let said = say("gh", &["release", "view", tag, "--repo", REPOSITORY, "--json", "isDraft,body,targetCommitish"])?;
    let said: serde_json::Value = serde_json::from_str(&said).map_err(|e| format!("gh says something odd: {e}"))?;
    if said["isDraft"] != true {
        return Err(format!("{tag} is out already. Only a draft can be signed: raise the version for a new one."));
    }
    let text = |name: &str| said[name].as_str().unwrap_or_default().to_owned();
    Ok(Draft { body: text("body"), commit: text("targetCommitish") })
}

/// The one checked out here.
pub fn commit() -> Result<String> {
    Ok(say("git", &["rev-parse", "HEAD"])?.trim().into())
}

/// Whether the release workflow made exactly this file from this commit, on a machine of GitHub's own.
/// The sums in the draft can't say that, as whoever changes the files there can change them too.
pub fn verify(file: &Path, commit: &str) -> Result<()> {
    let file = file.to_string_lossy();
    let from = ["--repo", REPOSITORY, "--signer-workflow", WORKFLOW, "--source-digest", commit, "--deny-self-hosted-runners"];
    say("gh", &[&["attestation", "verify", &*file][..], &from].concat()).map(drop)
}

/// All files of the draft, in a folder that has nothing else in it.
pub fn download(tag: &str) -> Result<PathBuf> {
    let folder = Path::new("target").join("release-to-sign").join(tag);
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    println!("Getting the files of the draft {tag}...");
    say("gh", &["release", "download", tag, "--repo", REPOSITORY, "--dir", &folder.to_string_lossy()])?;
    Ok(folder)
}

pub fn upload(tag: &str, list: &Path) -> Result<()> {
    // Somebody may have published it meanwhile.
    draft(tag)?;
    say("gh", &["release", "upload", tag, &list.to_string_lossy(), "--repo", REPOSITORY, "--clobber"]).map(drop)
}
