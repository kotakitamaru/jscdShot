# Implementation Roadmap

Each milestone ends in a runnable, testable state on Hyprland. Keep each step focused and avoid adding abstractions before they are needed.

---

## Milestone 0 — Hyprland / Wayland Multi-Monitor Spike (Completed)

**Goal**: Verify every Wayland-specific assumption early before writing editor logic.

- [x] Replace `Cargo.toml` dependencies with `iced` (`wgpu`, `canvas`, `image`, `smol`, `wayland`, `advanced`), `iced_exwlshell` (`macros` only), `libwayshot`, `tiny-skia`, `image`, `wl-clipboard-rs`, plus `[profile.dev.package."*"] opt-level = 3`.
- [x] Implement `platform::capture_wlr` to capture all connected monitors in parallel via `libwayshot` with logical rects, physical sizes, and scales.
- [x] Implement `platform::shell_wl` using `iced_exwlshell` daemon mode to spawn **one** fullscreen `Layer::Overlay` surface per monitor displaying its frozen screenshot.
- [x] **Verified on Hyprland multi-monitor setup**:
  - Instant freeze across all monitors (solved `iced_wgpu` >2MB async texture upload redraw gap).
  - Smooth GPU-accelerated cross-monitor dragging (`wgpu`) with accurate cross-monitor mouse release.
  - Clean exit on `Esc`.

---

## Milestone 1 — Cross-Monitor Selection & Clipboard Export (`Ctrl+C`) (Completed)

**Goal**: Usable end-to-end screenshot tool without annotations yet.

- [x] Add `geometry.rs` (global/local coordinate transforms, rect normalization, clamping, handle hit-testing).
- [x] Add `selection.rs` (initial drag creation, 8-handle resize with flip handling, move-by-drag).
- [x] Render dark scrim outside selection, bright selection interior, crisp border, resize handles, and live `W × H` badge across all monitors.
- [x] Implement `export.rs` multi-monitor pixel stitching (respecting mixed DPI scales).
- [x] Implement `platform::clipboard_wl` + `--serve-clipboard` child mode using `wl-clipboard-rs`.
- [x] Wire `Ctrl+C` -> stitch & encode PNG -> copy to clipboard -> exit cleanly (verified on Hyprland).

---

## Milestone 2 — Annotation Engine & Floating Toolbar (v1 Complete) (Completed)

**Goal**: Full Flameshot-style annotation experience.

- [x] Implement `annotations/mod.rs` and `annotations/shapes.rs`:
  - `Freehand`, `Line`, `Arrow`, `Rect`, `Ellipse`
  - `Style { color, stroke_width }`
  - `Undo` / `Redo` stacks
- [x] Render live annotations in `ui/canvas.rs` (including live draft preview while dragging).
- [x] Rasterize committed annotations in `export.rs` with `tiny-skia` using the shared geometry helpers so preview and exported PNG match cleanly.
- [x] Build `ui/toolbar.rs` & `ui/icons.rs`: vector icon buttons with hover tooltips, color swatches, stroke size controls, undo/redo, copy/cancel buttons.
- [x] Implement multi-monitor-safe floating toolbar positioning and clamping (rendered only on the anchor monitor).
- [x] Wire all keyboard shortcuts (`Ctrl+Z`, `Ctrl+Shift+Z`/`Ctrl+Y`, tool hotkeys `V/P/A/L/R/O`).

---

## Milestone 3 — Polish & Hyprland Ergonomics (Completed)

- [x] Cursor shape feedback (crosshair while selecting/drawing, directional resize cursors on handles, grab cursor when moving selection).
- [x] `Shift` constraints (square/circle/45° line snap) and live scroll-wheel stroke-width adjustment (including while actively drawing).
- [x] Separate test suite under `tests/` and workspace rules in `AGENTS.md`.
- [x] Add Hyprland config snippet (`bind` + `layerrule`) to `README.md`.

---

## Milestone 4 — KDE Plasma Wayland

- [x] Capture through KWin's `ScreenShot2` D-Bus API in `platform::capture_kwin`, selected via `XDG_CURRENT_DESKTOP`.
- [x] Install a desktop entry granting screenshot access on older Plasma 6 versions.
- [x] Verify on a real Plasma 6.8 desktop.
- [ ] Verify rotated and HDR outputs, and older Plasma 6 versions.

---

## Milestone 5 — v0.3.0 Tools & Output

- [x] Save to file (`Ctrl+S`).
- [ ] Blur / pixelate tool.
- [ ] Text tool.
- [ ] Numbered step badges.
- [ ] Unique app icon, replacing the generic `applets-screenshooter` theme icon (desktop entry, `APP_ICON` in `platform/notify.rs`, `install.sh`).

---

## Future Extensions (Post-v1)

Because annotations and platform seams stay decoupled, these can be added incrementally without rewrites:

- **More tools**: Text annotations, Blur / Pixelate redaction, Highlighter (translucent stroke), Numbered step badges, Fill toggle.
- **More outputs**: Configurable output directory/filename template, CLI flags (`--output`, `--delay`).
- **Broader Wayland**: Add an `xdg-desktop-portal` capture fallback and a non-layer-shell overlay in `platform/` for GNOME.
- **X11 / Windows**: Add `xcap` capture + `arboard` clipboard + standard `iced::daemon` fullscreen overlay backend in `platform/`.
