# Porting the window to GPUI (plan, not done yet)

Akulav's other desktop apps (akulav-mc-launcher, IPTrail) moved their Windows window to
[GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui), Zed's UI framework: a native window with the
system's own title bar (full-size caption buttons, snap layouts) that is redrawn only when something changes. Tsukimi
was not ported in the 4.5 overhaul. This file records why and how it should be done.

## Why it isn't a one-pass job

- **Playback is the product, and GPUI has no video element.** Today the webview plays HLS through hls.js and Media
  Source Extensions, and the browser engine decodes on the GPU (D3D11 / VA-API / VideoToolbox). `app.js`'s
  `Player` also owns quality switching, subtitles, skip-intro and the failover chain (next quality → next stream →
  refreshed links → next provider, keeping the position). A GPUI window needs its own way to show video.
- **Every page would be rewritten.** About 1,600 lines of `app.js` (home, search, show page with the live probe,
  library, downloads, settings, about) become GPUI views. A half-finished port can't ship: pushing a new version to
  `main` publishes a release that installed copies update to.
- GPUI builds for Linux and macOS but has never been built or run in this repo's CI (Linux needs X11/Wayland
  development libraries outside cargo-zigbuild's sysroot; macOS compiles Metal shaders).

## The plan

1. **Shell and pages in GPUI, Windows first.** `app/src/gui/` with the same structure as the launcher's
   (`theme.rs` shared tokens, `input.rs` text field, `widgets.rs`); the commands in `app/src/main.rs` already wrap
   `Tsukimi` methods, so the views call `tsukimi-core` directly instead of through `invoke`. The probe stream
   (`subscribe_probes`) wakes the view through a channel, as the monitor does in IPTrail.
2. **The player stays a webview, isolated.** A `wry` child webview, created on the GPUI window's HWND
   (`WebViewBuilder::build_as_child`; GPUI's Win32 message loop also pumps WebView2), shows only a small
   `player.html`: hls.js, subtitles and the failover chain, moved out of `app.js` unchanged. It talks to the shell
   through `postMessage` / IPC: open episode, position, ended, failover requests. Decoding stays hardware-accelerated
   by the engine, exactly as now. The GPUI shell positions it over the player area and hides it on other pages.
3. **Later, optionally:** a native player (libmpv with `hwdec=auto-safe`, rendering into a GPUI surface) could replace
   the child webview; `hwdecode.rs` already knows the vendor and decode API. The stream server's local URLs don't
   change, so this swap is contained in the player module.
4. Keep the Tauri window for Linux and macOS (and as `--legacy-ui` on Windows) until GPUI is proven in CI there.

## What to keep in mind

- The CSP and the stream server's random token: the child webview loads only `player.html` and `127.0.0.1` media.
- Keyboard shortcuts (`README.md` → Keyboard) must work in both the shell and the player webview.
- Credits on the About page and in the sidebar stay as they are (see `CLAUDE.md`).
