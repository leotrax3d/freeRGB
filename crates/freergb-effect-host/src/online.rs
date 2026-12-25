//! Client for freeRGB's own online service, a Supabase project: calls the few
//! database functions in `supabase/migrations`. The built-in key is public; it
//! allows these functions and nothing else (docs/ONLINE_SERVICES.md).

use reqwest::blocking::Client as Http;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

const URL: &str = "https://npmusnanktruifnvznyv.supabase.co";
const KEY: &str = "sb_publishable_jMoyDUb-EFNWKhyR0xALFA_k0Vis944";
/// Point the app at another project, or at none with an empty URL.
pub const URL_VARIABLE: &str = "FREERGB_SUPABASE_URL";
const KEY_VARIABLE: &str = "FREERGB_SUPABASE_KEY";
const MAX_REPLY: u64 = 128 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No answer; the same request may work later.
    Unreachable,
    /// The service answered with this HTTP status.
    Refused(u16),
    Invalid,
}

impl Error {
    /// Whether sending the same request again can help.
    pub fn is_temporary(&self) -> bool {
        match self {
            Self::Unreachable => true,
            // 404 and 5xx also come from a paused project.
            Self::Refused(status) => matches!(status, 404 | 408 | 429 | 500..),
            Self::Invalid => false,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable => f.write_str("The online service cannot be reached"),
            Self::Refused(429) => f.write_str("Too many requests. Please try again later."),
            Self::Refused(status) => write!(f, "The online service refused the request ({status})"),
            Self::Invalid => f.write_str("Invalid answer from the online service"),
        }
    }
}

impl From<Error> for String {
    fn from(error: Error) -> Self {
        error.to_string()
    }
}

pub struct Service {
    url: String,
    key: String,
    http: Http,
}

impl Service {
    /// `None` if the service was switched off with an empty URL.
    pub fn configured() -> Result<Option<Self>, String> {
        if cfg!(test) {
            return Ok(None);
        }
        let url = std::env::var(URL_VARIABLE).unwrap_or_else(|_| URL.into());
        let key = std::env::var(KEY_VARIABLE).unwrap_or_else(|_| KEY.into());
        if url.is_empty() {
            return Ok(None);
        }
        Self::new(&url, key, false).map(Some)
    }

    /// `local` also accepts plain HTTP on this computer, for tests.
    pub fn new(url: &str, key: String, local: bool) -> Result<Self, String> {
        let parsed = reqwest::Url::parse(url).map_err(|_| "Invalid online service address")?;
        let local = local
            && parsed.scheme() == "http"
            && matches!(parsed.host_str(), Some("127.0.0.1" | "localhost"));
        if (parsed.scheme() != "https" && !local)
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || parsed.path() != "/"
        {
            return Err("The online service needs an HTTPS address without a path".into());
        }
        let http = Http::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "Cannot initialize the online service")?;
        Ok(Self {
            url: url.trim_end_matches('/').into(),
            key,
            http,
        })
    }

    pub fn call(&self, function: &str, arguments: &Value) -> Result<Value, Error> {
        let reply = self
            .http
            .post(format!("{}/rest/v1/rpc/{function}", self.url))
            .header("apikey", &self.key)
            .header("Content-Type", "application/json")
            .body(arguments.to_string())
            .send()
            .map_err(|_| Error::Unreachable)?;
        let status = reply.status();
        if !status.is_success() {
            return Err(Error::Refused(status.as_u16()));
        }
        let mut bytes = Vec::new();
        reply
            .take(MAX_REPLY + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Unreachable)?;
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        if bytes.len() as u64 > MAX_REPLY {
            return Err(Error::Invalid);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)
    }
}

/// A local stand-in for the service: answers the given replies in order and
/// returns the function names and arguments it was called with.
#[doc(hidden)]
pub fn stand_in(
    replies: Vec<(u16, Value)>,
) -> (Service, std::thread::JoinHandle<Vec<(String, Value)>>) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("local port");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    let server = std::thread::spawn(move || {
        let mut calls = Vec::new();
        for (status, body) in replies {
            let (mut socket, _) = listener.accept().expect("connection");
            let mut reader = BufReader::new(socket.try_clone().expect("socket"));
            let (mut function, mut length, mut key) = (String::new(), 0, false);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).expect("header");
                let line = line.trim_end().to_lowercase();
                if line.is_empty() {
                    break;
                }
                if let Some(rest) = line.strip_prefix("post /rest/v1/rpc/") {
                    function = rest.split(' ').next().unwrap_or_default().into();
                } else if let Some(n) = line.strip_prefix("content-length: ") {
                    length = n.parse().expect("length");
                }
                key |= line == "apikey: test-key";
            }
            assert!(key, "every request carries the key");
            let mut bytes = vec![0; length];
            reader.read_exact(&mut bytes).expect("body");
            calls.push((function, serde_json::from_slice(&bytes).expect("JSON")));
            let body = if body.is_null() {
                String::new()
            } else {
                body.to_string()
            };
            write!(
                socket,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .expect("reply");
        }
        calls
    });
    let service = Service::new(&url, "test-key".into(), true).expect("service");
    (service, server)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_https_addresses_are_accepted() {
        let new = |url: &str| Service::new(url, String::new(), false);
        assert!(new(URL).is_ok());
        for url in [
            "http://example.org",
            "http://127.0.0.1",
            "https://user@example.org",
            "https://example.org/path",
            "https://example.org?x",
            "no address",
        ] {
            assert!(new(url).is_err(), "{url}");
        }
    }

    #[test]
    fn a_paused_or_busy_service_is_worth_another_try() {
        assert!(Error::Refused(429).is_temporary() && Error::Refused(540).is_temporary());
        assert!(!Error::Refused(400).is_temporary());
    }
}
