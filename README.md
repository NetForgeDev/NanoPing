# NanoPing

[![Build & Release](https://github.com/NetForgeDev/NanoPing/actions/workflows/release.yml/badge.svg)](https://github.com/NetForgeDev/NanoPing/actions/workflows/release.yml)
[![Latest Release](https://img.shields.io/github/v/release/NetForgeDev/NanoPing?color=00cc55)](https://github.com/NetForgeDev/NanoPing/releases/latest)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows%20x64-0078D6.svg)](https://github.com/NetForgeDev/NanoPing/releases)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

An ultra-lightweight, portable, native Windows live ping monitor written in **Rust & Win32 API**.  
Engineered for minimal resource footprint (**~1.8 MB RAM**, **< 1 MB standalone `.exe`**) with zero external runtime dependencies.

## Screenshots

<table align="center">
  <tr>
    <td align="center" valign="middle">
      <img src="assets/main.png" alt="NanoPing Main Window" width="380" />
      <br />
      <sub><b>Live Monitor HUD</b></sub>
    </td>
    <td align="center" valign="middle">
      <img src="assets/settings.png" alt="NanoPing Settings" width="250" />
      <br />
      <sub><b>Settings Dialog</b></sub>
    </td>
  </tr>
</table>

## Features

- **Ultra-Low Resource Usage:** Pure native Rust + cached Double-Buffered Win32 GDI & Condvar workers (~2 MB RAM, near-0% idle CPU).
- **AppData & Portable Storage:** Defaults cleanly to `%APPDATA%\NanoPing\config.ini` (`APPDATA` mode) without cluttering your Desktop or Downloads folder; switch to `PORTABLE` mode (storing `config.ini` beside `NanoPing.exe`) with one click in Settings.
- **3 Ping Methods:**
  - **ICMP:** Uses native Windows `IcmpSendEcho` / `Icmp6SendEcho2` APIs (full **IPv4 & IPv6**) — **no Administrator privileges required**.
  - **TCP:** Measures TCP latency on port `443` (auto-detects local TUN synthetic `<= 3ms` handshakes on public IPs and verifies real TLS RTT).
  - **UDP:** Multi-protocol probe (DNS `53`, RFC 9000 QUIC `443`, STUN `3478`, Port Unreachable `33434`), ignoring local TUN port-53 DNS cache hijacks.
- **SOCKS5 & HTTP Proxy Monitoring:** Test direct hosts and proxies side-by-side (`S5` / `HT`) with optional `user:pass@host:port` authentication:
  - **SOCKS5 / HTTP TCP:** Real end-to-end TLS handshake RTT (immune to Xray/sing-box optimistic `1ms` replies).
  - **SOCKS5 UDP (`UDP ASSOCIATE`):** Real RFC 5389 STUN pass-through test (immune to local DNS port 53 hijacking — ideal for verifying Discord Voice & gaming UDP).
- **Per-Target Protocol Overrides:** Click any row's `I`/`T`/`U` badge to lock a custom protocol without resetting other targets; right-click to revert to `AUTO` (or right-click the global method button to reset all).
- **Smart Compact Display, Reordering & Info Tooltips:** Auto-shortens local proxies (`127.0.0.1:2080` → `:2080`), supports custom aliases (`Throne=127.0.0.1:2080`), caps column width with hover tooltips showing the full address, resolved domain IP, and live ICMPv4 `TTL`, and includes a dark **Edit Target** dialog with `▲`/`▼` target reordering.
- **Per-Target Custom Intervals & Compact Unit Toggle:** Configure an optional custom refresh interval (`ms`) per target inside **Edit Target**, and toggle `Show Units` on/off for an even sleeker history strip.
- **Keep in Screen (Multi-Monitor Edge Snap):** Prevents dragging past outer monitor edges with a subtle `5px` magnetic snap while crossing seamlessly across shared multi-monitor borders.
- **Real-Time Statistics:** Sliding-window packet loss (`L:0%`), rolling average (`A:42ms`), and live taskbar title updates.
- **Customizable Dark HUD:**
  - Borderless pure-black HUD with Windows 11 rounded corners, minimal `−` / `×` header controls, full-window drag, and ClearType rendering.
  - Unified proportional font scaling (`9`–`28`) and customizable latency colors (`Low`, `Med`, `High`, `T/O`).
  - Adaptive wave animations (`Glow`, `Pulse`, `Fade`, `Slide`, `Off`) with true per-column cascading updates, automatic speed scaling, and auto-cutoff below `300ms`.
- **Live Preview Settings:** Changes inside Settings preview immediately on the main window and cleanly revert if closed without saving.
- **Smart Multi-Monitor Persistence:** Saves window coordinates immediately after moving and automatically recovers onto a connected display if a monitor is disconnected.
- **Automatic Self-Updater:** Silently checks GitHub Releases on launch, displays a compact `UPD` badge when a new version is available, and performs a clean one-click in-place update without touching `config.ini`.
- **Dark Floating Tooltips:** Native dark-themed hover tooltips for all compact header buttons (`UPD`, `SET`, `PIN`, `ICMP/TCP/UDP`, `RST`).

## Download

Grab the latest standalone `NanoPing.exe` from the [Releases](https://github.com/NetForgeDev/NanoPing/releases/latest) page.

**System Requirements:** Windows 10 or Windows 11 (64-bit). Zero external runtime dependencies (statically linked CRT — no Python, .NET, WebView2, or VC++ Redistributable required).

> **Windows SmartScreen Notice:** Because `NanoPing.exe` is an unsigned open-source binary, Windows Defender SmartScreen may display *"Windows protected your PC"* on the first launch after downloading from a browser. Click **More info** → **Run anyway** to run it. All release binaries and `SHA256SUMS.txt` checksums are built transparently from source via [GitHub Actions](.github/workflows/release.yml).

To verify your downloaded binary in PowerShell:
```powershell
Get-FileHash NanoPing.exe -Algorithm SHA256
```

## Configuration (`config.ini`)

`config.ini` is automatically stored in `%APPDATA%\NanoPing\config.ini` (or beside `NanoPing.exe` in Portable mode):

| Key | Description | Default |
| :--- | :--- | :--- |
| `targets` | Comma-separated targets: `[Alias=]host[\|method]` (IPv4/IPv6/domain), `s5://[Alias=][user:pass@]host:port[\|method]`, or `http://[Alias=][user:pass@]host:port` | `8.8.8.8, 4.2.2.4, google.com` |
| `ping_method` | `icmp`, `tcp`, or `udp` | `icmp` |
| `history_count` | Number of recent samples shown (`1`–`20`) | `3` |
| `loss_window_size` | Sliding sample window for packet loss % | `20` |
| `avg_window_size` | Sliding sample window for rolling average | `15` |
| `refresh_interval_ms` | Delay between probes in milliseconds | `1000` |
| `timeout_ms` | Timeout threshold in milliseconds | `2000` |
| `always_on_top` | Keep window pinned above other windows | `True` |
| `save_position` | Save window position immediately when moved | `True` |
| `keep_in_screen` | Constrain window to outer screen edges with subtle `5px` snap | `True` |
| `autostart` | Launch automatically with Windows | `False` |
| `wave_style` | Wave animation style (`off`, `glow`, `pulse`, `fade`, `slide`) | `pulse` |
| `wave_speed` | `normal`, `slow`, `fast`, or `very fast` | `normal` |
| `font_size` | Unified proportional UI font size (`9`–`28`) | `14` |
| `opacity` | Main window opacity percentage (`25`–`100`) | `100` |
| `show_ms` | Display `ms` / `s` units on ping history samples | `False` |
| `check_updates` | Silently check for GitHub updates on startup | `True` |
| `proxy_probe_host` | External destination used to measure real TCP latency through proxies | `google.com` |
| `color_low` | Hex color for latency `< 100ms` | `#00cc55` |
| `color_medium` | Hex color for latency `100–200ms` | `#e6e600` |
| `color_high` | Hex color for latency `> 200ms` | `#e68a00` |
| `color_timeout` | Hex color for timeouts / high packet loss | `#cc3333` |

## Building from Source

### Prerequisites
- [Rust](https://rustup.rs/) (`x86_64-pc-windows-msvc` toolchain)

### Commands
```bash
# Development run
cargo run

# Optimized standalone release binary
cargo build --release
```
The compiled executable is generated at `target/release/NanoPing.exe`.

## License

This project is licensed under the [GNU General Public License v3.0](LICENSE).
