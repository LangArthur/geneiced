//! The update check: asks GitHub for the latest release of Geneiced, so that
//! the application can say that a newer version exists. Nothing is
//! downloaded or installed.
//!
//! The check is one anonymous HTTPS request to the GitHub API. It sends
//! nothing but the request itself; its user agent names Geneiced and its
//! version, as GitHub asks.

use std::time::Duration;

pub use semver::Version;
use serde::Deserialize;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig};

/// The running version.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Longest wait for GitHub's answer, connection included.
const TIMEOUT: Duration = Duration::from_secs(15);
/// Largest answer read: a release with its notes is a few kilobytes.
const MAX_ANSWER: u64 = 1024 * 1024;
/// The version of the GitHub REST API the answer is read with.
const API_VERSION: &str = "2022-11-28";

/// The running version, parsed.
pub fn current_version() -> Version {
    // Cargo only accepts semantic versions, so this never falls back
    // (checked by a test).
    Version::parse(CURRENT).unwrap_or_else(|_| Version::new(0, 0, 0))
}

/// Whether the release `latest` is announced to a user running `current`
/// who skipped the version `skipped`: it must be newer than both.
pub fn is_announced(latest: &Version, current: &Version, skipped: Option<&Version>) -> bool {
    latest > current && skipped.is_none_or(|skipped| latest > skipped)
}

/// A GitHub repository where Geneiced's releases are published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repository {
    /// `owner/name`.
    path: &'static str,
}

/// Geneiced's repository, the `repository` of its Cargo manifest (checked
/// by a test).
pub const GENEICED: Repository = Repository {
    path: "LangArthur/geneiced",
};

impl Repository {
    /// The project page.
    pub fn page(&self) -> String {
        format!("https://github.com/{}", self.path)
    }

    /// The page of the release of `version`, tagged `v<version>`.
    pub fn release_page(&self, version: &Version) -> String {
        format!("https://github.com/{}/releases/tag/v{version}", self.path)
    }

    /// The API address of the latest release, which leaves out drafts and
    /// pre-releases.
    fn latest_release_api(&self) -> String {
        format!("https://api.github.com/repos/{}/releases/latest", self.path)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("the request failed: {0}")]
    Request(#[from] ureq::Error),
    #[error("the answer is not a release: {0}")]
    InvalidRelease(String),
    /// The check did not run to its end: its thread could not start, or it
    /// panicked.
    #[error("the check was interrupted")]
    Interrupted,
}

/// Asks GitHub for the latest release of a repository.
#[derive(Debug)]
pub struct Checker {
    agent: Agent,
    url: String,
}

impl Checker {
    pub fn new(repository: Repository) -> Self {
        let config = Agent::config_builder()
            .https_only(true)
            // The operating system's verifier, which knows the roots added
            // by antivirus software and company proxies.
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            );
        Self {
            agent: Self::agent(config),
            url: repository.latest_release_api(),
        }
    }

    fn agent(config: ureq::config::ConfigBuilder<ureq::typestate::AgentScope>) -> Agent {
        let config = config
            .timeout_global(Some(TIMEOUT))
            .user_agent(format!("Geneiced/{CURRENT}"))
            .accept("application/vnd.github+json")
            .build();
        Agent::new_with_config(config)
    }

    /// The version of the latest release, `None` when the repository has
    /// published none.
    pub fn latest_release(&self) -> Result<Option<Version>, UpdateError> {
        let response = self
            .agent
            .get(&self.url)
            .header("X-GitHub-Api-Version", API_VERSION)
            .call();
        let mut response = match response {
            Ok(response) => response,
            // GitHub answers 404 while nothing is released.
            Err(ureq::Error::StatusCode(404)) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let answer = response
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER)
            .read_to_vec()?;
        release_version(&answer)
    }
}

/// The part of GitHub's release object that is read.
#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// The version of the release in GitHub's answer, from its tag (`v1.2.3`
/// or `1.2.3`). Drafts and pre-releases are not releases.
fn release_version(answer: &[u8]) -> Result<Option<Version>, UpdateError> {
    let release: Release = serde_json::from_slice(answer)
        .map_err(|error| UpdateError::InvalidRelease(error.to_string()))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let tag = release.tag_name.trim();
    Version::parse(tag.strip_prefix('v').unwrap_or(tag))
        .map(Some)
        .map_err(|_| UpdateError::InvalidRelease(format!("the tag {tag:?} is not a version")))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn the_current_version_is_the_workspace_version() {
        assert_eq!(current_version().to_string(), CURRENT);
    }

    #[test]
    fn the_repository_is_the_one_of_the_manifest() {
        assert_eq!(GENEICED.page(), env!("CARGO_PKG_REPOSITORY"));
        assert_eq!(
            GENEICED.release_page(&version("0.2.0")),
            "https://github.com/LangArthur/geneiced/releases/tag/v0.2.0"
        );
        assert_eq!(
            GENEICED.latest_release_api(),
            "https://api.github.com/repos/LangArthur/geneiced/releases/latest"
        );
    }

    #[test]
    fn only_versions_newer_than_the_current_and_skipped_ones_are_announced() {
        let current = version("0.1.0");
        assert!(is_announced(&version("0.2.0"), &current, None));
        assert!(is_announced(&version("0.1.1"), &current, None));
        assert!(!is_announced(&version("0.1.0"), &current, None));
        assert!(!is_announced(&version("0.0.9"), &current, None));
        // A pre-release comes before its release.
        assert!(!is_announced(&version("0.1.0-beta.1"), &current, None));

        let skipped = version("0.2.0");
        assert!(!is_announced(&version("0.2.0"), &current, Some(&skipped)));
        assert!(is_announced(&version("0.2.1"), &current, Some(&skipped)));
        // A skipped version older than the running one changes nothing.
        let old = version("0.0.5");
        assert!(is_announced(&version("0.2.0"), &current, Some(&old)));
    }

    #[test]
    fn the_version_comes_from_the_tag_of_the_release() {
        let read = |answer: &str| release_version(answer.as_bytes());
        assert_eq!(
            read(r#"{"tag_name": "v1.2.3", "name": "Geneiced 1.2.3", "draft": false}"#).unwrap(),
            Some(version("1.2.3"))
        );
        assert_eq!(
            read(r#"{"tag_name": "0.4.0"}"#).unwrap(),
            Some(version("0.4.0"))
        );
        assert_eq!(
            read(r#"{"tag_name": "v2.0.0-rc.1"}"#).unwrap(),
            Some(version("2.0.0-rc.1"))
        );
        assert_eq!(
            read(r#"{"tag_name": "v1.0.0", "draft": true}"#).unwrap(),
            None
        );
        assert_eq!(
            read(r#"{"tag_name": "v1.0.0", "prerelease": true}"#).unwrap(),
            None
        );
        for invalid in [
            r#"{"tag_name": "latest"}"#,
            r#"{"tag_name": "v1.2"}"#,
            r#"{"name": "v1.2.3"}"#,
            "not json",
            "",
        ] {
            assert!(
                matches!(read(invalid), Err(UpdateError::InvalidRelease(_))),
                "{invalid:?}"
            );
        }
    }

    /// A server answering one request with `status` and `body`, which
    /// returns the request it received.
    fn serve(status: &str, body: String) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases/latest", listener.local_addr().unwrap());
        let status = status.to_owned();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut request = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                request.push_str(&line);
            }
            let mut stream = reader.into_inner();
            // The client may stop reading early (an answer too long).
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .and_then(|()| stream.flush());
            request
        });
        (url, server)
    }

    /// A checker of a local test server: plain HTTP, no proxy.
    fn local_checker(url: String) -> Checker {
        let config = Agent::config_builder().proxy(None);
        Checker {
            agent: Checker::agent(config),
            url,
        }
    }

    #[test]
    fn the_latest_release_is_asked_anonymously() {
        let (url, server) = serve("200 OK", r#"{"tag_name": "v0.3.0"}"#.to_owned());
        let latest = local_checker(url).latest_release().unwrap();
        assert_eq!(latest, Some(version("0.3.0")));

        let request = server.join().unwrap().to_ascii_lowercase();
        assert!(request.starts_with("get /releases/latest http/1.1\r\n"));
        assert!(request.contains(&format!("user-agent: geneiced/{CURRENT}\r\n")));
        assert!(request.contains("accept: application/vnd.github+json\r\n"));
        assert!(request.contains("x-github-api-version: 2022-11-28\r\n"));
        // Nothing identifies the user.
        assert!(!request.contains("cookie") && !request.contains("authorization"));
    }

    #[test]
    fn no_release_yet_is_not_an_error() {
        let (url, server) = serve("404 Not Found", r#"{"message": "Not Found"}"#.to_owned());
        assert_eq!(local_checker(url).latest_release().unwrap(), None);
        server.join().unwrap();
    }

    #[test]
    fn failures_are_errors() {
        let (url, server) = serve("403 Forbidden", r#"{"message": "rate limit"}"#.to_owned());
        assert!(matches!(
            local_checker(url).latest_release(),
            Err(UpdateError::Request(ureq::Error::StatusCode(403)))
        ));
        server.join().unwrap();

        let (url, server) = serve("200 OK", "<html></html>".to_owned());
        assert!(matches!(
            local_checker(url).latest_release(),
            Err(UpdateError::InvalidRelease(_))
        ));
        server.join().unwrap();

        // An answer too long to be a release is not read to its end.
        let long = format!(
            r#"{{"tag_name": "v1.0.0", "body": "{}"}}"#,
            "x".repeat(2 << 20)
        );
        let (url, server) = serve("200 OK", long);
        assert!(matches!(
            local_checker(url).latest_release(),
            Err(UpdateError::Request(ureq::Error::BodyExceedsLimit(_)))
        ));
        server.join().unwrap();
    }

    #[test]
    fn an_unreachable_server_is_an_error() {
        // A port that was free a moment ago: nobody listens on it.
        let address = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let checker = local_checker(format!("http://{address}/releases/latest"));
        assert!(matches!(
            checker.latest_release(),
            Err(UpdateError::Request(_))
        ));
    }

    #[test]
    fn the_real_checker_only_speaks_https() {
        let checker = Checker::new(GENEICED);
        assert!(checker.url.starts_with("https://"));
        let mut plain = local_checker("http://127.0.0.1:9/".to_owned());
        plain.agent = Checker::new(GENEICED).agent;
        assert!(matches!(
            plain.latest_release(),
            Err(UpdateError::Request(ureq::Error::RequireHttpsOnly(_)))
        ));
    }
}
