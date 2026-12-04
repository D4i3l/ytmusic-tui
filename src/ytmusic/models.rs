//! Domain models for the (unofficial) YouTube Music API.
//!
//! The shapes intentionally mirror the handful of field names the TUI cares
//! about (`name`, `artists`, `album`, `duration_ms`, ...), which keeps the
//! rendering code straightforward.

#[derive(Clone, Debug, PartialEq)]
pub struct ArtistRef {
  pub id: String,
  pub name: String,
}

impl ArtistRef {
  pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
    ArtistRef {
      id: id.into(),
      name: name.into(),
    }
  }

  pub fn unknown(name: impl Into<String>) -> Self {
    ArtistRef {
      id: String::new(),
      name: name.into(),
    }
  }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlbumRef {
  pub id: String,
  pub name: String,
}

impl AlbumRef {
  pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
    AlbumRef {
      id: id.into(),
      name: name.into(),
    }
  }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
  /// YouTube `videoId`. Kept as an `Option` so callers can use the same
  /// pattern as the old Spotify models.
  pub id: Option<String>,
  pub video_id: String,
  pub name: String,
  pub artists: Vec<ArtistRef>,
  pub album: AlbumRef,
  pub duration_ms: u32,
  /// YouTube Music does not expose stable track numbers; this is the
  /// position within the album/playlist we received it from (1-based).
  pub track_number: u32,
  /// Kept for convenience: YouTube Music has no URI scheme, so this is the
  /// `videoId`.
  pub uri: String,
  pub explicit: bool,
}

impl Song {
  pub fn from_video_id(video_id: impl Into<String>) -> Self {
    let video_id = video_id.into();
    Song {
      id: Some(video_id.clone()),
      uri: video_id.clone(),
      video_id,
      ..Song::default()
    }
  }

  pub fn artist_string(&self) -> String {
    self
      .artists
      .iter()
      .map(|artist| artist.name.as_str())
      .collect::<Vec<&str>>()
      .join(", ")
  }

  pub fn url(&self) -> String {
    format!("https://music.youtube.com/watch?v={}", self.video_id)
  }
}

#[derive(Clone, Debug, Default)]
pub struct ContinuationPage<T> {
  pub items: Vec<T>,
  pub continuation: Option<String>,
  /// Total number of items when known. YouTube Music rarely reports this, so
  /// it is best-effort.
  pub total: u32,
}

impl<T> ContinuationPage<T> {
  pub fn new(items: Vec<T>, continuation: Option<String>, total: u32) -> Self {
    ContinuationPage {
      items,
      continuation,
      total,
    }
  }

  pub fn is_empty(&self) -> bool {
    self.items.is_empty()
  }
}

#[derive(Clone, Debug, Default)]
pub struct Album {
  /// `browseId` (starts with `MPREb_`).
  pub id: String,
  /// Audio playlist id (starts with `OLAK5uy_`), used for like/unlike.
  pub playlist_id: String,
  pub name: String,
  pub artists: Vec<ArtistRef>,
  pub album_type: Option<String>,
  pub release_date: String,
  pub tracks: ContinuationPage<Song>,
  pub total_tracks: u32,
  pub uri: String,
}

impl Album {
  pub fn url(&self) -> String {
    if !self.playlist_id.is_empty() {
      format!(
        "https://music.youtube.com/playlist?list={}",
        self.playlist_id
      )
    } else {
      format!("https://music.youtube.com/browse/{}", self.id)
    }
  }
}

#[derive(Clone, Debug, Default)]
pub struct SavedAlbum {
  pub album: Album,
}

#[derive(Clone, Debug, Default)]
pub struct SavedTrack {
  pub track: Song,
}

#[derive(Clone, Debug, Default)]
pub struct Artist {
  /// `browseId` (starts with `UC`).
  pub id: String,
  pub name: String,
  pub subscribers: String,
  pub uri: String,
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistOwner {
  pub id: String,
  pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistTrackCount {
  pub total: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Playlist {
  /// Playlist id without the `VL` / `RD` browse prefix.
  pub id: String,
  pub name: String,
  pub owner: PlaylistOwner,
  pub public: bool,
  pub tracks: PlaylistTrackCount,
  pub uri: String,
}

impl Playlist {
  pub fn url(&self) -> String {
    format!("https://music.youtube.com/playlist?list={}", self.id)
  }
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistTrack {
  pub track: Option<Song>,
}

#[derive(Clone, Debug, Default)]
pub struct PlayHistory {
  pub track: Song,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RepeatState {
  Off,
  Track,
  Context,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContextType {
  Album,
  Artist,
  Playlist,
  Song,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackContext {
  pub uri: String,
  pub _type: ContextType,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayingItem {
  Track(Song),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
  pub name: String,
  pub volume_percent: u32,
}

impl Default for Device {
  fn default() -> Self {
    Device {
      name: "mpv".to_string(),
      volume_percent: 100,
    }
  }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CurrentlyPlaybackContext {
  pub item: Option<PlayingItem>,
  pub is_playing: bool,
  pub shuffle_state: bool,
  pub repeat_state: RepeatState,
  pub device: Device,
  pub progress_ms: Option<u32>,
  pub context: Option<PlaybackContext>,
}

impl Default for CurrentlyPlaybackContext {
  fn default() -> Self {
    CurrentlyPlaybackContext {
      item: None,
      is_playing: false,
      shuffle_state: false,
      repeat_state: RepeatState::Off,
      device: Device::default(),
      progress_ms: None,
      context: None,
    }
  }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
  pub id: String,
  pub display_name: String,
  pub country: Option<String>,
}

/// The combined result of a YouTube Music search query.
#[derive(Clone, Debug, Default)]
pub struct SearchResults {
  pub songs: Vec<Song>,
  pub albums: Vec<Album>,
  pub artists: Vec<Artist>,
  pub playlists: Vec<Playlist>,
}

#[derive(Clone, Debug, Default)]
pub struct ArtistPage {
  pub artist: Artist,
  pub top_tracks: Vec<Song>,
  pub albums: Vec<Album>,
  pub related_artists: Vec<Artist>,
}
