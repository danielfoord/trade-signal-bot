//! The user's Claude account, through Anthropic's `ant` command line tool. The app fetches a pinned release itself and
//! runs nothing whose checksum differs.

use crate::http::{client, failed};
use sha2::{Digest, Sha256};
use signaldesk_application::{
    PortError,
    ports::{Account, Credential, SignInStep},
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};

const VERSION: &str = "2.24.0";
const RELEASES: &str = "https://github.com/anthropics/anthropic-cli/releases/download";
/// System, processor, file and its SHA-256, from the release's checksums.
const BUILDS: &[(&str, &str, &str, &str)] = &[
    ("macos", "aarch64", "macos_arm64.zip", "9785e3d9d694f4ad8761b438eaef9340d7f7a9aeaed62093cd120599ba0e36fe"),
    ("macos", "x86_64", "macos_amd64.zip", "3b6d8c3cbf58feeccefea015a6b1c574928ba067897b84d83ced1678dd9917f3"),
    ("linux", "x86_64", "linux_amd64.tar.gz", "a1d3c83b8f9de32fb794614616ca75c6e61a3a9dacd403256f666dc174de2a0d"),
    ("linux", "aarch64", "linux_arm64.tar.gz", "5e3638a1fab00b85f2e323e39d5af90733bc472538a1c9a423521bbaffa04f42"),
    ("windows", "x86_64", "windows_amd64.zip", "5a09a9a1cab197ef3f171223a1534e0812cae797bd0f039f2f06ecb439616377"),
    ("windows", "aarch64", "windows_arm64.zip", "9ee9f3628092334396f3de82b413d9cd8989e53593bbeb64d28cd55c86f2b48a"),
];

pub struct Ant {
    folder: PathBuf,
    releases: String,
    environment: fn(&str) -> Option<String>,
    installing: Mutex<()>,
}

fn problem(what: impl std::fmt::Display) -> PortError {
    PortError(format!("Claude sign-in: {what}"))
}

/// The system's own `tar`. Those of macOS and Windows read zip files too, but another one may come first on the PATH,
/// such as GNU's from Nix or Git, and that one doesn't.
fn tar() -> PathBuf {
    match std::env::consts::OS {
        "macos" => "/usr/bin/tar".into(),
        "windows" => Path::new(&std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join("tar.exe"),
        _ => "tar".into(),
    }
}

/// Unpacks a file that is in `folder`, there.
fn unpack(folder: &Path, file: &str) -> Result<(), PortError> {
    let done = Command::new(tar()).current_dir(folder).arg("-xf").arg(file).output().map_err(problem)?;
    if !done.status.success() {
        return Err(problem(format!("`ant` could not be unpacked: {}", String::from_utf8_lossy(&done.stderr).trim())));
    }
    Ok(())
}

/// Reads a download to its end, saying how far it is each time the percentage changes.
fn download(mut from: impl Read, size: Option<u64>, on_step: &mut dyn FnMut(SignInStep)) -> std::io::Result<Vec<u8>> {
    let (mut bytes, mut chunk, mut said) = (Vec::new(), vec![0; 64 * 1024], None);
    loop {
        let n = from.read(&mut chunk)?;
        if n == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&chunk[..n]);
        let percent = size.filter(|s| *s > 0).map(|s| bytes.len() as u64 * 100 / s);
        if percent != said {
            said = percent;
            on_step(SignInStep::Downloading(percent));
        }
    }
}

impl Ant {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, releases: RELEASES.into(), environment: |name| std::env::var(name).ok(), installing: Mutex::new(()) }
    }

    fn binary(&self) -> PathBuf {
        self.folder.join(VERSION).join(format!("ant{}", std::env::consts::EXE_SUFFIX))
    }

    /// Downloads the tool unless it is here already.
    fn install(&self, on_step: &mut dyn FnMut(SignInStep)) -> Result<(), PortError> {
        let _one = self.installing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.binary().is_file() {
            return Ok(());
        }
        let (system, processor) = (std::env::consts::OS, std::env::consts::ARCH);
        let (_, _, file, expected) = BUILDS
            .iter()
            .find(|(s, p, _, _)| (*s, *p) == (system, processor))
            .ok_or_else(|| problem(format!("there is no `ant` for {system} on {processor}")))?;
        on_step(SignInStep::Downloading(None));
        let url = format!("{}/v{VERSION}/ant_{VERSION}_{file}", self.releases);
        let response = client(300)?.get(url).send().and_then(|r| r.error_for_status()).map_err(|e| failed("Downloading `ant`", e))?;
        let size = response.content_length();
        let bytes = download(response, size, on_step).map_err(|e| problem(format!("the download of `ant` broke off: {e}")))?;
        let actual: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if actual != *expected {
            return Err(problem("the download of `ant` is not the file that was released, so it was not used"));
        }
        // Unpacked beside its place and moved in whole, so that half a tool is never run.
        let unpacked = self.folder.join("unpacking");
        let _ = fs::remove_dir_all(&unpacked);
        fs::create_dir_all(&unpacked).map_err(problem)?;
        let archive = unpacked.join(file);
        fs::write(&archive, &bytes).map_err(problem)?;
        unpack(&unpacked, file)?;
        fs::remove_file(&archive).map_err(problem)?;
        let _ = fs::remove_dir_all(self.folder.join(VERSION));
        fs::rename(&unpacked, self.folder.join(VERSION)).map_err(problem)
    }

    /// Its output, or what it complained of.
    fn run(&self, arguments: &[&str]) -> Result<Result<String, String>, PortError> {
        let output = Command::new(self.binary()).args(arguments).stdin(Stdio::null()).output().map_err(problem)?;
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
        Ok(if output.status.success() { Ok(text(&output.stdout)) } else { Err(text(&output.stderr)) })
    }
}

impl Account for Ant {
    fn credential(&self) -> Result<Option<Credential>, PortError> {
        if let Some(key) = (self.environment)("ANTHROPIC_API_KEY").filter(|k| !k.is_empty()) {
            return Ok(Some(Credential::ApiKey(key)));
        }
        if !self.binary().is_file() {
            return Ok(None);
        }
        // It renews a token that is about to expire before printing it.
        match self.run(&["auth", "print-credentials", "--access-token"])? {
            Ok(token) => Ok((!token.is_empty()).then_some(Credential::SignIn(token))),
            Err(why) if why.contains("not logged in") || why.contains("read credentials") => Ok(None),
            Err(why) => Err(problem(why)),
        }
    }

    fn sign_in(&self, on_step: &mut dyn FnMut(SignInStep)) -> Result<(), PortError> {
        self.install(on_step)?;
        on_step(SignInStep::InBrowser);
        // It opens the browser and gives up by itself if nobody finishes.
        self.run(&["auth", "login", "--timeout", "5m"])?.map(drop).map_err(problem)
    }

    fn sign_out(&self) -> Result<(), PortError> {
        if !self.binary().is_file() {
            return Ok(());
        }
        self.run(&["auth", "logout"])?.map(drop).map_err(problem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scratch, server};

    fn ant(name: &str, releases: &str) -> Ant {
        Ant { releases: releases.into(), environment: |_| None, ..Ant::new(scratch(name)) }
    }

    #[test]
    fn a_download_that_is_not_the_release_is_never_run() {
        let (base, served) = server::once(200, "something else");
        let ant = ant("ant-bad", &base);
        let mut steps = Vec::new();
        assert!(ant.sign_in(&mut |s| steps.push(s)).unwrap_err().0.contains("not the file that was released"));
        assert_eq!(steps, [SignInStep::Downloading(None), SignInStep::Downloading(Some(100))]);
        assert!(!ant.binary().exists());
        assert!(served.join().unwrap().contains(&format!("/v{VERSION}/ant_{VERSION}_")));
    }

    /// `devbox run test` puts GNU's `tar` first on the PATH, which can't do this.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn a_zip_file_is_unpacked_whatever_tar_is_on_the_path() {
        // Holds one file, `ant`, that says `tool`.
        let zip = b"PK\x03\x04\x14\x00\x00\x00\x00\x00\x00\x00!\x00\xd1>\xf3 \x04\x00\x00\x00\x04\x00\x00\x00\x03\x00\x00\x00anttoolPK\x01\x02\x14\x03\x14\x00\x00\x00\x00\x00\x00\x00!\x00\xd1>\xf3 \x04\x00\x00\x00\x04\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x80\x01\x00\x00\x00\x00antPK\x05\x06\x00\x00\x00\x00\x01\x00\x01\x001\x00\x00\x00%\x00\x00\x00\x00\x00";
        let folder = scratch("ant-zip");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.zip"), zip).unwrap();
        unpack(&folder, "a.zip").unwrap();
        assert_eq!(fs::read_to_string(folder.join("ant")).unwrap(), "tool");
        fs::write(folder.join("b.zip"), "not a zip").unwrap();
        assert!(unpack(&folder, "b.zip").unwrap_err().0.contains("could not be unpacked: "));
    }

    #[test]
    fn without_the_tool_nobody_is_signed_in_and_a_key_in_the_environment_wins() {
        let mut ant = ant("ant-none", "http://127.0.0.1:1");
        assert!(ant.credential().unwrap().is_none());
        ant.sign_out().unwrap();
        ant.environment = |_| Some("sk".into());
        assert!(ant.credential().unwrap() == Some(Credential::ApiKey("sk".into())));
    }

    #[cfg(unix)]
    #[test]
    fn the_token_is_what_the_tool_prints() {
        use std::os::unix::fs::PermissionsExt;
        let ant = ant("ant-fake", "");
        fs::create_dir_all(ant.binary().parent().unwrap()).unwrap();
        let script = |body: &str| {
            // Written aside and moved in: running a file that is still open for writing fails on Linux.
            let next = ant.binary().with_extension("next");
            fs::write(&next, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&next, fs::Permissions::from_mode(0o755)).unwrap();
            fs::rename(next, ant.binary()).unwrap();
        };
        script("echo tok");
        assert!(ant.credential().unwrap() == Some(Credential::SignIn("tok".into())));
        script("echo 'not logged in' >&2; exit 1");
        assert!(ant.credential().unwrap().is_none());
        script("echo broken >&2; exit 1");
        assert!(ant.credential().is_err());
    }
}
