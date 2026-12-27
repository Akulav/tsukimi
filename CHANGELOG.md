# Changelog

All notable changes to Tsukimi (formerly dango). The format follows [Keep a Changelog](https://keepachangelog.com/),
versions follow [Semantic Versioning](https://semver.org/). Note changes under **[Unreleased]** as you go;
`scripts\bump-version.ps1 [patch|minor|major|x.y.z]` turns that section into the new version; pushing the tag `vX.Y.Z`
publishes the release ([docs/RELEASING.md](docs/RELEASING.md)).

## [Unreleased]

## [4.6.1] - 2026-12-27

### Changed

- Releases have one file per system. The second copies under the names from before 4.6.0 are gone: Tsukimi older than 4.6.0 can't update itself any more, download the current file once.
- `LICENSE` is now word for word the one of every Akulav app. serifpersia's original MIT notice for dango moved to `NOTICE`, which the setup installs too.

## [4.6.0] - 2026-12-22

### Changed

- Release files are named the same way in every Akulav project: `tsukimi-X.Y.Z-windows-x64-setup.exe`, `tsukimi-X.Y.Z-linux-x64` and `tsukimi-X.Y.Z-SHA256SUMS.txt`. The app looks for these names from now on. This release also carries the old names, so installed copies update to it as usual.
- The update check and the links in the app use the repository's current address, `Akulav/tsukimi`, instead of its earlier name.

### Removed

- macOS builds: releases are for Windows and Linux only. Installed macOS copies keep working but get no more updates.

## [4.5.2] - 2026-12-21

### Added

- [docs/API.md](docs/API.md): the full API reference (window commands, local streaming server, provider registry, data folder, update check).
- [docs/RELEASING.md](docs/RELEASING.md): versions, the changelog and how a tag becomes a release with checksums.

### Changed

- Releases follow the convention shared by every Akulav app ([docs/RELEASING.md](docs/RELEASING.md)): pushing a `vX.Y.Z` tag publishes the release (a push to `main` only runs the checks), and `SHA256SUMS.txt` now also lists the SHA-256 of the source archives. The workflows are `ci.yml` (checks and builds) and `release.yml`. The release file names are unchanged, so installed copies keep updating.
- `scripts/release.ps1` pushes `main`, then tags `vX.Y.Z` and pushes the tag.
- Links point at the repository's current name, `Akulav/tsukimi`.

## [4.5.1] - 2026-11-30

### Fixed
- The search box shows only on Home and Search: on the other pages it sat over their own header. `/` (or Ctrl+K)
  elsewhere opens Search.

## [4.5.0] - 2026-11-29

### Security
- **A provider that never yields can no longer freeze the app.** Provider modules are untrusted code, and all of them
  run on one engine thread: a module stuck in an endless loop (or a catastrophic regex) used to stop every provider for
  good, since even its timeout needs that thread. A watchdog now interrupts a script that runs for 15 seconds without
  yielding; the call fails at its timeout and everything else carries on.
- **A registry on the web can only load modules from the web.** Module addresses pointing at this computer (`file://`
  or a plain path) are refused unless the registry itself is a local file, so a hostile registry can't run a local file
  as a provider (its SHA-256, being the registry's own, proved nothing).
- Registry files above 2 MB and modules above 4 MB are refused instead of downloaded in full.

### Changed
- The provider registry is fetched with its ETag: an unchanged registry costs a "304 Not Modified" instead of a
  download at every start (modules were already cached by hash).
- **New colours, shared with Akulav's other apps:** blue-grey layers, a blue accent, 16 px panels and 10 px controls.

### Added
- **Settings → Playback → Video decoding** shows how video is decoded on this computer: the GPU and its decode engine
  (NVDEC, AMD VCN/AMF, Intel Quick Sync, Apple's media engine) and the path the system's web engine uses (D3D11 on
  Windows, VA-API on Linux, VideoToolbox on macOS), with a hint when it falls back to the CPU (for example the missing
  GStreamer VA-API plugin on Linux).

## [4.4.0] - 2026-11-21

### Changed
- **Centred pages that fit the window:** Search, Library, Downloads, Settings and About sit in a centred column that
  grows with the window instead of hugging the left edge.
- **Settings in tabs** (Playback, Downloads & cache, Providers, Updates), so each fits on one screen; the last tab you
  opened is remembered while the app runs.

## [4.3.0] - 2026-11-21

### Changed
- **New look:** Windows 11's dark style, like Akulav's other desktop apps: a flat #202020 window and side rail,
  #2b2b2b layers with hairline borders, the Windows accent blue (black text on the Play button), 8 px corners and
  Segoe UI. The poster and hero art keep their soft fades so titles stay readable.

### Removed
- Moving data from versions before 4.2 (the OS's per-user folders) and from dango into the install folder, and
  renaming `dango.db`. Update to 4.2.1 first if you still have that data.
- Unused code: the "remove from Continue watching" command nothing called, and the settings revision field.

## [4.2.1] - 2026-11-20

### Security
- Provider modules (remote JavaScript from the registry) can no longer reach this computer or the home network:
  requests to `localhost`, private, link-local, carrier-grade NAT and unique-local IPv6 addresses are refused, and so
  are redirects to them and names that resolve to them. The stream proxy uses the same rule (it now also blocks
  unique-local / link-local IPv6 and CGNAT addresses).

### Changed
- Docs: a new `docs/ARCHITECTURE.md`, linked from the README.

## [4.2.0] - 2026-11-12

### Changed
- **Everything lives in the folder you install Tsukimi to**: your library, settings, logs, stream cache, downloaded
  episodes and the window's own browser data go to `data/` next to the program, never to `%APPDATA%`,
  `~/.local/share` or `~/.cache`. Install on `D:\` and your downloads go to `D:\` too. Data from 4.1 and older (and
  from dango) is moved in on the first start, also when the install folder is on another drive.
- Linux and macOS: the first start asks where to install with the system's folder picker (default
  `~/.local/share/tsukimi` or `~/Applications/Tsukimi`; `--install-dir <folder>` skips the question). The folder is
  remembered, so a newer download updates that copy. An existing install is picked up automatically; on macOS
  `~/Applications/Tsukimi.app` moves into `~/Applications/Tsukimi/`.
- Windows: the setup notes that everything is stored in the chosen folder, and the uninstaller offers to delete
  `data\` (default: keep).
- The license is now the Akulav Source-Available License, like the other Akulav apps. serifpersia's original MIT
  notice for dango is kept in `LICENSE`.
- New README in the same style as the other Akulav apps.

## [4.1.3] - 2026-11-09

### Fixed
- **The window still vanished at random** while searching, browsing or watching (nothing in the logs, no
  `crash.log`): the JavaScript engines that run the providers corrupted the process heap (STATUS_HEAP_CORRUPTION)
  when their work hopped between threads. Reproduced in about 2–3 minutes of busy searching (`examples/stress_app`).
  Every provider engine now runs on one dedicated thread, while network transfers stay on the normal thread pool.
  A provider call that the app stops waiting for keeps running to the end instead of being cut off halfway.

### Added
- Windows: when Tsukimi ends abnormally, its exit code and what it means are written to `crash.log` and
  `tsukimi.log` by a small hidden watcher process, so crashes that skip every in-process handler (heap corruption,
  `abort`, stack overflow) leave a trace even when Windows Error Reporting is turned off.

## [4.1.2] - 2026-11-08

### Changed
- **Exactly three programs per release, one per system, each both installs and updates:** `Tsukimi-setup.exe`,
  `tsukimi-linux-x64` and `tsukimi-macos-arm64` (plus `SHA256SUMS.txt`). The macOS disk image is gone: the macOS
  program installs itself as `~/Applications/Tsukimi.app` on its first start (icon, Info.plist, ad-hoc signature),
  like the Linux one does; `--here` runs it in place, `--uninstall [--delete-data]` removes it.

## [4.1.1] - 2026-11-07

### Fixed
- **Crash while searching** (the window just vanished, nothing in the logs): two source checks running on the same
  provider at once corrupted its JavaScript engine's memory (STATUS_HEAP_CORRUPTION). Typing a search checks the top
  results in parallel, so some searches (e.g. "sword") crashed Tsukimi within seconds. Calls to one provider now run
  one after another, and providers load one at a time.
- A provider recursing very deeply could overflow the real thread stack and end the app silently; the engine's own
  stack limit now sits below the thread's, so it fails that one call with an error instead.
- CI on macOS: two tests stopped their runtime while provider modules were still loading in the background.

## [4.1.0] - 2026-11-07

### Changed
- **dango is now Tsukimi** ("moon-viewing"): new name, icon and colours. Installing Tsukimi over dango removes dango's
  program and shortcuts, and Tsukimi moves dango's library, watch progress, settings and downloads over on its first
  start. The credits stay: made by Akulav, inspired by dango by serifpersia; anime sources from the dango provider
  registry.
- **One file per system, the same file installs and updates.** Windows: `Tsukimi-setup.exe`, a proper setup wizard
  (Inno Setup: per user, no admin rights, Start menu and optional desktop shortcut, uninstaller in Settings → Apps that
  asks before deleting your library and downloads). Linux: `tsukimi-linux-x64`, a single program that installs itself
  with an app-menu entry on its first start. macOS (Apple Silicon): `Tsukimi-macos-arm64.dmg`, new. The portable exe,
  AppImage, .deb and tarball are gone.
- Downloads are permanent: a finished download moves out of the cache into its own downloads folder, which cache
  cleanup, the size limit and "Clear everything" never touch. Only deleting it (Downloads page) removes it. Deleting a
  downloaded episode or a whole show asks for a second click.
- The Downloads page separates what you downloaded from episodes cached while watching (collapsed, with their
  expiry), shows the downloads folder, and has a "delete all of this show" button.
- Releases are built for Windows, Linux and macOS by GitHub Actions; the release notes come from this changelog and
  every file is listed in `SHA256SUMS.txt`.
- Cleaner, quicker UI: moon-gold accent on a night-indigo background, a "by Akulav" mark in the sidebar, no blur on
  every poster badge, long episode lists skip off-screen rows, the Downloads page only redraws when something changed.

### Added
- **Updates.** Tsukimi checks GitHub for a new release 20 seconds after start and every 6 hours (Settings → Updates
  can turn that off). An **Update** button appears in the sidebar when there is one; Settings and About have **Check
  for updates** and **Update to x.y.z** with the release notes. The download is checked against the release's
  `SHA256SUMS.txt` (a mismatch installs nothing), then Windows runs the setup silently on the install folder and
  restarts Tsukimi; Linux and macOS swap the program in place and restart it.
- Downloads are more reliable: when the episode's provider fails, the download tries the other working providers in
  rank order; a failed download retries by itself (after 1, 3, 10, 30 minutes, 1 and 3 hours) and again at every start;
  a download that ends with parts missing counts as failed instead of looking finished; downloads always use the
  SUB/DUB mode they were started in.
- Starting Tsukimi again while it runs brings the open window to the front instead of a second copy.
- `tsukimi --version`; Linux: `--here` (run without installing) and `--uninstall [--delete-data]`.

### Fixed
- Settings: every visit added another set of listeners to the page, so a change was saved several times and the cache
  buttons ran once per earlier visit.
- Settings: "Update providers" threw an error when it failed instead of re-enabling the button.
- The downloads poll could overlap itself on a slow disk.
- A provider whose first stream couldn't be prepared made the whole download fail; the next stream is tried now.
