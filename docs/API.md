# API reference

Tsukimi is a desktop anime player. The window is a web page in the system's webview, and it talks to the Rust core
through **Tauri commands** (its internal API). Video plays through a **local streaming server** on `127.0.0.1`.
Sources come from a **remote provider registry** whose modules run in an embedded JavaScript runtime. This page
documents those three, then the **command line**, **data files**, **services Tsukimi calls** and the **update check**:
what each does, how and why. The design behind them is in [ARCHITECTURE.md](ARCHITECTURE.md).

| Interface | Where |
|---|---|
| [Tauri commands](#tauri-commands) | `app/src/main.rs` → `crates/tsukimi-core/src/lib.rs` |
| [Streaming server](#streaming-server) | `crates/tsukimi-core/src/stream.rs` |
| [Provider registry](#provider-registry) | `crates/tsukimi-core/src/registry.rs`, `providers.rs`, `js.rs` |
| [Command line](#command-line) and [environment variables](#environment-variables) | `app/src/main.rs`, `app/src/install.rs` |
| [Data folder](#data-folder) | `crates/tsukimi-core/src/lib.rs`, `store.rs`, `downloads.rs` |
| [Update check and release files](#update-check) | `crates/tsukimi-core/src/updater.rs`, `.github/workflows/release.yml` |

---

## Tauri commands

The window calls these with `invoke(name, args)`. Arguments are JSON with camelCase names; failures reject with a
readable message. Long work never blocks the window: the commands are async or run on the core's runtime.

### Start-up, updates and settings

| Command | Arguments | Returns / does |
|---|---|---|
| `boot` | none | Version, the streaming server's address, settings and provider list, everything the first screen needs |
| `update_status`, `check_updates` | none | The last update check / a new one: current and latest version, notes, whether an update can install |
| `install_update` | none | Downloads, verifies and starts the update (see [Update check](#update-check)) |
| `get_settings`, `set_settings` | `settings` | Read / replace the settings (the stored, normalised copy is returned) |
| `providers`, `refresh_providers` | none | Loaded providers and their state / reload them from the registry |
| `video_decode` | none | Which hardware decodes video here (WebView2 → D3D11 on NVIDIA, AMD or Intel; GStreamer VA-API on Linux, with a warning when its plugin is missing; VideoToolbox on macOS) |

### Browsing and playing

| Command | Arguments | Returns / does |
|---|---|---|
| `home` | none | Trending, popular and seasonal shows (AniList) |
| `search` | `query`, `page?` | AniList search results |
| `details` | `id` (AniList id) | Show details: titles, cover, banner, episodes, genres, relations |
| `probe` | `id` | Asks every provider in parallel for the show, checks a stream actually plays, and ranks the working ones |
| `episodes` | `id`, `provider` | That provider's episode list |
| `streams` | `id`, `provider`, `episode`, `refresh?` | Playable sources as local streaming-server URLs (HLS or file) with subtitles; `refresh` skips the cache |
| `prefetch_next` | `id`, `provider`, `episode` | Warms up the next episode near the end of this one |
| `track_playback` | `id`, `provider`, `episode`, `url`, `subtitles`, `title`, `cover` | Tells the core what is playing, so download-ahead follows the playhead |
| `local_source` | `id`, `episode` | A downloaded copy of the episode, if any |
| `skip_times` | `malId`, `episode`, `duration` | Opening and ending times (AniSkip) for auto-skip |

### Library, progress and downloads

| Command | Arguments | Returns / does |
|---|---|---|
| `library`, `library_add`, `library_remove` | `id`, `title`, `cover?` | Your saved shows |
| `save_progress`, `continue_watching` | `progress` (show, episode, position, duration…) | Watch position per episode / the recently watched list |
| `download` | `id`, `provider`, `episodes`, `title`, `cover?`, `pinned` | Queues episodes; `pinned` = a saved download kept until deleted, otherwise a pre-download that expires with the cache |
| `downloads` | none | The queue with progress |
| `pin_download`, `resume_download`, `delete_download`, `stop_downloads` | `key`, `pinned` | Manage downloads |
| `cache_stats`, `clear_cache`, `sweep_cache` | `images` | Cache size / clear it (saved downloads are never touched) / run the clean-up now |

## Streaming server

Started on a free port of `127.0.0.1` at launch. Every URL has the form

```text
http://127.0.0.1:<port>/s/<token>/<kind>/<resource>[.m3u8|.vtt]
```

`<token>` is 24 random hex characters made at each start (a wrong one gets `403`), so other programs and web pages
can't use the server. `<resource>` is URL-safe base64 of a JSON object `{url, referer?, origin?, ua?, cookie?,
scrape}`: the upstream address and the headers the provider needs. Why a local proxy: the webview can't send
custom `Referer`/`Origin` headers to video hosts, and a disk cache makes seeking and replays instant.

| Kind | What it serves |
|---|---|
| `hls` | A playlist, fetched with the provider's headers and rewritten so every child playlist, key, init map and segment points back through this server. Opening a media playlist starts downloading the rest of the episode ahead of the playhead (setting) |
| `seg` | Segments and keys: from disk, or downloaded once (simultaneous requests share one download) and cached under `segments/xx/<sha>`. The player's `?j=&i=` query tells the background job where the playhead is |
| `file` | Progressive files (MP4): downloaded to disk in order; ranges inside the downloaded part come from disk while the download continues, far seeks go to the upstream |
| `sub` | Subtitles converted to WebVTT |
| `img` | Covers and banners with a lasting disk cache |
| `dl`, `dls` | Downloaded episodes: `/dl/<key>.m3u8` re-serves the playlist saved when the download started, `/dls/<key>.<i>.vtt` its subtitles |

- Only public `http(s)` addresses are fetched: a resource pointing at `localhost` or a private address gets `400`
  (checked again at connect time, so a name resolving to a local address is refused too).
- `OPTIONS` answers CORS pre-flights, because hls.js fetches with `fetch`.
- Upstream failures answer `502` with the reason.

## Provider registry

Sources are found by **provider modules**: small JavaScript files listed in a registry, by default
`https://raw.githubusercontent.com/serifpersia/dango-providers/main/registry.json` (Settings can point elsewhere with
`registry_url`).

Only entries with `kind: "anime"` are loaded. Each has `id`, `label`, `version`, the module file and its **SHA-256**, and optionally `embed_base`,
`minDango` (oldest compatible app version, compared with Tsukimi's, which is why versions continue from dango's 4.x), `mature`, `kind`, `sub`, `tier`, `modes` (sub/dub), `auth`,
`enabled_by_default` and a `proxy` rule (hosts and suffixes it covers, `referer`/`origin` to send, mirrors,
Cloudflare cookie use).

- The registry may be at most 2 MiB and a module at most 4 MiB. A module whose hash doesn't match is refused. The
  last good copies are kept on disk, so Tsukimi starts offline and survives a broken registry.
- Every provider runs in **its own QuickJS runtime** (isolated globals, parallel work). Network, timers, caching,
  crypto and URL parsing are done in Rust and handed to the module through a `__host` object, on which a prelude
  builds the Node-like `ctx` API the modules expect. Modules get no file or process access, and their requests
  follow the same public-addresses-only rule as above.

## Command line

```text
tsukimi [--version] [--here] [--install-dir <folder>] [--uninstall [--delete-data]]
```

| Option | Effect |
|---|---|
| `--version` | Print the version and quit |
| `--here` | Linux/macOS: run where it is, without installing |
| `--install-dir <folder>` | Linux: install into this folder without asking |
| `--uninstall [--delete-data]` | Linux: remove the program, and with `--delete-data` its data too |
| `--after-update` | Internal: passed after an update swapped the program in |
| `--watch-exit <pid>` | Internal: a tiny hidden copy that records an abnormal exit of the app in `crash.log` |

## Environment variables

| Variable | Effect |
|---|---|
| `TSUKIMI_DATA_DIR` | Keep all data in this folder (portable use, tests) |
| `TSUKIMI_LIVE=1`, `TSUKIMI_ONLY` | Tests only: run against real provider modules, optionally just one |

## Data folder

`data/` in the folder Tsukimi lives in: the install folder (next to the program; on macOS next to `Tsukimi.app`), never
the system's app-data folders.

| Path | Contents |
|---|---|
| `tsukimi.db` | SQLite: `library` (saved shows), `progress` (position per episode), `downloads` (the queue, with each episode's stream and headers as they were when it started, so it still plays after the provider's signed links expire), `settings` (one JSON document) and `kv` (a cache with expiry for AniList and provider answers) |
| `tsukimi.log`, `crash.log` | Logs (`crash.log` also gets panics) |
| `webview/` | The webview's own data (Windows and Linux) |
| provider modules | The last good registry and modules |
| `cache/` (`segments/`, `files/`, `images/`) | The stream cache, trimmed by age and size (settings `cache_max_age_hours`, `cache_limit_mb`) |
| `downloads/` | Saved episodes: never touched by the clean-up or Clear cache, only deleted by you |

Settings: `mode` (sub/dub), `show_mature`, `disabled_providers`, `preferred_provider`, `cache_limit_mb`,
`cache_max_age_hours`, `download_ahead`, `download_concurrency`, `prefetch_next_episode`, `predownload_episodes`,
`autoplay_next`, `auto_skip_intro`, `registry_url`, `cf_clearance` / `cf_user_agent` (for providers behind
Cloudflare) and `check_updates`.

## Services Tsukimi calls

| Service | Why |
|---|---|
| `graphql.anilist.co` | Show metadata, search, home lists (rate limited, merged and cached) |
| `api.aniskip.com` | Opening and ending times |
| `raw.githubusercontent.com` (the registry) | Provider modules |
| Provider sites | What the modules ask for: episode lists and streams |
| `api.github.com` | The update check |

## Update check

20 s after start and every 6 hours (Settings → Updates), or with **Check for updates**: `GET
https://api.github.com/repos/Akulav/local-anime/releases/latest` (the repository's earlier name, which GitHub
redirects to `Akulav/tsukimi`), the tag compared as SemVer after dropping `v`. The download must match its line in
`SHA256SUMS.txt`; if the download or the checksum fails, nothing changes. A copy built from source is never replaced.

- **Windows:** `Tsukimi-setup.exe` runs on this install's folder with `/SILENT`; Tsukimi exits and the setup replaces
  the program (library, settings and downloads stay) and starts it again.
- **Linux / macOS:** the program is swapped in (the old one kept as `.old` until the next start) and started again; on
  macOS inside `Tsukimi.app`, which is re-signed ad hoc and reopened.

### Release files

Their names are API: installed copies look for them. They never change.

| File | System |
|---|---|
| `Tsukimi-setup.exe` | Windows x64: Inno Setup, installs and updates |
| `tsukimi-linux-x64` | Linux x64: the program, installs itself |
| `tsukimi-macos-arm64` | macOS on Apple silicon |
| `SHA256SUMS.txt` | SHA-256 of all three and of the source archives (`tsukimi-X.Y.Z.zip`, `.tar.gz`) |
