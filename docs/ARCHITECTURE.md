# Architecture

```
freergb-desktop (Tauri/React) ──┐
freergb-gui (Classic/egui) ─────┴─ freergb-client ──(JSON-RPC, local IPC)──▶ freergbd
freergb-cli ─────┐
freergb-daemon ──┼─ freergb-protocols ── freergb-device-api ── freergb-core
                 ├─ freergb-hid ──────── freergb-device-api
                 └─ freergb-effects ──── freergb-core
```

* **freergb-core** – Rgb/Hsv, colour correction, LedLayout, Canvas, Frame. No I/O.
* **freergb-device-api** – `HidTransport` (raw reports), `RgbDevice` (identify, connect,
  push_frame, status, disconnect), `VirtualDevice`, `MockTransport`.
* **freergb-protocols** – vendor protocols as pure packet functions plus a state machine
  generic over `HidTransport`; `registry` maps interfaces to adapters.
* **freergb-hid** – hidapi with native backends (Windows/Linux), report descriptor parser.
* **freergb-net** – E1.31, DDP and WLED output (`NETWORK_LEDS.md`).
* **freergb-openrgb** – client for the OpenRGB network SDK (`OPENRGB_CLIENT.md`).
* **freergb-effects** – effects are pure functions of time → deterministic tests.
* **freergb-plugins** – `RgbDevice` proxy for explicit native child processes;
  validated JSON manifests, versioned stdio frames and bounded asynchronous I/O.
* **freergb-daemon** – `Engine` (effect → canvas → per-device sampling, colour
  correction, reconnect), JSON-RPC handler, IPC server, hardware scan.

## Runtime (`freergbd`)
* Render thread: `Engine::tick` renders at the target FPS and drops the newest frame into a
  per-device slot; hot-plug rescan every few seconds.
* One worker thread per device owns the device (connect, push, back-off retry,
  disconnect). A slow device skips stale frames (`dropped` counter) instead of slowing the
  others down.
* All hidapi calls in the process go through one global gate (`freergb-hid`): concurrent HID
  traffic during a K70 CORE transfer hung its vendor interface until re-plug (2026-10-18).
  FIFO ticket admission serialises single reports and prevents overtaking waiters.
  Blocking OS calls can still delay the queue; hardware FPS improvement is unmeasured.
* Tokio runtime: IPC server; each request runs `api::handle_line` via `spawn_blocking`
  and briefly locks the engine.
* State: effect and brightness are saved to `%APPDATA%\freeRGB\state.json` (Linux:
  `$XDG_CONFIG_HOME/freergb/state.json`) on every change and restored on start (`--no-state` disables).
* Exit (Ctrl+C or `daemon.shutdown`): stop render thread, `Engine::shutdown` returns
  every device to hardware mode.
* Process plugins reuse device workers/latest-frame slots/backoff. Each proxy owns a
  current-thread Tokio runtime for cancellable child pipe I/O. A failed request kills
  the child and faults that device. Shutdown acknowledgment means the plugin has
  already released hardware; forced termination cannot provide that guarantee.
* Only startup-allowlisted plugin IDs can be started/stopped via API. Configuring one
  hardware plugin excludes built-in adapters because the HID gate is not cross-process.

Principles: transport, protocol and device function are separate; unknown devices are
never written to; property writes go through an allowlist; `unsafe` is forbidden
workspace-wide. Decisions: `DECISIONS.md`.

## Desktop GUI (`apps/desktop`)

Tauri/React is the default launcher target. The Rust bridge reuses `freergb-client`
and an explicit RPC allowlist; the webview never accesses hardware. A serialized
command worker coalesces slider writes by method/device after action barriers.
A separate poller emits changed slices every second (five seconds when hidden),
fetches optional data only for mounted views, and clears cached readings on loss
of connection. Production builds embed the frontend using `tauri/custom-protocol`.
The separate Cargo workspace keeps webview dependencies out of backend-only builds.

Closing either GUI leaves the daemon running. `freergb-launcher --daemon-only`
starts only the daemon, including the fixed installed motherboard-provider opt-in;
Windows login startup uses this mode. `--classic` opens the optional Classic GUI.
The desktop's service-start button delegates to this launcher when installed.

Mainboard monitoring, native cooling sessions/calibration, channel annotations and
keyboard reactions use the existing daemon APIs. Session authorization, watchdogs,
native acquisition and verified hardware return remain daemon/service concerns.
The GUI never infers that a channel annotation grants hardware write permission.

Global macro hotkeys, foreground application profiles, sensor history/warnings and
update installation remain Classic tools in this integration. Tauri can open the
installed Classic executable. Hotkeys and application profiles require Classic to
remain running. The mock transport is restricted to standalone browser previews;
the desktop never falls back to fabricated data on a daemon error.

## Classic GUI (`freergb-gui`)
egui/eframe (glow backend). Contains no device or protocol code. A worker thread
polls `devices.list`, `diagnostics.get` and `effects.get` once per second and sends
queued commands (bursts from slider drags are coalesced per method). The window only
repaints when new state arrives, keeping idle CPU low.
The worker also polls `plugins.list`; the Plugins section starts/stops configured IDs.
