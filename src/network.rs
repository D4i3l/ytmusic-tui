use crate::app::{
  ActiveBlock, AlbumTableContext, App, ArtistBlock, RouteId, SelectedAlbum, SelectedFullAlbum,
  TrackTableContext,
};
use crate::config::ClientConfig;
use crate::player::Player;
use crate::ytmusic::models::{
  Album, Artist, ContinuationPage, CurrentlyPlaybackContext, Device, PlaylistTrack, PlayingItem,
  SavedTrack, Song,
};
use crate::ytmusic::YtMusicClient;
use anyhow::anyhow;
use std::sync::{Arc, Mutex};
use tokio::sync::Mutex as AsyncMutex;

#[derive(Debug)]
pub enum IoEvent {
  GetCurrentPlayback,
  GetPlaylists,
  GetSearchResults(String),
  SetTracksToTable(Vec<Song>),
  GetPlaylistTracks(String, Option<String>),
  GetCurrentSavedTracks(Option<String>),
  StartPlayback(Option<String>, Option<Vec<Song>>, Option<usize>),
  UpdateSearchLimits(u32, u32),
  Seek(u32),
  NextTrack,
  PreviousTrack,
  Shuffle(bool),
  Repeat,
  PausePlayback,
  ChangeVolume(u8),
  GetArtist(String, String),
  GetAlbumTracks(Box<Album>),
  GetCurrentUserSavedAlbums(Option<String>),
  CurrentUserSavedAlbumsContains(Vec<String>),
  CurrentUserSavedAlbumDelete(String),
  CurrentUserSavedAlbumAdd(String),
  UserUnfollowArtists(Vec<String>),
  UserFollowArtists(Vec<String>),
  UserFollowPlaylist(String),
  UserUnfollowPlaylist(String),
  GetUser,
  ToggleSaveTrack(String),
  GetRecentlyPlayed,
  GetFollowedArtists(Option<String>),
  SetArtistsToTable(Vec<Artist>),
  UserArtistFollowCheck(Vec<String>),
  GetAlbum(String),
  GetAlbumForTrack(String),
  CurrentUserSavedTracksContains(Vec<String>),
  AddItemToQueue(Song),
}

pub struct Network {
  pub client: YtMusicClient,
  pub player: Arc<Mutex<Player>>,
  pub large_search_limit: u32,
  pub small_search_limit: u32,
  pub client_config: ClientConfig,
  pub app: Arc<AsyncMutex<App>>,
}

impl Network {
  pub fn new(
    client: YtMusicClient,
    player: Arc<Mutex<Player>>,
    client_config: ClientConfig,
    app: Arc<AsyncMutex<App>>,
  ) -> Self {
    Network {
      client,
      player,
      large_search_limit: 20,
      small_search_limit: 20,
      client_config,
      app,
    }
  }

  pub async fn handle_network_event(&mut self, io_event: IoEvent) {
    match io_event {
      IoEvent::GetCurrentPlayback => {
        self.get_current_playback().await;
      }
      IoEvent::GetPlaylists => {
        self.get_current_user_playlists().await;
      }
      IoEvent::GetUser => {
        self.get_user().await;
      }
      IoEvent::GetSearchResults(search_term) => {
        self.get_search_results(search_term).await;
      }
      IoEvent::SetTracksToTable(tracks) => {
        self.set_tracks_to_table(tracks).await;
      }
      IoEvent::GetPlaylistTracks(playlist_id, continuation) => {
        self.get_playlist_tracks(playlist_id, continuation).await;
      }
      IoEvent::GetCurrentSavedTracks(continuation) => {
        self.get_current_user_saved_tracks(continuation).await;
      }
      IoEvent::StartPlayback(context_uri, songs, offset) => {
        self.start_playback(context_uri, songs, offset).await;
      }
      IoEvent::UpdateSearchLimits(large, small) => {
        self.large_search_limit = large;
        self.small_search_limit = small;
      }
      IoEvent::Seek(position_ms) => {
        self.seek(position_ms).await;
      }
      IoEvent::NextTrack => {
        self.next_track().await;
      }
      IoEvent::PreviousTrack => {
        self.previous_track().await;
      }
      IoEvent::Shuffle(shuffle_state) => {
        self.shuffle(shuffle_state).await;
      }
      IoEvent::Repeat => {
        self.repeat().await;
      }
      IoEvent::PausePlayback => {
        self.pause_playback().await;
      }
      IoEvent::ChangeVolume(volume) => {
        self.change_volume(volume).await;
      }
      IoEvent::GetArtist(artist_id, artist_name) => {
        self.get_artist(artist_id, artist_name).await;
      }
      IoEvent::GetAlbumTracks(album) => {
        self.get_album_tracks(*album).await;
      }
      IoEvent::GetCurrentUserSavedAlbums(continuation) => {
        self.get_current_user_saved_albums(continuation).await;
      }
      IoEvent::CurrentUserSavedAlbumsContains(album_ids) => {
        // Membership checks would require one request per album; the library
        // page already tells us what is saved.
        let mut app = self.app.lock().await;
        for id in album_ids {
          app.saved_album_ids_set.insert(id);
        }
      }
      IoEvent::CurrentUserSavedAlbumDelete(album_id) => {
        self.current_user_saved_album_delete(album_id).await;
      }
      IoEvent::CurrentUserSavedAlbumAdd(album_id) => {
        self.current_user_saved_album_add(album_id).await;
      }
      IoEvent::UserUnfollowArtists(artist_ids) => {
        self.user_unfollow_artists(artist_ids).await;
      }
      IoEvent::UserFollowArtists(artist_ids) => {
        self.user_follow_artists(artist_ids).await;
      }
      IoEvent::UserFollowPlaylist(playlist_id) => {
        self.user_follow_playlist(playlist_id, true).await;
      }
      IoEvent::UserUnfollowPlaylist(playlist_id) => {
        self.user_follow_playlist(playlist_id, false).await;
      }
      IoEvent::ToggleSaveTrack(track_id) => {
        self.toggle_save_track(track_id).await;
      }
      IoEvent::GetRecentlyPlayed => {
        self.get_recently_played().await;
      }
      IoEvent::GetFollowedArtists(continuation) => {
        self.get_followed_artists(continuation).await;
      }
      IoEvent::SetArtistsToTable(artists) => {
        self.set_artists_to_table(artists).await;
      }
      IoEvent::UserArtistFollowCheck(artist_ids) => {
        // Subscriptions are not cheaply queryable in bulk; assume the library
        // page is the source of truth.
        let mut app = self.app.lock().await;
        for id in artist_ids {
          app.followed_artist_ids_set.insert(id);
        }
      }
      IoEvent::GetAlbum(album_id) => {
        self.get_album(album_id).await;
      }
      IoEvent::GetAlbumForTrack(track_id) => {
        self.get_album_for_track(track_id).await;
      }
      IoEvent::CurrentUserSavedTracksContains(track_ids) => {
        // YouTube Music does not expose a bulk "liked" check. The liked songs
        // library page seeds this set; keep it optimistic otherwise.
        let mut app = self.app.lock().await;
        for id in track_ids {
          app.liked_song_ids_set.insert(id);
        }
      }
      IoEvent::AddItemToQueue(song) => {
        self.add_item_to_queue(song).await;
      }
    };

    let mut app = self.app.lock().await;
    app.is_loading = false;
  }

  async fn handle_error(&mut self, e: anyhow::Error) {
    let mut app = self.app.lock().await;
    app.handle_error(e);
  }

  fn build_playback_context(&self) -> Option<CurrentlyPlaybackContext> {
    let mut player = self.player.lock().unwrap();
    let state = player.state();
    let mut song = player.current_song().cloned()?;
    if state.duration_ms > 0 {
      song.duration_ms = state.duration_ms;
    }

    Some(CurrentlyPlaybackContext {
      item: Some(PlayingItem::Track(song)),
      is_playing: !state.paused,
      shuffle_state: player.shuffle,
      repeat_state: player.repeat,
      device: Device {
        name: "mpv".to_string(),
        volume_percent: state.volume,
      },
      progress_ms: state.position_ms,
      context: None,
    })
  }

  async fn update_playback_context(&mut self) {
    let context = self.build_playback_context();
    let progress = context
      .as_ref()
      .and_then(|context| context.progress_ms)
      .unwrap_or(0);
    let mut app = self.app.lock().await;
    app.current_playback_context = context;
    app.song_progress_ms = u128::from(progress);
    app.is_fetching_current_playback = false;
    app.instant_since_last_current_playback_poll = std::time::Instant::now();
    app.seek_ms = None;
  }

  async fn get_current_playback(&mut self) {
    let (error, finished) = {
      let mut player = self.player.lock().unwrap();
      let _ = player.state();
      (player.take_error(), player.take_track_finished())
    };

    if let Some(err) = error {
      self.handle_error(anyhow!(err)).await;
      self.update_playback_context().await;
      return;
    }

    if finished {
      let result = self.player.lock().unwrap().next();
      if let Err(e) = result {
        self.handle_error(e).await;
        return;
      }
    }

    self.update_playback_context().await;
  }

  async fn get_user(&mut self) {
    match self.client.account_info().await {
      Ok(user) => {
        let mut app = self.app.lock().await;
        app.user = Some(user);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_current_user_playlists(&mut self) {
    match self.client.library_playlists(None).await {
      Ok(playlists) => {
        let mut app = self.app.lock().await;
        app.playlists = Some(playlists);
        app.selected_playlist_index = Some(0);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_search_results(&mut self, search_term: String) {
    match self.client.search(&search_term).await {
      Ok(results) => {
        let limit = self.small_search_limit as usize;
        let mut songs = results.songs;
        let mut albums = results.albums;
        let mut artists = results.artists;
        let mut playlists = results.playlists;
        songs.truncate(limit);
        albums.truncate(limit);
        artists.truncate(limit);
        playlists.truncate(limit);

        let album_ids = albums.iter().map(|album| album.id.clone()).collect();
        let artist_ids = artists.iter().map(|artist| artist.id.clone()).collect();

        let tracks = ContinuationPage::new(songs, None, 0);
        let albums = ContinuationPage::new(albums, None, 0);
        let artists = ContinuationPage::new(artists, None, 0);
        let playlists = ContinuationPage::new(playlists, None, 0);

        let mut app = self.app.lock().await;
        app.search_results.tracks = Some(tracks);
        app.search_results.albums = Some(albums);
        app.search_results.artists = Some(artists);
        app.search_results.playlists = Some(playlists);
        app.dispatch(IoEvent::CurrentUserSavedAlbumsContains(album_ids));
        app.dispatch(IoEvent::UserArtistFollowCheck(artist_ids));
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn set_tracks_to_table(&mut self, tracks: Vec<Song>) {
    let mut app = self.app.lock().await;
    app.track_table.tracks = tracks;
  }

  async fn set_artists_to_table(&mut self, artists: Vec<Artist>) {
    let mut app = self.app.lock().await;
    app.artists = artists;
  }

  async fn get_playlist_tracks(&mut self, playlist_id: String, continuation: Option<String>) {
    match self.client.browse_playlist(&playlist_id, continuation.clone()).await {
      Ok(songs) => {
        let tracks = ContinuationPage::new(
          songs
            .items
            .iter()
            .cloned()
            .map(|track| PlaylistTrack { track: Some(track) })
            .collect::<Vec<PlaylistTrack>>(),
          songs.continuation.clone(),
          songs.total,
        );

        let song_list = songs.items;

        self.set_tracks_to_table(song_list).await;

        let mut app = self.app.lock().await;
        if continuation.is_none() {
          app.playlist_tracks = Some(tracks);
          app.track_table.context = Some(TrackTableContext::MyPlaylists);
          if app.get_current_route().id != RouteId::TrackTable {
            app.push_navigation_stack(RouteId::TrackTable, ActiveBlock::TrackTable);
          }
        } else if let Some(existing) = &mut app.playlist_tracks {
          existing.items.extend(tracks.items);
          existing.continuation = tracks.continuation;
        }
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_current_user_saved_tracks(&mut self, continuation: Option<String>) {
    match self.client.library_songs(continuation.clone()).await {
      Ok(songs) => {
        let saved_tracks = ContinuationPage::new(
          songs
            .items
            .iter()
            .cloned()
            .map(|track| SavedTrack { track })
            .collect::<Vec<SavedTrack>>(),
          songs.continuation.clone(),
          songs.total,
        );

        let mut app = self.app.lock().await;
        if continuation.is_none() {
          app.track_table.tracks = songs.items;
          app.library.saved_tracks = Default::default();
          app.track_table.context = Some(TrackTableContext::SavedTracks);
        } else {
          app.track_table.tracks.extend(songs.items);
        }
        let ids = app
          .track_table
          .tracks
          .iter()
          .filter_map(|track| track.id.clone())
          .collect::<Vec<String>>();
        for id in ids {
          app.liked_song_ids_set.insert(id);
        }
        app.library.saved_tracks.add_pages(saved_tracks);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn start_playback(
    &mut self,
    context_uri: Option<String>,
    songs: Option<Vec<Song>>,
    offset: Option<usize>,
  ) {
    let queue = match (songs, context_uri) {
      (Some(songs), _) => songs,
      (None, Some(uri)) => match self.resolve_context(&uri).await {
        Ok(songs) => songs,
        Err(e) => {
          self.handle_error(e).await;
          return;
        }
      },
      (None, None) => {
        let result = self.player.lock().unwrap().resume();
        if let Err(e) = result {
          self.handle_error(e).await;
          return;
        }
        self.update_playback_context().await;
        return;
      }
    };

    if queue.is_empty() {
      return;
    }

    let offset = offset.unwrap_or(0);
    let result = self.player.lock().unwrap().play_queue(queue, offset);
    if let Err(e) = result {
      self.handle_error(e).await;
      return;
    }

    {
      let mut app = self.app.lock().await;
      app.song_progress_ms = 0;
      app.seek_ms = None;
    }
    self.update_playback_context().await;
  }

  async fn resolve_context(&self, uri: &str) -> anyhow::Result<Vec<Song>> {
    if uri.starts_with("MPREb_") {
      let album = self.client.browse_album(uri).await?;
      Ok(album.tracks.items)
    } else {
      let page = self.client.browse_playlist(uri, None).await?;
      Ok(page.items)
    }
  }

  async fn seek(&mut self, position_ms: u32) {
    let result = self.player.lock().unwrap().seek(position_ms);
    if let Err(e) = result {
      self.handle_error(e).await;
      return;
    }
    self.update_playback_context().await;
  }

  async fn next_track(&mut self) {
    let result = self.player.lock().unwrap().next();
    if let Err(e) = result {
      self.handle_error(e).await;
      return;
    }
    self.update_playback_context().await;
  }

  async fn previous_track(&mut self) {
    let result = self.player.lock().unwrap().previous();
    if let Err(e) = result {
      self.handle_error(e).await;
      return;
    }
    self.update_playback_context().await;
  }

  async fn shuffle(&mut self, shuffle_state: bool) {
    let mut player = self.player.lock().unwrap();
    player.shuffle = shuffle_state;
    drop(player);

    let mut app = self.app.lock().await;
    if let Some(context) = &mut app.current_playback_context {
      context.shuffle_state = shuffle_state;
    }
  }

  async fn repeat(&mut self) {
    let repeat_state = self.player.lock().unwrap().cycle_repeat();
    let mut app = self.app.lock().await;
    if let Some(context) = &mut app.current_playback_context {
      context.repeat_state = repeat_state;
    }
  }

  async fn pause_playback(&mut self) {
    let mut player = self.player.lock().unwrap();
    let result = if player.paused {
      player.resume()
    } else {
      player.pause()
    };
    drop(player);

    if let Err(e) = result {
      self.handle_error(e).await;
      return;
    }
    self.update_playback_context().await;
  }

  async fn change_volume(&mut self, volume: u8) {
    let result = self.player.lock().unwrap().set_volume(volume.into());
    if let Err(e) = result {
      self.handle_error(e).await;
      return;
    }
    let mut app = self.app.lock().await;
    if let Some(context) = &mut app.current_playback_context {
      context.device.volume_percent = volume.into();
    }
  }

  async fn get_artist(&mut self, artist_id: String, input_artist_name: String) {
    match self.client.browse_artist(&artist_id).await {
      Ok(page) => {
        let artist_name = if input_artist_name.is_empty() {
          page.artist.name.clone()
        } else {
          input_artist_name
        };
        let albums = ContinuationPage::new(page.albums, None, 0);

        let mut app = self.app.lock().await;
        app.artist = Some(crate::app::Artist {
          artist_name,
          albums,
          related_artists: page.related_artists,
          top_tracks: page.top_tracks,
          selected_album_index: 0,
          selected_related_artist_index: 0,
          selected_top_track_index: 0,
          artist_hovered_block: ArtistBlock::TopTracks,
          artist_selected_block: ArtistBlock::Empty,
        });
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_album_tracks(&mut self, album: Album) {
    match self.client.browse_album(&album.id).await {
      Ok(full_album) => {
        let tracks = full_album.tracks.clone();
        let mut app = self.app.lock().await;
        app.selected_album_simplified = Some(SelectedAlbum {
          album: full_album,
          tracks,
          selected_index: 0,
        });
        app.album_table_context = AlbumTableContext::Simplified;
        app.push_navigation_stack(RouteId::AlbumTracks, ActiveBlock::AlbumTracks);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_album(&mut self, album_id: String) {
    match self.client.browse_album(&album_id).await {
      Ok(album) => {
        let mut app = self.app.lock().await;
        app.selected_album_full = Some(SelectedFullAlbum {
          album,
          selected_index: 0,
        });
        app.album_table_context = AlbumTableContext::Full;
        app.push_navigation_stack(RouteId::AlbumTracks, ActiveBlock::AlbumTracks);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_album_for_track(&mut self, track_id: String) {
    let album_id = {
      let player = self.player.lock().unwrap();
      player
        .current_song()
        .filter(|song| song.video_id == track_id)
        .map(|song| song.album.id.clone())
        .unwrap_or_default()
    };

    if album_id.is_empty() {
      return;
    }

    match self.client.browse_album(&album_id).await {
      Ok(album) => {
        let selected_index = album
          .tracks
          .items
          .iter()
          .position(|song| song.video_id == track_id)
          .unwrap_or(0);
        let mut app = self.app.lock().await;
        app.selected_album_full = Some(SelectedFullAlbum {
          album,
          selected_index,
        });
        app.saved_album_tracks_index = selected_index;
        app.album_table_context = AlbumTableContext::Full;
        app.push_navigation_stack(RouteId::AlbumTracks, ActiveBlock::AlbumTracks);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_current_user_saved_albums(&mut self, continuation: Option<String>) {
    match self.client.library_albums(continuation.clone()).await {
      Ok(saved_albums) => {
        if !saved_albums.items.is_empty() {
          let mut app = self.app.lock().await;
          if continuation.is_none() {
            app.library.saved_albums = Default::default();
          }
          for saved in &saved_albums.items {
            app.saved_album_ids_set.insert(saved.album.id.clone());
          }
          app.library.saved_albums.add_pages(saved_albums);
        }
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn current_user_saved_album_delete(&mut self, album_id: String) {
    match self.client.album_playlist_id(&album_id).await {
      Ok(playlist_id) => {
        if let Err(e) = self.client.rate_playlist(&playlist_id, false).await {
          self.handle_error(e).await;
          return;
        }
        self.get_current_user_saved_albums(None).await;
        let mut app = self.app.lock().await;
        app.saved_album_ids_set.remove(&album_id);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn current_user_saved_album_add(&mut self, album_id: String) {
    match self.client.album_playlist_id(&album_id).await {
      Ok(playlist_id) => {
        if let Err(e) = self.client.rate_playlist(&playlist_id, true).await {
          self.handle_error(e).await;
          return;
        }
        let mut app = self.app.lock().await;
        app.saved_album_ids_set.insert(album_id);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_followed_artists(&mut self, continuation: Option<String>) {
    match self.client.library_artists(continuation.clone()).await {
      Ok(saved_artists) => {
        let mut app = self.app.lock().await;
        app.artists = saved_artists.items.clone();
        if continuation.is_none() {
          app.library.saved_artists = Default::default();
        }
        for artist in &saved_artists.items {
          app.followed_artist_ids_set.insert(artist.id.clone());
        }
        app.library.saved_artists.add_pages(saved_artists);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn user_unfollow_artists(&mut self, artist_ids: Vec<String>) {
    for id in &artist_ids {
      if let Err(e) = self.client.subscribe_artist(id, false).await {
        self.handle_error(e).await;
        return;
      }
    }
    self.get_followed_artists(None).await;
    let mut app = self.app.lock().await;
    for id in artist_ids {
      app.followed_artist_ids_set.remove(&id);
    }
  }

  async fn user_follow_artists(&mut self, artist_ids: Vec<String>) {
    for id in &artist_ids {
      if let Err(e) = self.client.subscribe_artist(id, true).await {
        self.handle_error(e).await;
        return;
      }
    }
    self.get_followed_artists(None).await;
    let mut app = self.app.lock().await;
    for id in artist_ids {
      app.followed_artist_ids_set.insert(id);
    }
  }

  async fn user_follow_playlist(&mut self, playlist_id: String, follow: bool) {
    if let Err(e) = self.client.rate_playlist(&playlist_id, follow).await {
      self.handle_error(e).await;
      return;
    }
    self.get_current_user_playlists().await;
  }

  async fn toggle_save_track(&mut self, track_id: String) {
    let already_liked = {
      let app = self.app.lock().await;
      app.liked_song_ids_set.contains(&track_id)
    };

    let liked = !already_liked;
    match self.client.rate_song(&track_id, liked).await {
      Ok(()) => {
        let mut app = self.app.lock().await;
        if liked {
          app.liked_song_ids_set.insert(track_id);
        } else {
          app.liked_song_ids_set.remove(&track_id);
        }
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn get_recently_played(&mut self) {
    match self.client.history().await {
      Ok(result) => {
        let mut app = self.app.lock().await;
        app.recently_played.result = Some(result);
      }
      Err(e) => self.handle_error(e).await,
    }
  }

  async fn add_item_to_queue(&mut self, song: Song) {
    let result = self.player.lock().unwrap().enqueue(song);
    if let Err(e) = result {
      self.handle_error(e).await;
    }
  }
}

// Kept for callers that still want the old helper shape.
pub fn unsupported(feature: &str) -> anyhow::Error {
  anyhow!(
    "{} is not available in YouTube Music mode",
    feature
  )
}
