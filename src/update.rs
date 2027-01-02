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
}

/// The latest release's version in GitHub's answer, if it's newer than
/// this copy.
///
/// # Errors
///
/// A message when the answer can't be read.
pub fn newer(body: &[u8]) -> Result<Option<Version>, String> {
    newer_than(CURRENT, body)
}

/// [`newer`], for a copy whose version is `current`.
fn newer_than(current: &str, body: &[u8]) -> Result<Option<Version>, String> {
    let release: Release =
        serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let read = |text: &str| {
        Version::parse(text).ok_or_else(|| format!("{text:?} isn't a version"))
    };
    let latest = read(&release.tag_name)?;
    Ok((latest > read(current)?).then_some(latest))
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
        assert_eq!(found, Version::parse("0.10.0"));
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
    fn odd_answers_are_errors() {
        for tag in ["", "v1", "v1.2", "v1.2.3.4", "v1.2.3-beta", "latest"] {
            assert!(newer(&answer(tag)).is_err(), "{tag}");
        }
        assert!(newer(b"<html>").is_err());
        assert!(newer(br#"{"message": "Not Found"}"#).is_err());
    }

    #[test]
    fn the_page_is_the_releases() {
        assert_eq!(
            Version::parse("v0.11.0").unwrap().page(),
            "https://github.com/BonelessPig/Wallflex/releases/tag/v0.11.0"
        );
    }
}
