//! Which published version is newer (the update checks of every app).

/// The repository whose releases are offered as updates.
pub const REPO: &str = "Kerxs/Lumi";

pub fn parse_version(text: &str) -> Vec<u64> {
    let mut n: Vec<u64> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(3)
        .filter_map(|s| s.parse().ok())
        .collect();
    if n.is_empty() {
        return vec![0];
    }
    n.resize(3, 0);
    n
}

/// A test build (`1.1.0-Beta1`) is older than the release of the same number, so it updates to it.
fn beta(text: &str) -> u64 {
    let lower = text.to_ascii_lowercase();
    let Some(at) = lower.find("beta") else { return u64::MAX };
    let rest = lower[at + 4..].trim_start_matches('.');
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(u64::MAX)
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    (parse_version(remote), beta(remote)) > (parse_version(local), beta(local))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builds_are_older_than_their_release() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(!is_newer("1.0.1", "1.0.1"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(is_newer("v1.1.0", "1.1.0-Beta1"));
        assert!(is_newer("1.1.0-Beta2", "1.1.0-Beta1"));
        assert!(is_newer("1.1.0-beta.10", "1.1.0-Beta2"));
        assert!(!is_newer("1.1.0-Beta1", "1.1.0"));
        assert!(is_newer("1.1.0-Beta1", "1.0.2"));
        assert_eq!(parse_version("x"), vec![0]);
    }
}
