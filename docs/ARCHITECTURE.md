# Architecture & Wayland Design

## 1. Tech Stack & Rationale

Target: lightweight, fast-starting, pure-Rust codebase built around **`iced`**, supporting Hyprland (wlroots-compatible Wayland protocols) and KDE Plasma, and cleanly portable to other Wayland compositors, X11, and Windows.

| Concern | Recommended Crate (v1: Hyprland) | Why | Future Portability Path |
| :--- | :--- | :--- | :--- |
| **GUI & Canvas** | `iced` (`default-features = false`, `features = ["wgpu", "canvas", "image", "smol", "wayland", "advanced"]`) | Pure Rust, cross-platform. Using `wgpu` uploads each monitor's frozen bitmap to VRAM once for full-refresh-rate dragging across high-res multi-monitor setups (CPU `tiny-skia` capped at ~10 FPS on large screens). | Same `iced` UI runs natively on X11 and Windows. |
| **Wayland Overlay Windows** | `iced_exwlshell` (`default-features = false`, `features = ["macros"]`) | Extends `iced` to `zwlr_layer_shell_v1` with multi-output daemon support (`Layer::Overlay` per monitor). Disabling `linux-theme-detection` avoids a 200ms blocking startup check. | On X11/Windows, swap the thin entry-point shell to standard `iced::daemon` borderless fullscreen windows. |
| **Screen Capture** | `libwayshot`, or `zbus` on KDE Plasma (parallel per-output threads) | Uses `zwlr_screencopy_manager_v1` / `ext-image-copy` + `xdg-output-v1`: fast, zero-popup capture of all monitors with exact logical layout, transforms & scale metadata. | Behind `platform::capture`: KDE uses KWin's `ScreenShot2` D-Bus API (`zbus`); add `xdg-desktop-portal` (GNOME) or `xcap` (X11/Windows). |
| **Export Rasterization** | `tiny-skia` + `image` | Pure-Rust CPU rasterizer for compositing multi-monitor crops and baking vector annotations directly to PNG bytes. | 100% platform-agnostic. |
| **Clipboard** | `wl-clipboard-rs` | Pure Rust `zwlr_data_control` / `ext-data-control` PNG clipboard without requiring external CLI binaries. | Behind `platform::clipboard`: swap to `arboard` on X11/Windows. |

> **Why `iced_exwlshell` over `iced_layershell`?**
> `iced_layershell` has been merged into `iced_exwlshell` (`waycrate/exwlshelleventloop`), which actively maintains multi-output layer-shell surfaces. Milestone 0 in [ROADMAP.md](ROADMAP.md) validates its exact multi-monitor behavior on Hyprland first; because core logic is isolated from the windowing shell, switching to another shell (e.g., `smithay-client-toolkit` + `tiny-skia` or `gtk4-layer-shell`) remains inexpensive if a Wayland blocker surfaces.

---

## 2. Module Layout

Keep the codebase flat, small, and easy to navigate:

```text
src/
├── main.rs              # CLI/entry point (also handles `--serve-clipboard` mode)
├── geometry.rs          # Global/local Rect & Point math, handle hit-testing, clamping
├── selection.rs         # Selection box state: create, move, 8-handle resize
├── save.rs              # PNG file output with timestamped names
├── shortcuts.rs         # All keyboard & mouse shortcut mappings
├── annotations/
│   ├── mod.rs           # Annotation enum, ToolKind, Style, History (undo/redo)
│   ├── badge.rs         # Numbered badge geometry and colors
│   ├── text.rs          # Bundled fonts, text layout and glyph outlines
│   └── shapes.rs        # Pure geometry helpers (freehand smoothing, arrow head, bounds)
├── blur.rs              # Blur/pixelate mosaic shared by live preview and export
├── export.rs            # Multi-monitor bitmap stitching + tiny-skia annotation rasterizer -> PNG
├── app.rs               # Central AppState & Message update loop (platform-agnostic)
├── ui/
│   ├── mod.rs           # Per-monitor view assembly (canvas + floating toolbar)
│   ├── canvas.rs        # iced::widget::canvas::Program rendering frozen screen + annotations
│   └── toolbar.rs       # Floating drawing controls (tools, colors, stroke size, undo/redo)
└── platform/
    ├── mod.rs           # Thin traits / cfg dispatch for capture, clipboard, windowing
    ├── capture_kwin.rs  # KDE Plasma capture via KWin ScreenShot2 D-Bus
    ├── capture_wlr.rs   # Hyprland/wlroots capture via libwayshot
    ├── clipboard_wl.rs  # Wayland clipboard copy + detached background server
    ├── notify.rs        # "Screenshot saved" notification + background click helper
    └── shell_wl.rs      # iced_exwlshell multi-output overlay launcher
```

Only `src/platform/` knows about Wayland or Hyprland. Everything else operates on plain structs (`MonitorCapture`, `Rect`, `Annotation`, `AppState`).

---

## 3. Multi-Monitor Mechanics on Wayland / Hyprland

### 3.1 Freezing All Screens
On Wayland, a single `zwlr_layer_shell_v1` surface can only bind to **one** `wl_output`. You cannot span one surface across multiple monitors.

Startup sequence:
1. **Capture first (before opening any window)**: Call `platform::capture::capture_all_monitors()`. This captures every output (via `zwlr_screencopy_manager_v1`, or KWin's `ScreenShot2` D-Bus API on KDE Plasma) before any overlay appears, returning a `Vec<MonitorCapture>`:
   ```rust
   pub struct MonitorCapture {
       pub name: String,         // e.g. "DP-1", "HDMI-A-1"
       pub logical_rect: Rect,   // Global compositor logical position & size (x, y, w, h)
       pub physical_size: (u32, u32),
       pub scale: f32,           // physical / logical scale factor
       pub rgba: image::RgbaImage,
   }
   ```
2. **Spawn one overlay per monitor**: Using `iced_exwlshell`'s multi-surface daemon, spawn one `Layer::Overlay` surface bound to each `MonitorCapture::name`:
   - `anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right`
   - `exclusive_zone: -1` (covers bars like Waybar)
   - `keyboard_interactivity: KeyboardInteractivity::Exclusive` (or `OnDemand` fallback — verified in Milestone 0)
3. Each surface displays its own `MonitorCapture` image full-screen, instantly freezing all monitors simultaneously.

### 3.2 Coordinate Spaces (Mixed Sizes, Positions & Scales)
To handle monitors of arbitrary resolutions, fractional scales (e.g., 1.25x, 1.5x, 2x), and non-aligned layouts without special cases, use **three explicit coordinate spaces**:

```text
  [Surface Local Logical]  <--( + monitor.logical_rect.origin )-->  [Global Logical Space]
           |                                                                  |
   iced pointer/draw                                             ALL state lives here:
   coords per window                                             - selection: Option<Rect>
                                                                 - annotations: Vec<Annotation>
                                                                 - active drag/tool state
                                                                              |
                                                            (export only: scale per monitor)
                                                                              v
                                                                   [Export Pixel Space]
```

- **State is always Global Logical**:
  - `local_to_global(monitor, p) = Point(p.x + monitor.logical_rect.x, p.y + monitor.logical_rect.y)`
  - `global_to_local(monitor, p) = Point(p.x - monitor.logical_rect.x, p.y - monitor.logical_rect.y)`
- **Rendering monitor `M`**:
  1. Draw `M`'s captured image scaled to fill `(0, 0, M.logical_rect.w, M.logical_rect.h)`.
  2. Draw the dark translucent scrim over everything outside `M`'s local intersection with `selection`.
  3. Translate canvas by `(-M.logical_rect.x, -M.logical_rect.y)` and draw the selection border, resize handles, and all annotations.
  - Because every monitor renders the exact same global state offset by its own origin, selections and annotations seamlessly cross monitor seams.
- **Cross-Monitor Pointer Dragging**:
  - When a mouse button is pressed on Monitor A and dragged into Monitor B, Wayland sends out-of-bounds local coordinates (e.g. `x > monitor_A.w` or `x < 0`) to the grabbing surface A.
  - Adding `monitor_A.logical_rect.origin` maps those coordinates directly onto Monitor B's global coordinates.
  - Clamping uses the union bounding box of all monitors (or per-point clamp to the nearest monitor rect).
- **Mixed-DPI Export (`export.rs`)**:
  - Determine `export_scale` = maximum `scale` among all monitors intersecting `selection` (so a 2x monitor isn't downscaled when exporting, and a single-monitor capture exports at exact 1:1 native physical resolution!).
  - Create an output pixel buffer of size `(selection.w * export_scale, selection.h * export_scale)` initialized to transparent/black for any dead-space corners when spanning mismatched monitor heights.
  - Blit each intersecting monitor's cropped `rgba` region into its mapped destination rectangle (1:1 copy if `monitor.scale == export_scale`, clean resample if mixed scales).
  - Rasterize each `Annotation` onto the buffer via `tiny-skia` using transform `scale(export_scale) * translate(-selection.x, -selection.y)`.
  - Encode to PNG bytes.

### 3.3 Wayland Clipboard Persistence (`Ctrl+C`)
On Wayland, clipboard data belongs to the process that copied it — if `jscdShot` copies an image and immediately exits, the clipboard becomes empty.

**Simple, dependency-free solution (self-re-exec clipboard server)**:
1. On `Ctrl+C`, `jscdShot` produces the final `png_bytes: Vec<u8>`.
2. `platform::clipboard_wl::copy_png(png_bytes)` spawns a detached child process of the same binary: `jscdShot --serve-clipboard`, writes `png_bytes` to its `stdin`, and closes `stdin`.
3. The main GUI process exits **immediately** — overlays vanish instantly.
4. The tiny background `--serve-clipboard` process reads the PNG from `stdin`, registers `image/png` via `wl-clipboard-rs` (`Options::new().foreground(true)`), serves paste requests, and **exits automatically** as soon as another application replaces the clipboard (zero lingering daemons, no external `wl-copy` dependency).

---

## 4. Extensible Annotation Architecture

Keep annotations data-driven and minimal — no dynamic trait-object factories or plugin registries unless ever needed.

```rust
#[derive(Debug, Clone)]
pub struct Style {
    pub color: [u8; 4], // RGBA
    pub stroke_width: f32,
}

#[derive(Debug, Clone)]
pub enum Annotation {
    Freehand { points: Vec<Point>, style: Style },
    Line     { start: Point, end: Point, style: Style },
    Arrow    { start: Point, end: Point, style: Style },
    Rect     { rect: Rect, style: Style },
    Ellipse  { rect: Rect, style: Style },
    // Future: Text { pos, content, font_size, color }, Blur { rect, radius }, Counter { pos, n, color }
}
```

### Shared Geometry, Thin Renderers
- All non-trivial shape math (arrowhead wing points, freehand point decimation/smoothing, bounding boxes) lives in `src/annotations/shapes.rs` as pure functions taking/returning `Point`s.
- `ui/canvas.rs` (Iced canvas) and `export.rs` (`tiny-skia`) both consume those exact helper functions — keeping live preview and exported PNG visually identical with minimal code.
- **Undo / Redo**: Simple `undo_stack: Vec<Annotation>` and `redo_stack: Vec<Annotation>` (push on stroke finish, clear `redo_stack` on new stroke). If later tools mutate annotations (e.g., moving/deleting an annotation), upgrade to `Vec<HistoryAction>` without changing the rest of the app.

### Adding a New Tool Later (3-Step Checklist)
1. Add a variant to `ToolKind` and `Annotation` (plus pure geometry helper in `annotations/shapes.rs` if needed).
2. Add pointer interaction handling in `AppState` (typically 5–10 lines: start point, update preview, commit on release) and a toolbar button in `ui/toolbar.rs`.
3. Add the matching draw arm in `ui/canvas.rs` and `export.rs`.

---

## 5. Platform Abstraction Boundaries (Future Portability)

Only **3 small interfaces** isolate OS/compositor specifics:

1. **`platform::capture`**
   - `capture_all_monitors() -> Result<Vec<MonitorCapture>>`
2. **`platform::clipboard`**
   - `copy_png(png_bytes: &[u8]) -> Result<()>`
3. **`platform::shell`**
   - Opens one fullscreen overlay surface per `MonitorCapture`, passes surface ID ↔ monitor mapping to `AppState`, and handles clean shutdown.

KDE Plasma only needed its own capture: KWin supports layer-shell and data-control but not screencopy. `capture_kwin.rs` reads monitor geometry over Wayland and pixels over a D-Bus pipe, and is selected when `XDG_CURRENT_DESKTOP` contains `KDE`.

Future targets (GNOME via `xdg-desktop-portal`, X11, Windows) only need implementations for these three files — zero changes to `app.rs`, `selection.rs`, `annotations/`, `ui/`, or `export.rs`.

---

## 6. Known Wayland Risks & Mitigations

Because Wayland compositors vary in subtle ways, the following risks are explicitly tested first in Milestone 0 ([ROADMAP.md](ROADMAP.md)):

| Risk | Why It Matters | Verification & Mitigation |
| :--- | :--- | :--- |
| **`iced_exwlshell` multi-output quirks** | Binding multiple fullscreen `Layer::Overlay` surfaces to differently sized/scaled outputs on Hyprland can hit event routing or resize bugs. | Test multi-output spawn & input first in Milestone 0. Fallback if blocked: keep all core modules intact and swap `shell_wl.rs` to `smithay-client-toolkit` + `tiny-skia` or `gtk4-layer-shell`. |
| **Cross-monitor pointer drag coordinates** | If Hyprland clips pointer motion to the grabbing surface bounds or transfers focus mid-drag across surfaces, cross-monitor selection needs special handling. | Log raw `(surface_id, local_x, local_y)` while dragging across monitors in Milestone 0. Handle both out-of-bounds grab coords and cross-surface enter/motion seamlessly. |
| **Keyboard focus across multiple overlays** | Pressing `Esc` or `Ctrl+C` must work regardless of which monitor the pointer is on. | Set `KeyboardInteractivity::Exclusive` on the active/hovered overlay (or `OnDemand` + Hyprland focus behavior check) and verify in Milestone 0. |
| **Fractional scaling blurriness** | Displaying a captured bitmap at a fractional scale (e.g., 1.25x, 1.5x) can look slightly soft if logical vs physical sizes mismatch. | Match Iced image dimensions to logical output size and export directly from raw physical `MonitorCapture::rgba` buffers so exported screenshots are always razor-sharp. |
| **`iced_wgpu` async >2MB texture upload** | `iced_wgpu` uploads full-screen images (>2MB) asynchronously and emits `WindowAction::RedrawAll`, which `iced_exwlshell 0.21.4` ignores—leaving surfaces transparent until the first click. | **Solved in Milestone 0**: Call `image::allocate(handle)` on `Window::Opened` and poll `RedrawWindow` briefly (8ms) until all monitor allocations complete, then stop the timer completely (0% idle CPU). |
| **Cross-monitor mouse release coordinates** | On release across monitors, `cursor.position()` on a non-focused surface can be `None`; falling back to `(0, 0)` jumps the selection corner. | **Solved in Milestone 0**: Track `drag_current` continuously on `PointerMoved` and finalize `PointerUp` from `cursor.position()` or `drag_current` (never `ORIGIN`). |
| **Hyprland animations on overlay layers** | Hyprland fade/zoom animations on layer-shell surfaces could cause a brief visual flash instead of an instant freeze. | Document recommended `layerrule = noanim, jscdShot` (or Hyprland v0.53+ `layerrule` syntax) in user setup so overlays appear instantaneously. |
