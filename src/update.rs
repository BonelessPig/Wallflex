//! Whether a newer Wallflex is out: reading GitHub's answer about the
//! latest release and comparing versions. Asking is
//! `crate::win32::update`'s.

use std::fmt;

use serde::Deserialize;

/// Where GitHub answers questions about repositories.
pub const HOST: &str = "api.github.com";
/// The latest release there; drafts and pre-releases don't count.
pub const PATH: &str = "/repos/BonelessPig/Wallflex/releases/latest";
/// What GitHub asks requests to say.
pub const HEADERS: &str = "Accept: application/vnd.github+json\r\n\
                           X-GitHub-Api-Version: 2022-11-28";
/// This copy's version.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The page of a release, up to its version.
const PAGE: &str = "https://github.com/BonelessPig/Wallflex/releases/tag/v";
/// Where releases' files are downloaded from.
pub const DOWNLOAD_HOST: &str = "github.com";
/// How GitHub starts a file's SHA-256.
const DIGEST_PREFIX: &str = "sha256:";
/// Letters in a SHA-256 written in hexadecimal.
const DIGEST_LENGTH: usize = 64;

/// A version, `major.minor.patch`. Compares as numbers, so 0.10.0 is
/// newer than 0.9.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// Goes up for changes that break things.
    major: u32,
    /// Goes up for new features.
    minor: u32,
    /// Goes up for fixes.
    patch: u32,
}

impl Version {
    /// Reads `1.2.3` or `v1.2.3`; `None` for anything else.
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut next = || parts.next()?.parse().ok();
        let version = Self {
            major: next()?,
            minor: next()?,
            patch: next()?,
        };
        parts.next().is_none().then_some(version)
    }

    /// The release's page. Made from the numbers rather than taken from
    /// the answer, so it can't lead anywhere else.
    pub fn page(self) -> String {
        format!("{PAGE}{self}")
    }

    /// The setup's file name, as `tools\package.ps1` names it.
    pub fn setup(self) -> String {
        format!("wallflex-{self}-setup.exe")
    }

    /// Where the setup is on [`DOWNLOAD_HOST`]; made from the numbers too.
    pub fn setup_path(self) -> String {
        let setup = self.setup();
        format!("/BonelessPig/Wallflex/releases/download/v{self}/{setup}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The part of GitHub's answer that matters.
#[derive(Deserialize)]
struct Release {
    /// The release's tag, `vX.Y.Z`.
    tag_name: String,
    /// Its files.
    #[serde(default)]
    assets: Vec<Asset>,
}

/// A release's file, in GitHub's answer.
#[derive(Deserialize)]
struct Asset {
    /// Its name.
    name: String,
    /// `sha256:` and the hash.
    digest: Option<String>,
}

/// A newer release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newer {
    /// Its version.
    pub version: Version,
    /// The setup's SHA-256 in lowercase hexadecimal, if it has a setup and
    /// GitHub gives one. Without it, the setup can't be checked.
    pub digest: Option<String>,
}

/// The hash in a file's `digest`, if it's a SHA-256.
fn sha256(digest: &str) -> Option<String> {
    let hash = digest.strip_prefix(DIGEST_PREFIX)?;
    let good = hash.len() == DIGEST_LENGTH
        && hash.bytes().all(|b| b.is_ascii_hexdigit());
    good.then(|| hash.to_ascii_lowercase())
}

/// The latest release in GitHub's answer, if it's newer than this copy.
///
/// # Errors
///
/// A message when the answer can't be read.
pub fn newer(body: &[u8]) -> Result<Option<Newer>, String> {
    newer_than(CURRENT, body)
}

/// [`newer`], for a copy whose version is `current`.
pub fn newer_than(current: &str, body: &[u8]) -> Result<Option<Newer>, String> {
    let release: Release =
        serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let read = |text: &str| {
        Version::parse(text).ok_or_else(|| format!("{text:?} isn't a version"))
    };
    let latest = read(&release.tag_name)?;
    if latest <= read(current)? {
        return Ok(None);
    }
    let setup = latest.setup();
    let digest = release
        .assets
        .iter()
        .find(|asset| asset.name == setup)
        .and_then(|asset| sha256(asset.digest.as_deref()?));
    Ok(Some(Newer {
        version: latest,
        digest,
    }))
}

#[cfg(test)]
mod tests {
    use super::{Version, newer, newer_than};

    /// GitHub's answer for a release tagged `tag`, cut short.
    fn answer(tag: &str) -> Vec<u8> {
        format!(r#"{{"tag_name": "{tag}", "draft": false, "assets": []}}"#)
            .into_bytes()
    }

    #[test]
    fn versions_compare_as_numbers() {
        let found = newer_than("0.9.0", &answer("v0.10.0")).unwrap();
        assert_eq!(found.map(|n| n.version), Version::parse("0.10.0"));
        for old in ["v0.10.0", "v0.9.9", "v0.1.0"] {
            assert_eq!(newer_than("0.10.0", &answer(old)), Ok(None));
        }
        assert!(newer_than("0.10.0", &answer("v0.10.1")).unwrap().is_some());
        assert!(newer_than("0.10.9", &answer("v1.0.0")).unwrap().is_some());
    }

    #[test]
    fn this_copys_version_can_be_read() {
        assert_eq!(newer(&answer("v0.0.1")), Ok(None));
    }

    #[test]
    fn only_the_setups_own_hash_counts() {
        let hash = "0123456789ABCDEF".repeat(4);
        let digest = |name: &str, digest: &str| {
            let body = format!(
                r#"{{"tag_name": "v9.0.0", "assets": [
                    {{"name": "wallflex-9.0.0.zip", "digest": "sha256:0"}},
                    {{"name": "{name}", "digest": {digest}}}]}}"#
            );
            newer(body.as_bytes()).unwrap().unwrap().digest
        };
        let setup = "wallflex-9.0.0-setup.exe";
        let good = format!(r#""sha256:{hash}""#);
        assert_eq!(digest(setup, &good), Some(hash.to_lowercase()));
        assert_eq!(digest("other.exe", &good), None);
        for bad in ["null", r#""sha256:12""#, r#""md5:12""#] {
            assert_eq!(digest(setup, bad), None, "{bad}");
        }
        assert_eq!(digest(setup, &good.replace('A', "G")), None);
    }

    #[test]
    fn odd_answers_are_errors() {
        for tag in ["", "v1", "v1.2", "v1.2.3.4", "v1.2.3-beta", "latest"] {
            assert!(newer(&answer(tag)).is_err(), "{tag}");
        }
        assert!(newer(b"<html>").is_err());
        assert!(newer(br#"{"message": "Not Found"}"#).is_err());
    }

    #[test]
    fn the_setup_is_the_releases() {
        assert_eq!(
            Version::parse("0.11.0").unwrap().setup_path(),
            "/BonelessPig/Wallflex/releases/download/v0.11.0/\
             wallflex-0.11.0-setup.exe"
        );
    }

    #[test]
    fn the_page_is_the_releases() {
        assert_eq!(
            Version::parse("v0.11.0").unwrap().page(),
            "https://github.com/BonelessPig/Wallflex/releases/tag/v0.11.0"
        );
    }
}
