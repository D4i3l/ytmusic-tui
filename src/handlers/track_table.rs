use super::{
  super::app::{App, TrackTableContext},
  common_key_events,
};
use crate::event::Key;
use crate::network::IoEvent;
use rand::{thread_rng, Rng};

pub fn handler(key: Key, app: &mut App) {
  match key {
    k if common_key_events::left_event(k) => common_key_events::handle_left_event(app),
    k if common_key_events::down_event(k) => {
      let next_index = common_key_events::on_down_press_handler(
        &app.track_table.tracks,
        Some(app.track_table.selected_index),
      );
      app.track_table.selected_index = next_index;
    }
    k if common_key_events::up_event(k) => {
      let next_index = common_key_events::on_up_press_handler(
        &app.track_table.tracks,
        Some(app.track_table.selected_index),
      );
      app.track_table.selected_index = next_index;
    }
    k if common_key_events::high_event(k) => {
      app.track_table.selected_index = common_key_events::on_high_press_handler();
    }
    k if common_key_events::middle_event(k) => {
      app.track_table.selected_index =
        common_key_events::on_middle_press_handler(&app.track_table.tracks);
    }
    k if common_key_events::low_event(k) => {
      app.track_table.selected_index =
        common_key_events::on_low_press_handler(&app.track_table.tracks);
    }
    Key::Enter => {
      let tracks = app.track_table.tracks.clone();
      app.play_songs(tracks, app.track_table.selected_index);
    }
    k if k == app.user_config.keys.next_page => match &app.track_table.context {
      Some(TrackTableContext::MyPlaylists) => next_playlist_page(app),
      Some(TrackTableContext::SavedTracks) => app.get_current_user_saved_tracks_next(),
      _ => {}
    },
    k if k == app.user_config.keys.previous_page => match &app.track_table.context {
      Some(TrackTableContext::MyPlaylists) => previous_playlist_page(app),
      Some(TrackTableContext::SavedTracks) => app.get_current_user_saved_tracks_previous(),
      _ => {}
    },
    Key::Char('s') => handle_save_track_event(app),
    Key::Char('S') => play_random_song(app),
    k if k == app.user_config.keys.jump_to_end => {
      app.track_table.selected_index = app.track_table.tracks.len().saturating_sub(1);
    }
    k if k == app.user_config.keys.jump_to_start => {
      app.track_table.selected_index = 0;
    }
    _ if key == app.user_config.keys.add_item_to_queue => on_queue(app),
    _ => {}
  }
}

fn next_playlist_page(app: &mut App) {
  if let (Some(playlists), Some(selected_index)) = (&app.playlists, app.selected_playlist_index) {
    if let Some(playlist) = playlists.items.get(selected_index) {
      if let Some(continuation) = app
        .playlist_tracks
        .as_ref()
        .and_then(|tracks| tracks.continuation.clone())
      {
        app.dispatch(IoEvent::GetPlaylistTracks(playlist.id.clone(), Some(continuation)));
      }
    }
  }
}

fn previous_playlist_page(app: &mut App) {
  if let (Some(playlists), Some(selected_index)) = (&app.playlists, app.selected_playlist_index) {
    if let Some(playlist) = playlists.items.get(selected_index) {
      app.dispatch(IoEvent::GetPlaylistTracks(playlist.id.clone(), None));
    }
  }
}

fn handle_save_track_event(app: &mut App) {
  if let Some(track) = app.track_table.tracks.get(app.track_table.selected_index) {
    app.dispatch(IoEvent::ToggleSaveTrack(track.video_id.clone()));
  }
}

fn play_random_song(app: &mut App) {
  let tracks = app.track_table.tracks.clone();
  if tracks.is_empty() {
    return;
  }
  let index = thread_rng().gen_range(0..tracks.len());
  app.play_songs(tracks, index);
}

fn on_queue(app: &mut App) {
  if let Some(track) = app.track_table.tracks.get(app.track_table.selected_index) {
    app.dispatch(IoEvent::AddItemToQueue(track.clone()));
  }
}
