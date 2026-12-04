//! Local playback using `mpv` + `yt-dlp`.
//!
//! The player never downloads media: `mpv` invokes `yt-dlp` via its `ytdl_hook`
//! with `--ytdl-format=bestaudio` and streams audio over HTTP range requests.

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::{
  io::{BufRead, BufReader, Write},
  os::unix::net::UnixStream,
  path::PathBuf,
  process::{Child, Command, Stdio},
  time::{Duration, Instant},
};

use crate::ytmusic::models::{RepeatState, Song};

#[derive(Clone, Debug, Default)]
pub struct PlayerState {
  pub position_ms: Option<u32>,
  pub duration_ms: u32,
  pub paused: bool,
  pub volume: u32,
}

pub struct Player {
  socket_path: PathBuf,
  child: Option<Child>,
  writer: Option<UnixStream>,
  reader: Option<BufReader<UnixStream>>,
  request_id: u64,
  pub queue: Vec<Song>,
  pub index: usize,
  pub paused: bool,
  pub volume: u32,
  pub shuffle: bool,
  pub repeat: RepeatState,
  paused_position_ms: u32,
  loading: bool,
  track_finished: bool,
  last_error: Option<String>,
}

impl Player {
  pub fn new() -> Self {
    let socket_path = std::env::temp_dir().join(format!("ytm-mpv-{}.sock", std::process::id()));
    Player {
      socket_path,
      child: None,
      writer: None,
      reader: None,
      request_id: 0,
      queue: Vec::new(),
      index: 0,
      paused: false,
      volume: 100,
      shuffle: false,
      repeat: RepeatState::Off,
      paused_position_ms: 0,
      loading: false,
      track_finished: false,
      last_error: None,
    }
  }

  fn reset_ipc(&mut self) {
    self.writer = None;
    self.reader = None;
    if let Some(mut child) = self.child.take() {
      let _ = child.kill();
      let _ = child.wait();
    }
  }

  fn ensure_mpv(&mut self) -> Result<()> {
    if let Some(child) = &mut self.child {
      if let Ok(Some(_)) = child.try_wait() {
        self.writer = None;
        self.reader = None;
        self.child = None;
      }
    }

    if self.writer.is_some() {
      return Ok(());
    }

    let _ = std::fs::remove_file(&self.socket_path);

    let child = Command::new("mpv")
      .arg("--no-video")
      .arg("--idle=yes")
      .arg("--keep-open=no")
      .arg("--no-terminal")
      .arg("--force-window=no")
      .arg("--prefetch-playlist=no")
      .arg("--ytdl=yes")
      .arg("--ytdl-format=bestaudio")
      .arg("--ytdl-raw-options=no-playlist=")
      .arg(format!("--input-ipc-server={}", self.socket_path.display()))
      .stdin(Stdio::null())
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
      .map_err(|e| {
        anyhow!(
          "failed to start mpv (is it installed and on your PATH?): {}",
          e
        )
      })?;

    self.child = Some(child);

    // Wait for mpv to create the IPC socket.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
      match UnixStream::connect(&self.socket_path) {
        Ok(stream) => {
          let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
          let reader = BufReader::new(stream.try_clone()?);
          self.writer = Some(stream);
          self.reader = Some(reader);
          break;
        }
        Err(_) if Instant::now() < deadline => {
          std::thread::sleep(Duration::from_millis(50));
        }
        Err(e) => {
          return Err(anyhow!(
            "failed to connect to mpv IPC socket {}: {}",
            self.socket_path.display(),
            e
          ));
        }
      }
    }

    let _ = self.command(&[json!("set_property"), json!("volume"), json!(self.volume)]);
    Ok(())
  }

  fn handle_mpv_event(&mut self, value: &Value) {
    let Some(event) = value.get("event").and_then(|v| v.as_str()) else {
      return;
    };

    match event {
      "start-file" => {
        self.loading = true;
        self.track_finished = false;
        self.last_error = None;
      }
      "file-loaded" | "playback-restart" => {
        self.loading = false;
      }
      "end-file" => {
        self.loading = false;
        match value.get("reason").and_then(|v| v.as_str()) {
          Some("eof") => {
            self.track_finished = true;
          }
          Some("error") => {
            let err = value
              .get("file_error")
              .and_then(|v| v.as_str())
              .unwrap_or("loading failed");
            self.paused = true;
            self.last_error = Some(format!("mpv failed to play stream: {}", err));
          }
          _ => {}
        }
      }
      _ => {}
    }
  }

  fn command(&mut self, args: &[Value]) -> Result<Option<Value>> {
    if self.writer.is_none() {
      return Ok(None);
    }

    self.request_id += 1;
    let id = self.request_id;
    let payload = json!({ "command": args, "request_id": id });

    {
      let writer = self.writer.as_mut().unwrap();
      if let Err(e) = writer
        .write_all(format!("{}\n", payload).as_bytes())
        .and_then(|_| writer.flush())
      {
        self.reset_ipc();
        return Err(anyhow!("failed to write to mpv: {}", e));
      }
    }

    let mut line = String::new();
    let deadline = Instant::now() + Duration::from_secs(2);
    // mpv may emit unsolicited events; process them until our response arrives.
    while Instant::now() < deadline {
      line.clear();
      let read_result = match self.reader.as_mut() {
        Some(reader) => reader.read_line(&mut line),
        None => return Ok(None),
      };

      match read_result {
        Ok(0) => {
          self.reset_ipc();
          return Err(anyhow!("mpv closed IPC connection"));
        }
        Ok(_) => {}
        Err(ref e)
          if e.kind() == std::io::ErrorKind::WouldBlock
            || e.kind() == std::io::ErrorKind::TimedOut =>
        {
          break;
        }
        Err(e) => {
          self.reset_ipc();
          return Err(anyhow!("failed to read from mpv: {}", e));
        }
      }

      if line.trim().is_empty() {
        continue;
      }
      if let Ok(value) = serde_json::from_str::<Value>(&line) {
        self.handle_mpv_event(&value);
        if value.get("request_id").and_then(|v| v.as_u64()) == Some(id) {
          if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
            if error != "success" {
              return Err(anyhow!("mpv command failed: {}", error));
            }
          }
          return Ok(value.get("data").cloned());
        }
      }
    }

    Ok(None)
  }

  fn get_property(&mut self, name: &str) -> Option<Value> {
    self
      .command(&[json!("get_property"), json!(name)])
      .ok()
      .flatten()
  }

  pub fn take_error(&mut self) -> Option<String> {
    self.last_error.take()
  }

  pub fn take_track_finished(&mut self) -> bool {
    let finished = self.track_finished;
    self.track_finished = false;
    finished
  }

  pub fn state(&mut self) -> PlayerState {
    let paused = self
      .get_property("pause")
      .and_then(|v| v.as_bool())
      .unwrap_or(self.paused);
    let volume = self
      .get_property("volume")
      .and_then(|v| v.as_f64())
      .map(|v| v.round() as u32)
      .unwrap_or(self.volume);
    let mpv_duration_ms = self
      .get_property("duration")
      .and_then(|v| v.as_f64())
      .filter(|v| *v > 0.0)
      .map(|v| (v * 1000.0).round() as u32);
    if let Some(dur) = mpv_duration_ms {
      if let Some(song) = self.queue.get_mut(self.index) {
        song.duration_ms = dur;
      }
    }
    let duration_ms = mpv_duration_ms
      .unwrap_or_else(|| self.current_song().map(|s| s.duration_ms).unwrap_or(0));

    let mpv_pos_ms = self
      .get_property("time-pos")
      .and_then(|v| v.as_f64())
      .map(|v| (v.max(0.0) * 1000.0) as u32);

    if mpv_pos_ms.is_some() {
      self.loading = false;
    }

    let position_ms = if paused {
      mpv_pos_ms.or(Some(self.paused_position_ms))
    } else {
      mpv_pos_ms
    };

    if let Some(pos) = position_ms {
      self.paused_position_ms = pos;
    }

    self.paused = paused;
    self.volume = volume;

    PlayerState {
      position_ms,
      duration_ms,
      paused,
      volume,
    }
  }

  pub fn current_song(&self) -> Option<&Song> {
    self.queue.get(self.index)
  }

  pub fn play_queue(&mut self, queue: Vec<Song>, index: usize) -> Result<()> {
    self.ensure_mpv()?;
    self.queue = queue;
    self.index = index.min(self.queue.len().saturating_sub(1));
    self.load_current()
  }

  pub fn resume(&mut self) -> Result<()> {
    self.ensure_mpv()?;
    if self.queue.is_empty() {
      return Ok(());
    }
    let idle = self
      .get_property("idle-active")
      .and_then(|v| v.as_bool())
      .unwrap_or(false);
    if idle && !self.loading {
      return self.load_current();
    }
    if self.paused {
      self.command(&[json!("set_property"), json!("pause"), json!(false)])?;
      self.paused = false;
    }
    Ok(())
  }

  pub fn pause(&mut self) -> Result<()> {
    if self.queue.is_empty() {
      return Ok(());
    }
    let position = self
      .get_property("time-pos")
      .and_then(|v| v.as_f64())
      .map(|v| (v.max(0.0) * 1000.0) as u32)
      .unwrap_or(self.paused_position_ms);
    self.command(&[json!("set_property"), json!("pause"), json!(true)])?;
    self.paused = true;
    self.paused_position_ms = position;
    Ok(())
  }

  pub fn seek(&mut self, position_ms: u32) -> Result<()> {
    if self.queue.is_empty() || self.loading || self.writer.is_none() {
      return Ok(());
    }
    let seconds = f64::from(position_ms) / 1000.0;
    self.command(&[json!("seek"), json!(seconds), json!("absolute")])?;
    self.paused_position_ms = position_ms;
    Ok(())
  }

  pub fn set_volume(&mut self, volume: u32) -> Result<()> {
    self.volume = volume.min(100);
    self.command(&[
      json!("set_property"),
      json!("volume"),
      json!(self.volume),
    ])?;
    Ok(())
  }

  pub fn toggle_shuffle(&mut self) -> bool {
    self.shuffle = !self.shuffle;
    self.shuffle
  }

  pub fn cycle_repeat(&mut self) -> RepeatState {
    self.repeat = match self.repeat {
      RepeatState::Off => RepeatState::Context,
      RepeatState::Context => RepeatState::Track,
      RepeatState::Track => RepeatState::Off,
    };
    self.repeat
  }

  pub fn next(&mut self) -> Result<()> {
    if self.queue.is_empty() {
      return Ok(());
    }

    if self.repeat == RepeatState::Track {
      return self.load_current();
    }

    if self.shuffle && self.queue.len() > 1 {
      use rand::Rng;
      let mut next_index = self.index;
      while next_index == self.index {
        next_index = rand::thread_rng().gen_range(0..self.queue.len());
      }
      self.index = next_index;
      return self.load_current();
    }

    if self.index + 1 < self.queue.len() {
      self.index += 1;
      self.load_current()
    } else if self.repeat == RepeatState::Context {
      self.index = 0;
      self.load_current()
    } else {
      self.paused_position_ms = 0;
      self.pause()
    }
  }

  pub fn previous(&mut self) -> Result<()> {
    if self.queue.is_empty() {
      return Ok(());
    }
    if self.index > 0 {
      self.index -= 1;
    } else if self.repeat == RepeatState::Context {
      self.index = self.queue.len() - 1;
    }
    self.load_current()
  }

  pub fn enqueue(&mut self, song: Song) -> Result<()> {
    self.queue.push(song);
    Ok(())
  }

  fn load_current(&mut self) -> Result<()> {
    let song = match self.current_song() {
      Some(song) => song.clone(),
      None => return Ok(()),
    };
    if song.video_id.is_empty() {
      return Err(anyhow!("track '{}' has no video ID", song.name));
    }

    let watch_url = format!("https://www.youtube.com/watch?v={}", song.video_id);
    self.ensure_mpv()?;
    self.paused = false;
    self.paused_position_ms = 0;
    self.loading = true;
    self.track_finished = false;
    self.last_error = None;
    self.command(&[
      json!("loadfile"),
      json!(watch_url),
      json!("replace"),
    ])?;
    let _ = self.command(&[json!("set_property"), json!("pause"), json!(false)]);
    Ok(())
  }
}

impl Drop for Player {
  fn drop(&mut self) {
    let _ = self.command(&[json!("quit")]);
    if let Some(mut child) = self.child.take() {
      let _ = child.kill();
      let _ = child.wait();
    }
    let _ = std::fs::remove_file(&self.socket_path);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn handles_mpv_lifecycle_events() {
    let mut player = Player::new();
    player.handle_mpv_event(&json!({ "event": "start-file" }));
    assert!(player.loading);
    assert!(!player.track_finished);
    assert!(player.last_error.is_none());

    player.handle_mpv_event(&json!({ "event": "playback-restart" }));
    assert!(!player.loading);

    player.handle_mpv_event(&json!({ "event": "end-file", "reason": "eof" }));
    assert!(player.take_track_finished());
    assert!(!player.take_track_finished());

    player.handle_mpv_event(&json!({
      "event": "end-file",
      "reason": "error",
      "file_error": "loading failed"
    }));
    assert!(player.paused);
    assert_eq!(
      player.take_error().as_deref(),
      Some("mpv failed to play stream: loading failed")
    );
    assert!(player.take_error().is_none());
  }

  #[test]
  #[ignore = "requires network, mpv, and yt-dlp"]
  fn live_mpv_loads_duration_and_position() {
    let mut player = Player::new();
    player.volume = 0;
    let song = Song::from_video_id("lYBUbBu4W08".to_string());
    assert_eq!(song.duration_ms, 0);
    player.play_queue(vec![song], 0).expect("play_queue");

    let mut loaded_state = None;
    for _ in 0..40 {
      let state = player.state();
      if let Some(err) = player.take_error() {
        panic!("playback error: {}", err);
      }
      if state.duration_ms > 0 && state.position_ms.is_some() {
        loaded_state = Some(state);
        break;
      }
      std::thread::sleep(Duration::from_millis(500));
    }

    let state = loaded_state.expect("mpv should report duration and position");
    assert!(state.duration_ms > 100_000);
    assert!(!state.paused);
  }
}
