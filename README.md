# YouTube Music TUI

A terminal client for YouTube Music written in Rust.

`ytmusic-tui` is a fork of the now-unmaintained [spotify-tui](https://github.com/Rigellute/spotify-tui).
It replaces the Spotify Web API with the unofficial YouTube Music
`youtubei/v1` endpoints and drives a **local** `mpv` process for playback.

> YouTube Music has no official public API. Authentication is cookie based and
> endpoint shapes may change without notice. Everything that talks to YouTube
> Music lives in `src/ytmusic/`.

## Table of contents

- [Features](#features)
- [Requirements](#requirements)
- [Install](#install)
- [Authentication](#authentication)
- [Configuration](#configuration)
- [Usage](#usage)
- [Keybindings](#keybindings)
- [How playback works](#how-playback-works)
- [Project layout](#project-layout)
- [Credits](#credits)

## Features

- Search songs, albums, artists, and playlists.
- Browse artists (top tracks, albums, related artists), albums, and playlists.
- Library views: Recently Played, Liked Songs, saved albums, and subscribed
  artists.
- Local playback: play/pause, next/previous, seek, volume, shuffle, repeat.
- Like/unlike songs and save/remove albums and playlists.
- Continuation-token pagination, so long lists load on demand.
- CLI subcommands (`playback`, `play`, `list`, `search`) in addition to the TUI.

## Requirements

- A recent Rust toolchain (`cargo`).
- [`mpv`](https://mpv.io/) on your `PATH`.
- [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) on your `PATH`.
- Optional: a browser with a logged-in YouTube Music session (needed for the
  library, likes, and subscriptions).

On Linux (Debian/Ubuntu):

```sh
sudo apt install mpv yt-dlp
```

## Install

From source:

```sh
git clone https://github.com/ytmusic-tui/ytmusic-tui
cd ytmusic-tui
cargo install --path .
```

The binary is named `ytm`.

## Authentication

YouTube Music requires no login for search and browsing. To use the library
(liked songs, saved albums, subscribed artists, history) you need to provide
your browser cookies.

1. Open <https://music.youtube.com> in a browser and sign in.
2. Export the cookie header for `music.youtube.com`. A common way is to open
   the developer tools, go to **Network**, copy a request as `cURL`, and copy
   the value of the `Cookie:` header. Alternatively use a browser extension
   that exports cookies as a header string.
3. Run `ytm` for the first time and paste the cookie string when prompted.

The cookie string must include `SAPISID` (or `__Secure-3PAPISID` /
`__Secure-1PAPISID`) so requests can be signed with `SAPISIDHASH`. All
authentication logic lives in `src/ytmusic/auth.rs`.

If you prefer to stay anonymous, leave the cookie empty. Search and browsing
still work; library pages will return an empty result and write actions will
fail.

Cookies are stored in plain text at
`${HOME}/.config/ytmusic-tui/client.yml`. Treat that file like a password.

## Configuration

The user configuration (keybindings, theme, behavior) is at
`${HOME}/.config/ytmusic-tui/config.yml` and is created on first run.

The client configuration (Cookies, language, region) is at
`${HOME}/.config/ytmusic-tui/client.yml`.

Language and region default to `en` and `US`:

```yaml
cookie: "..."
lang: en
region: US
```

## Usage

Run `ytm` with no arguments to open the TUI. Press `?` to see all keybindings.

A few examples of the CLI:

```sh
ytm --completions zsh                                   # shell completions
ytm play --name "Your Playlist" --playlist --random     # random song from a playlist
ytm play --name "A cool song" --track                   # play the first match
ytm playback --toggle                                   # play/pause
ytm playback --next                                     # next track
ytm playback --like --shuffle                           # like + toggle shuffle
ytm list --liked --limit 50                             # liked songs
ytm search "a song" --tracks --format "%t from %b"      # search
ytm play --uri "https://music.youtube.com/watch?v=..."  # play a URL
```

Supported URL shapes for `ytm play --uri` and the search input:

- `https://music.youtube.com/watch?v=<videoId>`
- `https://youtu.be/<videoId>`
- `https://music.youtube.com/playlist?list=<playlistId>`
- `https://music.youtube.com/browse/<browseId>`
- `https://music.youtube.com/channel/<browseId>`

## Keybindings

The defaults mirror `spotify-tui`. A few highlights:

| Key | Action |
| --- | --- |
| `?` | Help |
| `/` | Search |
| `<Space>` | Play/pause |
| `n` / `p` | Next / previous track |
| `+` / `-` | Volume up / down |
| `>` / `<` | Seek forwards / backwards |
| `s` | Like the selected or playing song |
| `w` | Save album / follow artist / save playlist |
| `D` | Remove from library |
| `a` | Jump to the playing album |
| `A` | Jump to the playing artist |
| `o` | Jump to the playing context |
| `Enter` | Play selection / open album, artist, or playlist |
| `Esc` | Back |

## How playback works

Playback is local and always streams; nothing is written to disk.

1. On play, `yt-dlp -g -f bestaudio <videoId>` resolves a direct audio stream
   URL.
2. The URL is handed to an `mpv` process over its JSON IPC socket.
3. `mpv` consumes the stream with HTTP range requests, so seeking works
   without downloading the whole file.
4. Playback state (position, duration, paused, volume) is read back from `mpv`.
5. The next track is resolved lazily when the queue advances.

Stream URLs expire and are IP bound. If playback stalls after a long pause,
skip to the next track or play again to force a fresh resolution.

There is no remote-control device selection anymore: the TUI and `mpv` run on
the same machine.

## Project layout

```
src/
  main.rs          # argument parsing, terminal loop, wiring
  config.rs        # cookie / language / region config
  user_config.rs   # keybindings, theme, behavior
  app.rs           # UI state
  network.rs       # IoEvent dispatch -> YT Music client + player
  ytmusic/
    mod.rs         # YtMusicClient (search, browse, library, next)
    auth.rs        # cookie parsing and SAPISIDHASH signing
    models.rs      # Song, Album, Artist, Playlist, ContinuationPage, ...
  player/
    mod.rs         # mpv IPC + yt-dlp `-g` stream resolution
  ui/              # rendering
  handlers/        # key handlers
  cli/             # CLI subcommands
```

## Credits

- Originally based on [spotify-tui](https://github.com/Rigellute/spotify-tui)
  by Alexander Keliris and contributors.
- Uses [mpv](https://mpv.io/) and [yt-dlp](https://github.com/yt-dlp/yt-dlp)
  for playback.
