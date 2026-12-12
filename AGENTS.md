# NanoPing — Architecture & AI Engineering Guide

> **Maintenance Rule:** Whenever features, config keys, UI layout, protocol logic, or build/release workflows change, update **both** `README.md` and this `AGENTS.md` so future contributors and AI sessions always have an accurate source of truth.

## 1. Project Identity
- **Name:** `NanoPing` (`https://github.com/NetForgeDev/NanoPing`)
- **Author / Brand:** `NetForgeDev`
- **License:** `GPL-3.0-only` (GNU General Public License v3.0)
- **Language:** All code, UI strings, comments, docs, commits, and releases must be in **English**.
- **Target Platform:** Windows 10 & Windows 11 (64-bit, `x86_64-pc-windows-msvc`).
- **Zero Runtime Dependencies:** `.cargo/config.toml` enables `-C target-feature=+crt-static` so `NanoPing.exe` runs standalone without Python, .NET, WebView2, or Visual C++ Redistributable.

## 2. Strict Performance & Dependency Constraints
- **Resource Budget:** Keep steady-state memory around **~1.8–2.5 MB RAM**, idle CPU at **~0.0%**, and release binary **< 1 MB**.
- **Minimal Dependencies:** Only `windows-sys` (Win32 FFI) and `winresource` (build-time icon/metadata) are allowed. **Do NOT add** GUI frameworks (`tauri`, `egui`, `iced`, `slint`, `fltk`), async runtimes (`tokio`), HTTP clients (`reqwest`), or serialization crates (`serde`).
- **Release Profile (`Cargo.toml`):** `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- **Keep Modules Focused:** Keep source files clean, DRY, and modular (~150–450 lines where practical).

## 3. Repository & Module Map
- `.cargo/config.toml` — Static CRT linkage (`+crt-static`).
- `.github/workflows/release.yml` — Triggered on `v*` tags; builds `NanoPing.exe` + `SHA256SUMS.txt` and publishes a GitHub Release (no `.zip` bundle).
- `build.rs` — Embeds `assets/latency.ico`, version from `Cargo.toml`, `CompanyName = NetForgeDev`, `FileDescription = NanoPing`, and `LegalCopyright`.
- `assets/icon.svg` & `assets/latency.ico` — Original NanoPing vector logo and multi-resolution Windows icon.
- `src/main.rs` — Entry point (`windows_subsystem = "windows"` in release), startup `.old` updater cleanup, process DPI/AppUserModelID init.
- `src/config.rs` — INI parser/writer, `TargetKind` (`Direct`/`Socks5`/`Http`), `TargetEntry` (`Alias=`, `user:pass@`, `|method`, `|interval_ms`), `WaveStyle`, `WaveSpeed`, `PingColors`, Windows `Run` registry autostart, and dual `APPDATA` / `PORTABLE` storage migration.
- `src/ping.rs` — Multi-threaded ping engine (`std::thread` + `Condvar` sleep), dual-stack IPv4/IPv6 ICMP/TCP/UDP, TUN anti-fake-1ms logic, SOCKS5 (`CONNECT` + `UDP ASSOCIATE` STUN), HTTP `CONNECT` + Basic auth, and per-target atomic cycle/kind/method state.
- `src/state.rs` — Sliding windows (`VecDeque`) for packet loss, rolling average, history, resolved IP, live ICMPv4 TTL, and adaptive domino-cascading wave animation math.
- `src/updater.rs` — Native `WinHTTP` GitHub Releases checker and atomic self-updater (`.new` -> rename running `.exe` to `.old` -> move `.new` -> spawn new `.exe` -> exit; new instance deletes `.old` on startup).
- `src/ui/win_util.rs` — Colors, UTF-16 helpers, DWM dark title bar & Win11 rounded borderless frame, dynamic `WS_EX_LAYERED` opacity, multi-monitor safe positioning, and seam-aware `WM_MOVING` edge snapping.
- `src/ui/main_win.rs` — Borderless main HUD, cached double-buffered GDI rendering, clickable header & per-row `IP/S5/HT` + `I/T/U` controls, live preview receiver, silent startup update check (`UPD` badge), live open-tooltip refresh, and full-window drag.
- `src/ui/settings_win.rs` — Symmetrical 8×8 dark Settings modal with 2-column target list, live preview (reverts on cancel), color picker swatches, `PORTABLE`/`APPDATA` switcher, and `WM_SETREDRAW` zero-flicker rebuilds.
- `src/ui/target_edit_win.rs` — Dark **Edit Target** modal (`…` button) for Alias, Host/Port, Type, Method, Proxy Auth, custom `Interval ms`, and live `▲`/`▼` reordering (`WM_APP_REORDER_TARGET`, reverts on cancel).
- `src/ui/about_win.rs` — Dark **About** modal with version, license, GitHub link, and manual update check/install.
- `src/ui/tooltip.rs` — Custom `WS_POPUP` dark floating tooltip (`450ms` delay, `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`, monitor-clamped, with live `update_if_visible` refresh on `TTL`/IP changes).

## 4. Networking & Protocol Rules
- **ICMP / ICMPv6 (No Admin Required):** Uses native `IcmpCreateFile`/`IcmpSendEcho` (IPv4, extracts `reply.Options.Ttl`) and `Icmp6CreateFile`/`Icmp6SendEcho2` (IPv6).
- **Direct TCP (`443`) & Anti-Fake TUN:** On public IPs (`!is_local_ip`), if TCP connect completes in `<= 3ms` (synthetic local TUN SYN-ACK from sing-box/Clash), automatically sends an 85-byte TLS 1.2 `ClientHello` and measures real remote `ServerHello` RTT.
- **Direct UDP & Anti-Fake TUN:** Sends parallel DNS (`53`), QUIC RFC 9000 (`443`), STUN (`3478`), and closed-port (`33434` + `SIO_UDP_CONNRESET`) probes; ignores `<= 3ms` port-53 replies on public IPs (local TUN DNS hijack).
- **SOCKS5 Proxy (`S5`):** Supports optional RFC 1929 `user:pass` auth.
  - TCP: `CONNECT` (IPv4 `0x01`, IPv6 `0x04`, Domain `0x03`) + real TLS `ClientHello` RTT (immune to Xray/sing-box optimistic `1ms` replies).
  - UDP: persistent `UDP ASSOCIATE` session (`Socks5UdpSession`, auto-reconnect on error/disconnect) + RFC 5389 STUN Binding Requests to `stun.cloudflare.com:3478` and `stun.l.google.com:19302` verifying Magic Cookie + 12-byte Transaction ID (immune to port-53 DNS hijack & port-443 QUIC blocks; accurately tests Discord Voice / gaming UDP).
- **HTTP Proxy (`HT`):** `CONNECT host:443 HTTP/1.1` (+ optional `Proxy-Authorization: Basic` pure-Rust Base64) + real TLS `ClientHello` RTT. Locked to TCP only.
- **Worker Threads:** Use `Condvar::wait_timeout` (never periodic polling sleeps). Per-target `AtomicU64` cycle + `AtomicU8` method/kind allow changing one row without restarting threads or resetting other rows. Minimum interval is `10ms`.

## 5. Configuration & Storage Rules
- **Default Mode (`APPDATA`):** `%APPDATA%\NanoPing\config.ini`. Auto-detects **Portable** mode if `config.ini` exists beside `NanoPing.exe` (or `./config.ini` in debug builds). Switching via Settings migrates and removes the old file cleanly.
- **Target Serialization:** `[s5://|http://][Alias=][user:pass@]host[:port][|method][|interval_ms]`. Credentials (`user:pass@`) are always stripped from HUD labels and tooltips.
- **Display Compactness:** Local proxies (`127.0.0.1:PORT`, `localhost:PORT`, `[::1]:PORT`) display as `:PORT` unless aliased; labels cap at `14` chars with `DT_END_ELLIPSIS`; hover tooltips reveal full address, resolved domain IP, and live ICMPv4 `TTL`.
- **Window Position Safety:** Persist `window_x`/`window_y` ONLY on manual user drag (`WM_EXITSIZEMOVE`) — never overwrite `config.ini` on boot clamping, `WM_DISPLAYCHANGE`, or `WM_CLOSE`. Re-verify saved position on `WM_DISPLAYCHANGE`, `SPI_SETWORKAREA`, and a 2.5s post-boot settle timer.

## 6. UI / Win32 Engineering Invariants (Do Not Regress!)
- **Zero-Flicker GDI:** Reuse cached `back_dc`/`back_bmp` (deselect `back_bmp` after every `BitBlt`) and cached brushes/pens in `MainState`; free all in `Drop`.
- **Layered Window Optimization:** Apply `WS_EX_LAYERED` **only** when `opacity < 100`; remove it at `100%` to avoid DWM alpha-compositing overhead.
- **Dialog Painting:** Always handle `WM_ERASEBKGND` with `FillRect(hdc, &rc, brush_bg)` and set `wc.hbrBackground = ptr::null_mut()` (prevent white flash on dialog reopen).
- **Settings Zero-Flicker Rebuild:** Wrap `rebuild_ui` in `WM_SETREDRAW(0/1)` + `RedrawWindow(..., RDW_ALLCHILDREN)`.
- **Rapid Clicks on Owner-Draw Buttons:** Always handle both `BN_CLICKED` and `BN_DOUBLECLICKED` (`5`) on steppers/toggles (exclude modal/shell openers like `OPEN INI`, `ABOUT`, `Edit Target`).
- **No `&mut State` Aliasing Across Modals:** Never hold `&mut MainState` or `&mut SettingsState` across `MessageBoxW`, `show_settings_dialog`, `show_about_dialog`, or `show_target_editor`.
- **Wave Animation (`33ms` / 30 FPS):** Styles: `Off`, `Glow` (text brighten only), `Pulse` (text brighten + backdrop aura), `Fade` (dim-to-color), `Slide` (horizontal glide). Each column displays `prev_text` until the wave reaches it, scales automatically to 80% of target interval, and auto-disables below `300ms`.
- **Multi-Monitor `Keep in Screen`:** Clamp outer screen edges in `WM_MOVING` with `5px` snap while checking 1px outside each monitor edge via `MonitorFromPoint(..., MONITOR_DEFAULTTONULL)` so dragging across shared multi-monitor borders stays seamless.
- **Units (`Show Units`):** Default `False`; when off, strip `ms` and non-`>` `s` suffixes (`1.2s` -> `1.2`) while keeping `>2s`, `T/O`, and `A:xxms` intact.

## 7. Release Workflow & Roadmap
- **Release Steps:** Bump `Cargo.toml` version -> update `README.md` & `AGENTS.md` -> commit with Conventional Commits (`feat:`, `fix:`, `polish:`, `chore:`) -> push `main` -> `git tag -a vX.Y.Z -m "NanoPing vX.Y.Z"` -> `git push origin vX.Y.Z`.
- **Future Ideas:** SignPath Foundation free open-source code signing (removes Windows SmartScreen warning), optional system-tray minimize mode, optional latency CSV/log export, configurable latency color thresholds (currently `100ms` / `200ms`).