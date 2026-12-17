//! A manual check of the latest published release. No background polling.
use std::{cmp::Ordering, sync::Mutex};

pub const REPO: &str = env!("CARGO_PKG_REPOSITORY");
pub const LATEST: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
const TAG: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/tag/");
type Version = [u32; 3];

// Stable releases are tagged vMAJOR.MINOR.PATCH. Fail closed on an
// unfamiliar tag rather than guessing based on a lexical comparison.
fn version(tag: &str) -> Option<Version> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut out = [0; 3];
    for n in &mut out {
        let part = parts.next()?;
        if (part.len() > 1 && part.starts_with('0')) || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

fn release(location: &str) -> Option<Version> {
    version(location.strip_prefix(TAG)?)
}

fn fetch() -> Option<Version> {
    let path = LATEST.strip_prefix("https://github.com")?;
    let response = crate::http::request("github.com", 443, true, path, None)?;
    match response.status {
        301 | 302 | 303 | 307 | 308 => release(&response.location()?),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Checking,
    Checked(Version, Ordering),
    Failed,
}
impl Status {
    fn compare(latest: Option<Version>, installed: &str) -> Self {
        match (latest, version(installed)) {
            (Some(tag), Some(local)) => Self::Checked(tag, tag.cmp(&local)),
            _ => Self::Failed,
        }
    }
    pub fn available(self) -> bool {
        matches!(self, Self::Checked(_, Ordering::Greater))
    }
    pub fn message(self) -> String {
        match self {
            Self::Idle => "Check GitHub for a newer version.".into(),
            Self::Checking => "Contacting GitHub...".into(),
            Self::Failed => "Couldn’t check GitHub. Try again later.".into(),
            Self::Checked([major, minor, patch], order) => {
                let summary = match order {
                    Ordering::Greater => "Update available",
                    Ordering::Equal => "You’re up to date",
                    Ordering::Less => "Your build is newer",
                };
                format!("v{major}.{minor}.{patch}   ·   {summary}")
            }
        }
    }
}

// The result belongs to this app session. A worker finishing after Settings
// closes never touches a window handle or waits for the UI thread.
static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
pub fn status() -> Status {
    *STATUS.lock().unwrap()
}
pub fn check() {
    let mut state = STATUS.lock().unwrap();
    if *state == Status::Checking {
        return;
    }
    *state = Status::Checking;
    if std::thread::Builder::new()
        .name("version-check".into())
        .spawn(|| {
            let result = Status::compare(fetch(), env!("CARGO_PKG_VERSION"));
            *STATUS.lock().unwrap() = result;
        })
        .is_err()
    {
        *state = Status::Failed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accept_only_release_tags_from_our_repository() {
        assert_eq!(release(&format!("{TAG}v1.2.3")), Some([1, 2, 3]));
        for t in [
            "v0.6",
            "v0.6.0-rc1",
            "1.2.3.4",
            "v1.02.3",
            "+1.2.3",
            "v1.2.3?x",
            "999999999999.0.0",
        ] {
            assert_eq!(release(&format!("{TAG}{t}")), None)
        }
        assert_eq!(release("https://example.org/releases/tag/v9.9.9"), None);
        assert_eq!(release(REPO), None);
    }
    #[test]
    fn compare_versions_numerically() {
        for (local, latest, order) in [
            ("0.9.9", [0, 10, 0], Ordering::Greater),
            ("0.6.0", [0, 6, 1], Ordering::Greater),
            ("1.0.0", [1, 0, 0], Ordering::Equal),
            ("0.6.0", [0, 5, 0], Ordering::Less),
            ("1.0.0", [0, 99, 99], Ordering::Less),
        ] {
            let status = Status::compare(Some(latest), local);
            assert_eq!(status, Status::Checked(latest, order));
            assert_eq!(status.available(), order == Ordering::Greater);
        }
        assert_eq!(Status::compare(None, "1.0.0"), Status::Failed);
    }
}
