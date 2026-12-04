use super::common_key_events;
use crate::app::{ActiveBlock, App, ArtistBlock, TrackTableContext};
use crate::event::Key;
use crate::network::IoEvent;

fn handle_down_press_on_selected_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_selected_block {
      ArtistBlock::TopTracks => {
        let next_index = common_key_events::on_down_press_handler(
          &artist.top_tracks,
          Some(artist.selected_top_track_index),
        );
        artist.selected_top_track_index = next_index;
      }
      ArtistBlock::Albums => {
        let next_index = common_key_events::on_down_press_handler(
          &artist.albums.items,
          Some(artist.selected_album_index),
        );
        artist.selected_album_index = next_index;
      }
      ArtistBlock::RelatedArtists => {
        let next_index = common_key_events::on_down_press_handler(
          &artist.related_artists,
          Some(artist.selected_related_artist_index),
        );
        artist.selected_related_artist_index = next_index;
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_down_press_on_hovered_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_hovered_block {
      ArtistBlock::TopTracks => {
        artist.artist_hovered_block = ArtistBlock::Albums;
      }
      ArtistBlock::Albums => {
        artist.artist_hovered_block = ArtistBlock::RelatedArtists;
      }
      ArtistBlock::RelatedArtists => {
        artist.artist_hovered_block = ArtistBlock::TopTracks;
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_up_press_on_selected_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_selected_block {
      ArtistBlock::TopTracks => {
        let next_index = common_key_events::on_up_press_handler(
          &artist.top_tracks,
          Some(artist.selected_top_track_index),
        );
        artist.selected_top_track_index = next_index;
      }
      ArtistBlock::Albums => {
        let next_index = common_key_events::on_up_press_handler(
          &artist.albums.items,
          Some(artist.selected_album_index),
        );
        artist.selected_album_index = next_index;
      }
      ArtistBlock::RelatedArtists => {
        let next_index = common_key_events::on_up_press_handler(
          &artist.related_artists,
          Some(artist.selected_related_artist_index),
        );
        artist.selected_related_artist_index = next_index;
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_up_press_on_hovered_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_hovered_block {
      ArtistBlock::TopTracks => {
        artist.artist_hovered_block = ArtistBlock::RelatedArtists;
      }
      ArtistBlock::Albums => {
        artist.artist_hovered_block = ArtistBlock::TopTracks;
      }
      ArtistBlock::RelatedArtists => {
        artist.artist_hovered_block = ArtistBlock::Albums;
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_high_press_on_selected_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_selected_block {
      ArtistBlock::TopTracks => {
        artist.selected_top_track_index = common_key_events::on_high_press_handler();
      }
      ArtistBlock::Albums => {
        artist.selected_album_index = common_key_events::on_high_press_handler();
      }
      ArtistBlock::RelatedArtists => {
        artist.selected_related_artist_index = common_key_events::on_high_press_handler();
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_middle_press_on_selected_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_selected_block {
      ArtistBlock::TopTracks => {
        artist.selected_top_track_index =
          common_key_events::on_middle_press_handler(&artist.top_tracks);
      }
      ArtistBlock::Albums => {
        artist.selected_album_index =
          common_key_events::on_middle_press_handler(&artist.albums.items);
      }
      ArtistBlock::RelatedArtists => {
        artist.selected_related_artist_index =
          common_key_events::on_middle_press_handler(&artist.related_artists);
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_low_press_on_selected_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_selected_block {
      ArtistBlock::TopTracks => {
        artist.selected_top_track_index =
          common_key_events::on_low_press_handler(&artist.top_tracks);
      }
      ArtistBlock::Albums => {
        artist.selected_album_index = common_key_events::on_low_press_handler(&artist.albums.items);
      }
      ArtistBlock::RelatedArtists => {
        artist.selected_related_artist_index =
          common_key_events::on_low_press_handler(&artist.related_artists);
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_enter_event_on_selected_block(app: &mut App) {
  if let Some(artist) = &app.artist.clone() {
    match artist.artist_selected_block {
      ArtistBlock::TopTracks => {
        let selected_index = artist.selected_top_track_index;
        app.play_songs(artist.top_tracks.clone(), selected_index);
      }
      ArtistBlock::Albums => {
        if let Some(selected_album) = artist
          .albums
          .items
          .get(artist.selected_album_index)
          .cloned()
        {
          app.track_table.context = Some(TrackTableContext::AlbumSearch);
          app.dispatch(IoEvent::GetAlbumTracks(Box::new(selected_album)));
        }
      }
      ArtistBlock::RelatedArtists => {
        let selected_index = artist.selected_related_artist_index;
        if let Some(related) = artist.related_artists.get(selected_index) {
          app.get_artist(related.id.clone(), related.name.clone());
        }
      }
      ArtistBlock::Empty => {}
    }
  }
}

fn handle_enter_event_on_hovered_block(app: &mut App) {
  if let Some(artist) = &mut app.artist {
    match artist.artist_hovered_block {
      ArtistBlock::TopTracks => artist.artist_selected_block = ArtistBlock::TopTracks,
      ArtistBlock::Albums => artist.artist_selected_block = ArtistBlock::Albums,
      ArtistBlock::RelatedArtists => artist.artist_selected_block = ArtistBlock::RelatedArtists,
      ArtistBlock::Empty => {}
    }
  }
}

pub fn handler(key: Key, app: &mut App) {
  let selected_block = match &app.artist {
    Some(artist) => artist.artist_selected_block.clone(),
    None => return,
  };

  match key {
    Key::Esc => {
      if let Some(artist) = &mut app.artist {
        artist.artist_selected_block = ArtistBlock::Empty;
      }
    }
    k if common_key_events::down_event(k) => {
      if selected_block != ArtistBlock::Empty {
        handle_down_press_on_selected_block(app);
      } else {
        handle_down_press_on_hovered_block(app);
      }
    }
    k if common_key_events::up_event(k) => {
      if selected_block != ArtistBlock::Empty {
        handle_up_press_on_selected_block(app);
      } else {
        handle_up_press_on_hovered_block(app);
      }
    }
    k if common_key_events::left_event(k) => {
      let hovered = match &mut app.artist {
        Some(artist) => {
          artist.artist_selected_block = ArtistBlock::Empty;
          artist.artist_hovered_block.clone()
        }
        None => return,
      };
      match hovered {
        ArtistBlock::TopTracks => common_key_events::handle_left_event(app),
        ArtistBlock::Albums => {
          if let Some(artist) = &mut app.artist {
            artist.artist_hovered_block = ArtistBlock::TopTracks;
          }
        }
        ArtistBlock::RelatedArtists => {
          if let Some(artist) = &mut app.artist {
            artist.artist_hovered_block = ArtistBlock::Albums;
          }
        }
        ArtistBlock::Empty => {}
      }
    }
    k if common_key_events::right_event(k) => {
      if let Some(artist) = &mut app.artist {
        artist.artist_selected_block = ArtistBlock::Empty;
      }
      handle_down_press_on_hovered_block(app);
    }
    k if common_key_events::high_event(k) => {
      if selected_block != ArtistBlock::Empty {
        handle_high_press_on_selected_block(app);
      }
    }
    k if common_key_events::middle_event(k) => {
      if selected_block != ArtistBlock::Empty {
        handle_middle_press_on_selected_block(app);
      }
    }
    k if common_key_events::low_event(k) => {
      if selected_block != ArtistBlock::Empty {
        handle_low_press_on_selected_block(app);
      }
    }
    Key::Enter => {
      if selected_block != ArtistBlock::Empty {
        handle_enter_event_on_selected_block(app);
      } else {
        handle_enter_event_on_hovered_block(app);
      }
    }
    Key::Char('w') => match selected_block {
      ArtistBlock::Albums => app.current_user_saved_album_add(ActiveBlock::ArtistBlock),
      ArtistBlock::RelatedArtists => app.user_follow_artists(ActiveBlock::ArtistBlock),
      _ => (),
    },
    Key::Char('D') => match selected_block {
      ArtistBlock::Albums => app.current_user_saved_album_delete(ActiveBlock::ArtistBlock),
      ArtistBlock::RelatedArtists => app.user_unfollow_artists(ActiveBlock::ArtistBlock),
      _ => (),
    },
    _ if key == app.user_config.keys.add_item_to_queue => {
      if let ArtistBlock::TopTracks = selected_block {
        let track = app.artist.as_ref().and_then(|artist| {
          artist
            .top_tracks
            .get(artist.selected_top_track_index)
            .cloned()
        });
        if let Some(track) = track {
          app.dispatch(IoEvent::AddItemToQueue(track));
        }
      }
    }
    _ => {}
  };
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn on_esc() {
    let mut app = App::default();

    handler(Key::Esc, &mut app);

    let current_route = app.get_current_route();
    assert_eq!(current_route.active_block, ActiveBlock::Empty);
  }
}
