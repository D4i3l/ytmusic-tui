//! Cookie-based authentication for the unofficial YouTube Music API.
//!
//! YouTube Music accepts a normal browser cookie header. Authenticated
//! requests additionally require a `SAPISIDHASH` authorization header derived
//! from the `SAPISID` cookie (or one of its `__Secure-*` variants).

use sha1::Sha1;
use std::time::{SystemTime, UNIX_EPOCH};

pub const ORIGIN: &str = "https://music.youtube.com";

#[derive(Clone, Debug, Default)]
pub struct CookieAuth {
  cookie_header: Option<String>,
  sapisid: Option<String>,
  sapisid_header_name: &'static str,
}

impl CookieAuth {
  pub fn new(cookie: Option<String>) -> Self {
    let cookie_header = cookie
      .map(|c| c.trim().to_string())
      .filter(|c| !c.is_empty());

    let mut auth = CookieAuth {
      cookie_header,
      sapisid: None,
      sapisid_header_name: "SAPISIDHASH",
    };

    if let Some(header) = &auth.cookie_header {
      let cookies = parse_cookies(header);
      if let Some(value) = cookies
        .iter()
        .find(|(name, _)| name == "SAPISID")
        .map(|(_, value)| value.clone())
      {
        auth.sapisid = Some(value);
        auth.sapisid_header_name = "SAPISIDHASH";
      } else if let Some(value) = cookies
        .iter()
        .find(|(name, _)| name == "__Secure-3PAPISID")
        .map(|(_, value)| value.clone())
      {
        auth.sapisid = Some(value);
        auth.sapisid_header_name = "SAPISID3PHASH";
      } else if let Some(value) = cookies
        .iter()
        .find(|(name, _)| name == "__Secure-1PAPISID")
        .map(|(_, value)| value.clone())
      {
        auth.sapisid = Some(value);
        auth.sapisid_header_name = "SAPISID1PHASH";
      }
    }

    auth
  }

  pub fn is_authenticated(&self) -> bool {
    self.sapisid.is_some()
  }

  pub fn cookie_header(&self) -> Option<&str> {
    self.cookie_header.as_deref()
  }

  /// Build the value of the `Authorization` header, if we have a SAPISID.
  pub fn authorization(&self) -> Option<String> {
    let sapisid = self.sapisid.as_ref()?;
    let timestamp = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .ok()?
      .as_secs();
    let payload = format!("{} {} {}", timestamp, sapisid, ORIGIN);
    let mut hasher = Sha1::new();
    hasher.update(payload.as_bytes());
    let hash = hasher.digest().to_string();
    Some(format!(
      "{} {}_{}",
      self.sapisid_header_name, timestamp, hash
    ))
  }
}

/// Split a cookie header into `(name, value)` pairs, ignoring the attributes
/// browsers sometimes append (they are harmless but not useful to us).
fn parse_cookies(header: &str) -> Vec<(String, String)> {
  header
    .split(';')
    .filter_map(|part| {
      let mut pieces = part.trim().splitn(2, '=');
      let name = pieces.next()?.trim();
      let value = pieces.next()?.trim();
      if name.is_empty() || value.is_empty() {
        None
      } else {
        Some((name.to_string(), value.to_string()))
      }
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn extracts_sapisid_from_cookie_header() {
    let auth = CookieAuth::new(Some(
      "VISITOR_INFO1_LIVE=abc; SAPISID=deadbeef; __Secure-3PAPISID=other".to_string(),
    ));
    assert!(auth.is_authenticated());
    assert!(auth.authorization().unwrap().starts_with("SAPISIDHASH "));
  }

  #[test]
  fn anonymous_auth_has_no_authorization() {
    let auth = CookieAuth::new(None);
    assert!(!auth.is_authenticated());
    assert!(auth.authorization().is_none());
  }

  #[test]
  fn prefers_secure_3p_when_sapisid_missing() {
    let auth = CookieAuth::new(Some("__Secure-3PAPISID=xyz".to_string()));
    assert!(auth
      .authorization()
      .unwrap()
      .starts_with("SAPISID3PHASH "));
  }
}
