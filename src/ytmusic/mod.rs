//! A small, purpose-built client for the unofficial YouTube Music API.
//!
//! Only the endpoints the TUI needs are implemented. Everything is isolated
//! here so changes to the private API stay contained.

pub mod auth;
pub mod models;

use anyhow::{anyhow, Result};
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, USER_AGENT};
use serde_json::{json, Value};

use self::auth::CookieAuth;
use self::models::*;

const API_BASE: &str = "https://music.youtube.com/youtubei/v1";
const API_KEY: &str = "AIzaSyC9XL3ZjWddXya6X74dJoCTL-WEYFDNX30";
const CLIENT_NAME: &str = "WEB_REMIX";
const CLIENT_VERSION: &str = "1.20241127.01.00";
const USER_AGENT_VALUE: &str =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:120.0) Gecko/20100101 Firefox/120.0";

#[derive(Clone)]
pub struct YtMusicClient {
  http: reqwest::Client,
  auth: CookieAuth,
  lang: String,
  region: String,
}

impl YtMusicClient {
  pub fn new(cookie: Option<String>, lang: String, region: String) -> Result<Self> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
    headers.insert(
      CONTENT_TYPE,
      HeaderValue::from_static("application/json; charset=UTF-8"),
    );
    headers.insert(
      "X-Goog-Api-Format-Version",
      HeaderValue::from_static("2"),
    );
    headers.insert("X-YouTube-Client-Name", HeaderValue::from_static("67"));
    headers.insert(
      "X-YouTube-Client-Version",
      HeaderValue::from_static(CLIENT_VERSION),
    );
    headers.insert(
      "Origin",
      HeaderValue::from_static(auth::ORIGIN),
    );
    headers.insert(
      "Referer",
      HeaderValue::from_static("https://music.youtube.com/"),
    );

    let http = reqwest::Client::builder()
      .default_headers(headers)
      .build()
      .map_err(|e| anyhow!("failed to build HTTP client: {}", e))?;

    Ok(YtMusicClient {
      http,
      auth: CookieAuth::new(cookie),
      lang,
      region,
    })
  }

  pub fn is_authenticated(&self) -> bool {
    self.auth.is_authenticated()
  }

  fn context(&self) -> Value {
    json!({
      "client": {
        "clientName": CLIENT_NAME,
        "clientVersion": CLIENT_VERSION,
        "hl": self.lang,
        "gl": self.region,
      }
    })
  }

  async fn post(&self, endpoint: &str, mut body: Value) -> Result<Value> {
    body["context"] = self.context();

    let url = format!(
      "{}/{}?key={}&prettyPrint=false",
      API_BASE, endpoint, API_KEY
    );

    let mut request = self.http.post(&url).json(&body);
    if let Some(cookie) = self.auth.cookie_header() {
      request = request.header("Cookie", cookie);
    }
    if let Some(authorization) = self.auth.authorization() {
      request = request
        .header("Authorization", authorization)
        .header("X-Goog-AuthUser", "0")
        .header("X-Origin", auth::ORIGIN);
    }

    let response = request
      .send()
      .await
      .map_err(|e| anyhow!("YouTube Music request failed: {}", e))?;

    let status = response.status();
    let text = response
      .text()
      .await
      .map_err(|e| anyhow!("failed to read YouTube Music response: {}", e))?;

    if !status.is_success() {
      return Err(anyhow!(
        "YouTube Music returned HTTP {}: {}",
        status,
        truncate(&text, 300)
      ));
    }

    serde_json::from_str(&text)
      .map_err(|e| anyhow!("failed to parse YouTube Music response: {}", e))
  }

  async fn browse_body(&self, mut body: Value) -> Result<Value> {
    self.post("browse", std::mem::take(&mut body)).await
  }

  pub async fn search(&self, query: &str) -> Result<SearchResults> {
    let body = json!({ "query": query });
    let value = self.post("search", body).await?;

    let mut results = SearchResults::default();

    for renderer in collect_renderers(&value, "musicResponsiveListItemRenderer") {
      if renderer.get("playlistItemData").is_some() {
        if let Some(song) = parse_song(renderer, None, results.songs.len() + 1) {
          push_unique_song(&mut results.songs, song);
        }
      } else {
        parse_non_song_renderer(renderer, &mut results);
      }
    }

    for renderer in collect_renderers(&value, "musicTwoRowItemRenderer") {
      parse_two_row_renderer(renderer, &mut results);
    }

    // Some searches return a prominent "card" result whose contents are not
    // wrapped in the usual renderers we scan above.
    for renderer in collect_renderers(&value, "musicCardShelfRenderer") {
      let title = renderer.get("title").map(text_of).unwrap_or_default();
      let _ = title;
    }

    Ok(results)
  }

  pub async fn browse_album(&self, browse_id: &str) -> Result<Album> {
    let body = json!({ "browseId": browse_id });
    let value = self.browse_body(body).await?;
    self.parse_album_value(browse_id, &value)
  }

  pub async fn album_tracks(
    &self,
    browse_id: &str,
    continuation: Option<String>,
  ) -> Result<ContinuationPage<Song>> {
    let body = match continuation {
      Some(token) => json!({ "continuation": token }),
      None => json!({ "browseId": browse_id }),
    };
    let value = self.browse_body(body).await?;

    let album_ref = album_ref_from_header(&value);
    let mut songs = parse_songs(&value, Some(&album_ref), None);
    let total = songs.len() as u32;
    Ok(ContinuationPage::new(
      songs.drain(..).collect(),
      find_continuation(&value),
      total,
    ))
  }

  pub async fn browse_playlist(
    &self,
    playlist_id: &str,
    continuation: Option<String>,
  ) -> Result<ContinuationPage<Song>> {
    let body = match continuation {
      Some(token) => json!({ "continuation": token }),
      None => {
        let browse_id = if playlist_id.starts_with("VL") {
          playlist_id.to_string()
        } else {
          format!("VL{}", playlist_id)
        };
        json!({ "browseId": browse_id })
      }
    };
    let value = self.browse_body(body).await?;

    let album_ref = AlbumRef::default();
    let mut songs = parse_songs(&value, Some(&album_ref), None);
    let total = songs.len() as u32;
    Ok(ContinuationPage::new(
      songs.drain(..).collect(),
      find_continuation(&value),
      total,
    ))
  }

  pub async fn browse_artist(&self, browse_id: &str) -> Result<ArtistPage> {
    let body = json!({ "browseId": browse_id });
    let value = self.browse_body(body).await?;

    let mut page = ArtistPage::default();

    let name = first_renderer(&value, "musicImmersiveHeaderRenderer")
      .and_then(|r| r.get("title"))
      .map(text_of)
      .or_else(|| {
        first_renderer(&value, "musicResponsiveHeaderRenderer")
          .and_then(|r| r.get("title"))
          .map(text_of)
      })
      .unwrap_or_else(|| browse_id.to_string());

    let subscribers = first_renderer(&value, "musicImmersiveHeaderRenderer")
      .and_then(|r| r.get("subscriptionButton"))
      .and_then(|button| {
        button
          .get("subscribeButtonRenderer")
          .and_then(|r| r.get("subscriberCountText"))
      })
      .map(text_of)
      .unwrap_or_default();

    page.artist = Artist {
      id: browse_id.to_string(),
      name,
      subscribers,
      uri: browse_id.to_string(),
    };

    // Top songs live in a musicShelfRenderer.
    for shelf in collect_renderers(&value, "musicShelfRenderer") {
      if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
        for item in contents {
          if let Some(renderer) = item.get("musicResponsiveListItemRenderer") {
            if let Some(song) = parse_song(renderer, None, page.top_tracks.len() + 1) {
              page.top_tracks.push(song);
            }
          }
        }
      }
    }

    // Albums and related artists are carousel items.
    for renderer in collect_renderers(&value, "musicTwoRowItemRenderer") {
      match navigation_page(renderer) {
        Some((page_type, id)) if page_type == "MUSIC_PAGE_TYPE_ALBUM" => {
          if let Some(album) = parse_album(renderer, id) {
            if !page.albums.iter().any(|a| a.id == album.id) {
              page.albums.push(album);
            }
          }
        }
        Some((page_type, id)) if page_type == "MUSIC_PAGE_TYPE_ARTIST" => {
          if let Some(artist) = parse_artist(renderer, id) {
            if !page.related_artists.iter().any(|a| a.id == artist.id) {
              page.related_artists.push(artist);
            }
          }
        }
        _ => {}
      }
    }

    Ok(page)
  }

  pub async fn library_songs(&self, continuation: Option<String>) -> Result<ContinuationPage<Song>> {
    let body = match continuation {
      Some(token) => json!({ "continuation": token }),
      None => json!({ "browseId": "FEmusic_liked_videos" }),
    };
    let value = self.browse_body(body).await?;
    Ok(ContinuationPage::new(
      parse_songs(&value, None, None),
      find_continuation(&value),
      0,
    ))
  }

  pub async fn library_albums(
    &self,
    continuation: Option<String>,
  ) -> Result<ContinuationPage<SavedAlbum>> {
    let body = match continuation {
      Some(token) => json!({ "continuation": token }),
      None => json!({ "browseId": "FEmusic_liked_albums" }),
    };
    let value = self.browse_body(body).await?;

    let mut albums = Vec::new();
    for renderer in collect_renderers(&value, "musicTwoRowItemRenderer") {
      if let Some((page_type, id)) = navigation_page(renderer) {
        if page_type == "MUSIC_PAGE_TYPE_ALBUM" {
          if let Some(album) = parse_album(renderer, id) {
            albums.push(SavedAlbum { album });
          }
        }
      }
    }
    // Some layouts use responsive list items instead of a grid.
    for renderer in collect_renderers(&value, "musicResponsiveListItemRenderer") {
      if renderer.get("playlistItemData").is_none() {
        if let Some((page_type, id)) = navigation_page(renderer) {
          if page_type == "MUSIC_PAGE_TYPE_ALBUM" {
            if let Some(album) = parse_album(renderer, id) {
              if !albums.iter().any(|a| a.album.id == album.id) {
                albums.push(SavedAlbum { album });
              }
            }
          }
        }
      }
    }

    Ok(ContinuationPage::new(
      albums,
      find_continuation(&value),
      0,
    ))
  }

  pub async fn library_artists(
    &self,
    continuation: Option<String>,
  ) -> Result<ContinuationPage<Artist>> {
    let body = match continuation {
      Some(token) => json!({ "continuation": token }),
      None => json!({ "browseId": "FEmusic_library_corpus_artists" }),
    };
    let value = self.browse_body(body).await?;

    let mut artists = Vec::new();
    for renderer in collect_renderers(&value, "musicTwoRowItemRenderer") {
      if let Some((page_type, id)) = navigation_page(renderer) {
        if page_type == "MUSIC_PAGE_TYPE_ARTIST" {
          if let Some(artist) = parse_artist(renderer, id) {
            artists.push(artist);
          }
        }
      }
    }
    for renderer in collect_renderers(&value, "musicResponsiveListItemRenderer") {
      if renderer.get("playlistItemData").is_none() {
        if let Some((page_type, id)) = navigation_page(renderer) {
          if page_type == "MUSIC_PAGE_TYPE_ARTIST" {
            if let Some(artist) = parse_artist(renderer, id) {
              if !artists.iter().any(|a| a.id == artist.id) {
                artists.push(artist);
              }
            }
          }
        }
      }
    }

    Ok(ContinuationPage::new(
      artists,
      find_continuation(&value),
      0,
    ))
  }

  pub async fn library_playlists(
    &self,
    continuation: Option<String>,
  ) -> Result<ContinuationPage<Playlist>> {
    let body = match continuation {
      Some(token) => json!({ "continuation": token }),
      None => json!({ "browseId": "FEmusic_liked_playlists" }),
    };
    let value = self.browse_body(body).await?;

    let mut playlists = Vec::new();
    for renderer in collect_renderers(&value, "musicTwoRowItemRenderer") {
      if let Some((page_type, id)) = navigation_page(renderer) {
        if page_type == "MUSIC_PAGE_TYPE_PLAYLIST" {
          if let Some(playlist) = parse_playlist(renderer, id) {
            playlists.push(playlist);
          }
        }
      }
    }
    for renderer in collect_renderers(&value, "musicResponsiveListItemRenderer") {
      if renderer.get("playlistItemData").is_none() {
        if let Some((page_type, id)) = navigation_page(renderer) {
          if page_type == "MUSIC_PAGE_TYPE_PLAYLIST" {
            if let Some(playlist) = parse_playlist(renderer, id) {
              if !playlists.iter().any(|p| p.id == playlist.id) {
                playlists.push(playlist);
              }
            }
          }
        }
      }
    }

    Ok(ContinuationPage::new(
      playlists,
      find_continuation(&value),
      0,
    ))
  }

  pub async fn history(&self) -> Result<ContinuationPage<PlayHistory>> {
    let value = self
      .browse_body(json!({ "browseId": "FEmusic_history" }))
      .await?;
    let songs = parse_songs(&value, None, None);
    let total = songs.len() as u32;
    Ok(ContinuationPage::new(
      songs
        .into_iter()
        .map(|track| PlayHistory { track })
        .collect(),
      find_continuation(&value),
      total,
    ))
  }

  pub async fn rate_song(&self, video_id: &str, liked: bool) -> Result<()> {
    let endpoint = if liked { "like/like" } else { "like/removelike" };
    self
      .post(endpoint, json!({ "target": { "videoId": video_id } }))
      .await?;
    Ok(())
  }

  pub async fn rate_playlist(&self, playlist_id: &str, liked: bool) -> Result<()> {
    let endpoint = if liked { "like/like" } else { "like/removelike" };
    self
      .post(
        endpoint,
        json!({ "target": { "playlistId": playlist_id } }),
      )
      .await?;
    Ok(())
  }

  pub async fn subscribe_artist(&self, channel_id: &str, subscribe: bool) -> Result<()> {
    let endpoint = if subscribe {
      "subscription/subscribe"
    } else {
      "subscription/unsubscribe"
    };
    self
      .post(endpoint, json!({ "channelIds": [channel_id] }))
      .await?;
    Ok(())
  }

  pub async fn account_info(&self) -> Result<Account> {
    if !self.auth.is_authenticated() {
      return Ok(Account {
        id: "anonymous".to_string(),
        display_name: "Anonymous".to_string(),
        country: None,
      });
    }

    let value = self.post("account/account_menu", json!({})).await?;
    let name = find_key_text(&value, "accountName").unwrap_or_else(|| "YouTube Music".into());
    Ok(Account {
      id: "me".to_string(),
      display_name: name,
      country: None,
    })
  }

  fn parse_album_value(&self, browse_id: &str, value: &Value) -> Result<Album> {
    let header = first_renderer(value, "musicResponsiveHeaderRenderer")
      .or_else(|| first_renderer(value, "musicEditablePlaylistDetailHeaderRenderer"))
      .ok_or_else(|| anyhow!("album response did not contain a header"))?;

    let name = header
      .get("title")
      .map(text_of)
      .filter(|t| !t.is_empty())
      .unwrap_or_else(|| browse_id.to_string());

    let subtitle_runs = runs_of(header.get("subtitle"));
    let album_type = subtitle_runs
      .iter()
      .find(|run| {
        let text = run_text(run).to_ascii_lowercase();
        text == "album" || text == "single" || text == "ep" || text == "compilation"
      })
      .map(|run| run_text(run))
      .or_else(|| Some("Album".to_string()));

    let release_date = subtitle_runs
      .iter()
      .rev()
      .map(|run| run_text(run))
      .find(|text| is_year(text))
      .unwrap_or_default();

    let mut artists = Vec::new();
    if let Some(strapline) = header.get("straplineTextOne") {
      for run in runs_of(Some(strapline)) {
        if let Some((page_type, id)) = run_navigation_page(run) {
          if page_type == "MUSIC_PAGE_TYPE_ARTIST" {
            artists.push(ArtistRef::new(id, run_text(run)));
          }
        }
      }
      if artists.is_empty() {
        let name = text_of(strapline);
        if !name.is_empty() {
          artists.push(ArtistRef::unknown(name));
        }
      }
    }
    if artists.is_empty() {
      for run in &subtitle_runs {
        if let Some((page_type, id)) = run_navigation_page(run) {
          if page_type == "MUSIC_PAGE_TYPE_ARTIST" {
            artists.push(ArtistRef::new(id, run_text(run)));
          }
        }
      }
    }

    let total_tracks = header
      .get("secondSubtitle")
      .map(text_of)
      .and_then(|text| leading_number(&text))
      .unwrap_or(0);

    let playlist_id = find_watch_playlist_id(header)
      .or_else(|| find_watch_playlist_id(value))
      .unwrap_or_default();

    let album_ref = AlbumRef::new(browse_id, name.clone());
    let mut songs = parse_songs(value, Some(&album_ref), Some(&artists));
    let total = if total_tracks > 0 {
      total_tracks
    } else {
      songs.len() as u32
    };

    Ok(Album {
      id: browse_id.to_string(),
      playlist_id,
      name,
      artists,
      album_type,
      release_date,
      tracks: ContinuationPage::new(
        songs.drain(..).collect(),
        find_continuation(value),
        total,
      ),
      total_tracks: total,
      uri: browse_id.to_string(),
    })
  }

  /// Resolve the audio playlist id for an album, which is required to add or
  /// remove it from the library.
  pub async fn album_playlist_id(&self, browse_id: &str) -> Result<String> {
    let value = self
      .browse_body(json!({ "browseId": browse_id }))
      .await?;
    find_watch_playlist_id(&value)
      .ok_or_else(|| anyhow!("could not resolve playlist id for album {}", browse_id))
  }
}

fn truncate(text: &str, max: usize) -> String {
  if text.chars().count() <= max {
    text.to_string()
  } else {
    text.chars().take(max).collect::<String>() + "..."
  }
}

fn collect_renderers<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
  let mut out = Vec::new();
  collect_renderers_into(value, key, &mut out);
  out
}

fn collect_renderers_into<'a>(value: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
  match value {
    Value::Object(map) => {
      if let Some(inner) = map.get(key) {
        out.push(inner);
      }
      for (_, child) in map {
        collect_renderers_into(child, key, out);
      }
    }
    Value::Array(items) => {
      for child in items {
        collect_renderers_into(child, key, out);
      }
    }
    _ => {}
  }
}

fn first_renderer<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
  collect_renderers(value, key).into_iter().next()
}

fn text_of(value: &Value) -> String {
  if let Some(text) = value.get("simpleText").and_then(|v| v.as_str()) {
    return text.to_string();
  }
  if let Some(runs) = value.get("runs").and_then(|v| v.as_array()) {
    return runs
      .iter()
      .filter_map(|run| run.get("text").and_then(|v| v.as_str()))
      .collect::<Vec<&str>>()
      .join("");
  }
  String::new()
}

fn runs_of(value: Option<&Value>) -> Vec<&Value> {
  value
    .and_then(|v| v.get("runs"))
    .and_then(|v| v.as_array())
    .map(|runs| runs.iter().collect())
    .unwrap_or_default()
}

fn run_text(run: &Value) -> String {
  run
    .get("text")
    .and_then(|v| v.as_str())
    .unwrap_or_default()
    .to_string()
}

fn run_navigation_page(run: &Value) -> Option<(String, String)> {
  let browse = run.get("navigationEndpoint")?.get("browseEndpoint")?;
  let id = browse.get("browseId")?.as_str()?.to_string();
  let page_type = browse
    .get("browseEndpointContextSupportedConfigs")
    .and_then(|c| c.get("browseEndpointContextMusicConfig"))
    .and_then(|c| c.get("pageType"))
    .and_then(|v| v.as_str())
    .unwrap_or_default()
    .to_string();
  Some((page_type, id))
}

fn navigation_page(renderer: &Value) -> Option<(String, String)> {
  let browse = renderer.get("navigationEndpoint")?.get("browseEndpoint")?;
  let id = browse.get("browseId")?.as_str()?.to_string();
  let page_type = browse
    .get("browseEndpointContextSupportedConfigs")
    .and_then(|c| c.get("browseEndpointContextMusicConfig"))
    .and_then(|c| c.get("pageType"))
    .and_then(|v| v.as_str())
    .unwrap_or_default()
    .to_string();
  Some((page_type, id))
}

fn is_year(text: &str) -> bool {
  text.len() == 4 && text.chars().all(|c| c.is_ascii_digit())
}

fn leading_number(text: &str) -> Option<u32> {
  let digits: String = text
    .trim()
    .chars()
    .take_while(|c| c.is_ascii_digit() || *c == ',')
    .filter(|c| *c != ',')
    .collect();
  if digits.is_empty() {
    None
  } else {
    digits.parse().ok()
  }
}

fn parse_duration(text: &str) -> Option<u32> {
  let text = text.trim();
  if text.is_empty() || !text.contains(':') {
    return None;
  }
  let parts: Vec<&str> = text.split(':').collect();
  if parts.len() > 3 {
    return None;
  }
  let mut seconds = 0u32;
  for part in parts {
    let value: u32 = part.trim().parse().ok()?;
    seconds = seconds * 60 + value;
  }
  Some(seconds * 1000)
}

fn find_first_duration(runs: &[&Value]) -> Option<u32> {
  runs
    .iter()
    .filter_map(|run| parse_duration(&run_text(run)))
    .next()
}

fn find_continuation(value: &Value) -> Option<String> {
  if let Some(token) = collect_renderers(value, "continuationCommand")
    .into_iter()
    .find_map(|command| command.get("token").and_then(|v| v.as_str()))
  {
    return Some(token.to_string());
  }

  collect_renderers(value, "nextContinuationData")
    .into_iter()
    .find_map(|data| data.get("continuation").and_then(|v| v.as_str()))
    .map(|token| token.to_string())
}

fn find_watch_playlist_id(value: &Value) -> Option<String> {
  if let Some(renderer) = first_renderer_optional(value, "musicPlayButtonRenderer") {
    if let Some(id) = renderer
      .get("playNavigationEndpoint")
      .and_then(|e| e.get("watchPlaylistEndpoint"))
      .and_then(|e| e.get("playlistId"))
      .and_then(|v| v.as_str())
    {
      return Some(id.to_string());
    }
  }
  if let Some(endpoint) = collect_renderers(value, "watchPlaylistEndpoint")
    .into_iter()
    .next()
  {
    if let Some(id) = endpoint.get("playlistId").and_then(|v| v.as_str()) {
      return Some(id.to_string());
    }
  }
  None
}

fn first_renderer_optional<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
  first_renderer(value, key)
}

fn find_key_text(value: &Value, key: &str) -> Option<String> {
  match value {
    Value::Object(map) => {
      if let Some(inner) = map.get(key) {
        let text = text_of(inner);
        if !text.is_empty() {
          return Some(text);
        }
      }
      map.values().find_map(|child| find_key_text(child, key))
    }
    Value::Array(items) => items.iter().find_map(|child| find_key_text(child, key)),
    _ => None,
  }
}

fn album_ref_from_header(value: &Value) -> AlbumRef {
  let name = first_renderer(value, "musicResponsiveHeaderRenderer")
    .and_then(|header| header.get("title"))
    .map(text_of)
    .unwrap_or_default();
  AlbumRef::new(String::new(), name)
}

fn parse_songs(
  value: &Value,
  album: Option<&AlbumRef>,
  fallback_artists: Option<&[ArtistRef]>,
) -> Vec<Song> {
  let mut songs = Vec::new();
  let mut index = 0;
  for renderer in collect_renderers(value, "musicResponsiveListItemRenderer") {
    if renderer.get("playlistItemData").is_none() {
      continue;
    }
    index += 1;
    if let Some(mut song) = parse_song(renderer, album, index) {
      if song.artists.is_empty() {
        if let Some(artists) = fallback_artists {
          song.artists = artists.to_vec();
        }
      }
      if !songs.iter().any(|existing: &Song| existing.video_id == song.video_id) {
        songs.push(song);
      }
    }
  }
  songs
}

fn parse_song(renderer: &Value, album: Option<&AlbumRef>, track_number: usize) -> Option<Song> {
  let video_id = renderer
    .get("playlistItemData")
    .and_then(|data| data.get("videoId"))
    .and_then(|v| v.as_str())?
    .to_string();

  let flex = renderer
    .get("flexColumns")
    .and_then(|v| v.as_array())
    .cloned()
    .unwrap_or_default();

  let title = flex
    .get(0)
    .and_then(|column| column.get("musicResponsiveListItemFlexColumnRenderer"))
    .and_then(|column| column.get("text"))
    .map(text_of)
    .unwrap_or_else(|| video_id.clone());

  let mut artists = Vec::new();
  let mut duration_ms = 0;

  // Second flex column usually holds type/artist/duration information.
  if let Some(column) = flex
    .get(1)
    .and_then(|column| column.get("musicResponsiveListItemFlexColumnRenderer"))
    .and_then(|column| column.get("text"))
  {
    let runs = runs_of(Some(column));
    for run in &runs {
      if duration_ms == 0 {
        if let Some(ms) = parse_duration(&run_text(run)) {
          duration_ms = ms;
          continue;
        }
      }
    }
    artists = parse_artists_from_runs(&runs);
  }

  // The first flex column only holds the title, so it must not be used as an
  // artist fallback (doing so would show the song title as the artist).

  if duration_ms == 0 {
    if let Some(fixed) = renderer.get("fixedColumns").and_then(|v| v.as_array()) {
      for column in fixed {
        if let Some(text) = column
          .get("musicResponsiveListItemFixedColumnRenderer")
          .and_then(|c| c.get("text"))
        {
          if let Some(ms) = parse_duration(&text_of(text)) {
            duration_ms = ms;
            break;
          }
        }
      }
    }
  }

  if duration_ms == 0 {
    for column in &flex {
      if let Some(text) = column
        .get("musicResponsiveListItemFlexColumnRenderer")
        .and_then(|c| c.get("text"))
      {
        if let Some(ms) = find_first_duration(&runs_of(Some(text))) {
          duration_ms = ms;
          break;
        }
      }
    }
  }

  let album = album.cloned().unwrap_or_default();

  Some(Song {
    id: Some(video_id.clone()),
    video_id: video_id.clone(),
    name: title,
    artists,
    album,
    duration_ms,
    track_number: track_number as u32,
    uri: video_id,
    explicit: false,
  })
}

fn parse_artists_from_runs(runs: &[&Value]) -> Vec<ArtistRef> {
  let mut artists = Vec::new();

  for run in runs {
    let text = run_text(run);
    let trimmed = text.trim();
    if trimmed.is_empty()
      || trimmed == "•"
      || trimmed == "&"
      || trimmed.eq_ignore_ascii_case("song")
      || trimmed.eq_ignore_ascii_case("video")
      || trimmed.eq_ignore_ascii_case("album")
      || trimmed.eq_ignore_ascii_case("single")
      || trimmed.eq_ignore_ascii_case("ep")
      || parse_duration(trimmed).is_some()
      || trimmed.contains("plays")
      || trimmed.contains("views")
      || trimmed.contains("subscriber")
      || trimmed.contains("audience")
      || trimmed.contains("songs")
      || trimmed.contains("minutes")
    {
      continue;
    }

    let id = run_navigation_page(run)
      .filter(|(page_type, _)| page_type == "MUSIC_PAGE_TYPE_ARTIST")
      .map(|(_, id)| id)
      .unwrap_or_default();

    for part in split_artist_names(trimmed) {
      if !artists
        .iter()
        .any(|artist: &ArtistRef| artist.name.eq_ignore_ascii_case(&part))
      {
        artists.push(ArtistRef::new(id.clone(), part));
      }
    }
  }

  artists
}

fn split_artist_names(text: &str) -> Vec<String> {
  text
    .split(" & ")
    .flat_map(|part| part.split(", "))
    .map(|part| part.trim().to_string())
    .filter(|part| !part.is_empty())
    .collect()
}

fn parse_non_song_renderer(renderer: &Value, results: &mut SearchResults) {
  let Some((page_type, id)) = navigation_page(renderer) else {
    return;
  };

  match page_type.as_str() {
    "MUSIC_PAGE_TYPE_ALBUM" => {
      if let Some(album) = parse_album(renderer, id) {
        if !results.albums.iter().any(|existing| existing.id == album.id) {
          results.albums.push(album);
        }
      }
    }
    "MUSIC_PAGE_TYPE_ARTIST" => {
      if let Some(artist) = parse_artist(renderer, id) {
        if !results.artists.iter().any(|existing| existing.id == artist.id) {
          results.artists.push(artist);
        }
      }
    }
    "MUSIC_PAGE_TYPE_PLAYLIST" => {
      if let Some(playlist) = parse_playlist(renderer, id) {
        if !results
          .playlists
          .iter()
          .any(|existing| existing.id == playlist.id)
        {
          results.playlists.push(playlist);
        }
      }
    }
    _ => {}
  }
}

fn parse_two_row_renderer(renderer: &Value, results: &mut SearchResults) {
  let Some((page_type, id)) = navigation_page(renderer) else {
    return;
  };

  match page_type.as_str() {
    "MUSIC_PAGE_TYPE_ALBUM" => {
      if let Some(album) = parse_album(renderer, id) {
        if !results.albums.iter().any(|existing| existing.id == album.id) {
          results.albums.push(album);
        }
      }
    }
    "MUSIC_PAGE_TYPE_ARTIST" => {
      if let Some(artist) = parse_artist(renderer, id) {
        if !results.artists.iter().any(|existing| existing.id == artist.id) {
          results.artists.push(artist);
        }
      }
    }
    "MUSIC_PAGE_TYPE_PLAYLIST" => {
      if let Some(playlist) = parse_playlist(renderer, id) {
        if !results
          .playlists
          .iter()
          .any(|existing| existing.id == playlist.id)
        {
          results.playlists.push(playlist);
        }
      }
    }
    _ => {}
  }
}

fn renderer_title(renderer: &Value) -> String {
  renderer
    .get("title")
    .map(text_of)
    .filter(|text| !text.is_empty())
    .or_else(|| {
      renderer
        .get("flexColumns")
        .and_then(|v| v.as_array())
        .and_then(|columns| columns.get(0))
        .and_then(|column| column.get("musicResponsiveListItemFlexColumnRenderer"))
        .and_then(|column| column.get("text"))
        .map(text_of)
    })
    .unwrap_or_default()
}

fn renderer_subtitle_runs(renderer: &Value) -> Vec<&Value> {
  if let Some(subtitle) = renderer.get("subtitle") {
    return runs_of(Some(subtitle));
  }
  renderer
    .get("flexColumns")
    .and_then(|v| v.as_array())
    .and_then(|columns| columns.get(1))
    .and_then(|column| column.get("musicResponsiveListItemFlexColumnRenderer"))
    .and_then(|column| column.get("text"))
    .map(|text| runs_of(Some(text)))
    .unwrap_or_default()
}

fn parse_album(renderer: &Value, id: String) -> Option<Album> {
  let name = renderer_title(renderer);
  if name.is_empty() {
    return None;
  }

  let subtitle_runs = renderer_subtitle_runs(renderer);
  let mut artists = parse_artists_from_runs(&subtitle_runs);
  if artists.is_empty() {
    // Plain-text subtitles: "Album • Daft Punk • 2013"
    let texts: Vec<String> = subtitle_runs.iter().map(|run| run_text(run)).collect();
    for text in texts {
      let trimmed = text.trim();
      if trimmed.is_empty()
        || trimmed == "•"
        || trimmed.eq_ignore_ascii_case("album")
        || trimmed.eq_ignore_ascii_case("single")
        || trimmed.eq_ignore_ascii_case("ep")
        || is_year(trimmed)
        || trimmed.contains("songs")
        || trimmed.contains("minutes")
      {
        continue;
      }
      artists = split_artist_names(trimmed)
        .into_iter()
        .map(ArtistRef::unknown)
        .collect();
      if !artists.is_empty() {
        break;
      }
    }
  }

  let release_date = subtitle_runs
    .iter()
    .rev()
    .map(|run| run_text(run))
    .find(|text| is_year(text))
    .unwrap_or_default();

  let album_type = subtitle_runs
    .iter()
    .map(|run| run_text(run))
    .find(|text| {
      let lower = text.to_ascii_lowercase();
      lower == "album" || lower == "single" || lower == "ep" || lower == "compilation"
    })
    .or_else(|| Some("Album".to_string()));

  Some(Album {
    id: id.clone(),
    playlist_id: String::new(),
    name,
    artists,
    album_type,
    release_date,
    tracks: ContinuationPage::new(Vec::new(), None, 0),
    total_tracks: 0,
    uri: id,
  })
}

fn parse_artist(renderer: &Value, id: String) -> Option<Artist> {
  let name = renderer_title(renderer);
  if name.is_empty() {
    return None;
  }

  let subscribers = renderer_subtitle_runs(renderer)
    .iter()
    .map(|run| run_text(run))
    .find(|text| text.contains("subscriber") || text.contains("audience"))
    .unwrap_or_default();

  Some(Artist {
    id: id.clone(),
    name,
    subscribers,
    uri: id,
  })
}

fn parse_playlist(renderer: &Value, browse_id: String) -> Option<Playlist> {
  let name = renderer_title(renderer);
  if name.is_empty() {
    return None;
  }

  let id = browse_id
    .strip_prefix("VL")
    .unwrap_or(&browse_id)
    .to_string();

  let subtitle_runs = renderer_subtitle_runs(renderer);
  let mut owner_name = String::new();
  let mut track_count = 0;

  for text in subtitle_runs.iter().map(|run| run_text(run)) {
    let trimmed = text.trim();
    if trimmed.is_empty()
      || trimmed == "•"
      || trimmed.eq_ignore_ascii_case("playlist")
      || trimmed.eq_ignore_ascii_case("album")
      || is_year(trimmed)
      || trimmed.contains("views")
      || trimmed.contains("plays")
      || trimmed.contains("minutes")
      || trimmed.contains("hours")
    {
      continue;
    }
    if let Some(count) = leading_number(trimmed) {
      if trimmed.contains("song") {
        track_count = count;
        continue;
      }
    }
    if owner_name.is_empty() {
      owner_name = trimmed.to_string();
    }
  }

  Some(Playlist {
    id: id.clone(),
    name,
    owner: PlaylistOwner {
      id: String::new(),
      name: owner_name,
    },
    public: true,
    tracks: PlaylistTrackCount {
      total: track_count,
    },
    uri: id,
  })
}

fn push_unique_song(songs: &mut Vec<Song>, song: Song) {
  if !songs.iter().any(|existing| existing.video_id == song.video_id) {
    songs.push(song);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parses_durations() {
    assert_eq!(parse_duration("3:48"), Some(228_000));
    assert_eq!(parse_duration("1:02:03"), Some(3_723_000));
    assert_eq!(parse_duration("not a duration"), None);
  }

  #[test]
  fn parses_leading_numbers() {
    assert_eq!(leading_number("34 songs"), Some(34));
    assert_eq!(leading_number("1.6K views"), Some(1));
    assert_eq!(leading_number("no number"), None);
  }

  #[test]
  fn strips_artist_separators() {
    assert_eq!(
      split_artist_names("Daft Punk & Todd Edwards"),
      vec!["Daft Punk".to_string(), "Todd Edwards".to_string()]
    );
    assert_eq!(
      split_artist_names("A, B & C"),
      vec!["A".to_string(), "B".to_string(), "C".to_string()]
    );
  }
}
