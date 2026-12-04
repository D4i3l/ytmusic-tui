use super::common_key_events;
use crate::{
  app::{AlbumTableContext, App},
  event::Key,
  network::IoEvent,
};

pub fn handler(key: Key, app: &mut App) {
  match key {
    k if common_key_events::left_event(k) => common_key_events::handle_left_event(app),
    k if common_key_events::down_event(k) => handle_down_event(app),
    k if common_key_events::up_event(k) => handle_up_event(app),
    k if common_key_events::high_event(k) => handle_high_event(app),
    k if common_key_events::middle_event(k) => handle_middle_event(app),
    k if common_key_events::low_event(k) => handle_low_event(app),
    Key::Char('s') => handle_save_event(app),
    Key::Char('w') => handle_save_album_event(app),
    Key::Enter => handle_enter_event(app),
    _ if key == app.user_config.keys.add_item_to_queue => handle_queue_event(app),
    _ => {}
  };
}

fn handle_down_event(app: &mut App) {
  match app.album_table_context {
    AlbumTableContext::Full => {
      if let Some(selected_album) = &app.selected_album_full {
        let next_index = common_key_events::on_down_press_handler(
          &selected_album.album.tracks.items,
          Some(app.saved_album_tracks_index),
        );
        app.saved_album_tracks_index = next_index;
      };
    }
    AlbumTableContext::Simplified => {
      if let Some(selected_album_simplified) = &mut app.selected_album_simplified {
        let next_index = common_key_events::on_down_press_handler(
          &selected_album_simplified.tracks.items,
          Some(selected_album_simplified.selected_index),
        );
        selected_album_simplified.selected_index = next_index;
      }
    }
  }
}

fn handle_up_event(app: &mut App) {
  match app.album_table_context {
    AlbumTableContext::Full => {
      if let Some(selected_album) = &app.selected_album_full {
        let next_index = common_key_events::on_up_press_handler(
          &selected_album.album.tracks.items,
          Some(app.saved_album_tracks_index),
        );
        app.saved_album_tracks_index = next_index;
      };
    }
    AlbumTableContext::Simplified => {
      if let Some(selected_album_simplified) = &mut app.selected_album_simplified {
        let next_index = common_key_events::on_up_press_handler(
          &selected_album_simplified.tracks.items,
          Some(selected_album_simplified.selected_index),
        );
        selected_album_simplified.selected_index = next_index;
      }
    }
  }
}

fn handle_high_event(app: &mut App) {
  match app.album_table_context {
    AlbumTableContext::Full => {
      app.saved_album_tracks_index = common_key_events::on_high_press_handler();
    }
    AlbumTableContext::Simplified => {
      if let Some(selected_album_simplified) = &mut app.selected_album_simplified {
        selected_album_simplified.selected_index = common_key_events::on_high_press_handler();
      }
    }
  }
}

fn handle_middle_event(app: &mut App) {
  match app.album_table_context {
    AlbumTableContext::Full => {
      if let Some(selected_album) = &app.selected_album_full {
        app.saved_album_tracks_index =
          common_key_events::on_middle_press_handler(&selected_album.album.tracks.items);
      };
    }
    AlbumTableContext::Simplified => {
      if let Some(selected_album_simplified) = &mut app.selected_album_simplified {
        selected_album_simplified.selected_index =
          common_key_events::on_middle_press_handler(&selected_album_simplified.tracks.items);
      }
    }
  }
}

fn handle_low_event(app: &mut App) {
  match app.album_table_context {
    AlbumTableContext::Full => {
      if let Some(selected_album) = &app.selected_album_full {
        app.saved_album_tracks_index =
          common_key_events::on_low_press_handler(&selected_album.album.tracks.items);
      };
    }
    AlbumTableContext::Simplified => {
      if let Some(selected_album_simplified) = &mut app.selected_album_simplified {
        selected_album_simplified.selected_index =
          common_key_events::on_low_press_handler(&selected_album_simplified.tracks.items);
      }
    }
  }
}

fn handle_enter_event(app: &mut App) {
  match app.album_table_context {
    AlbumTableContext::Full => {
      if let Some(selected_album) = app.selected_album_full.clone() {
        app.play_songs(
          selected_album.album.tracks.items.clone(),
          app.saved_album_tracks_index,
        );
      };
    }
    AlbumTableContext::Simplified => {
      if let Some(selected_album_simplified) = app.selected_album_simplified.clone() {
        app.play_songs(
          selected_album_simplified.tracks.items.clone(),
          selected_album_simplified.selected_index,
        );
      };
    }
  }
}

fn selected_track(app: &App) -> Option<crate::ytmusic::models::Song> {
  match app.album_table_context {
    AlbumTableContext::Full => app.selected_album_full.as_ref().and_then(|album| {
      album
        .album
        .tracks
        .items
        .get(app.saved_album_tracks_index)
        .cloned()
    }),
    AlbumTableContext::Simplified => app.selected_album_simplified.as_ref().and_then(|album| {
      album.tracks.items.get(album.selected_index).cloned()
    }),
  }
}

fn handle_save_event(app: &mut App) {
  if let Some(track) = selected_track(app) {
    app.dispatch(IoEvent::ToggleSaveTrack(track.video_id));
  }
}

fn handle_queue_event(app: &mut App) {
  if let Some(track) = selected_track(app) {
    app.dispatch(IoEvent::AddItemToQueue(track));
  }
}

fn handle_save_album_event(app: &mut App) {
  match app.album_table_context {
    AlbumTableContext::Full => {
      if let Some(selected_album) = app.selected_album_full.clone() {
        app.dispatch(IoEvent::CurrentUserSavedAlbumAdd(selected_album.album.id));
      };
    }
    AlbumTableContext::Simplified => {
      if let Some(selected_album_simplified) = app.selected_album_simplified.clone() {
        app.dispatch(IoEvent::CurrentUserSavedAlbumAdd(
          selected_album_simplified.album.id,
        ));
      };
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::app::ActiveBlock;

  #[test]
  fn on_left_press() {
    let mut app = App::default();
    app.set_current_route_state(
      Some(ActiveBlock::AlbumTracks),
      Some(ActiveBlock::AlbumTracks),
    );

    handler(Key::Left, &mut app);
    let current_route = app.get_current_route();
    assert_eq!(current_route.active_block, ActiveBlock::Empty);
    assert_eq!(current_route.hovered_block, ActiveBlock::Library);
  }
}
