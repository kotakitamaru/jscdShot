# jscdShot

A lightweight, Flameshot-inspired screenshot and quick-annotation tool written in Rust, designed first for **Hyprland** multi-monitor setups (including mixed resolutions, orientations, and DPI scales) with clean seams for broader Wayland, X11, and Windows support later.

## Core Workflow

1. Trigger `jscdShot` (e.g., via a Hyprland keybind).
2. **All monitors freeze immediately**, displaying a full-screen overlay across every output.
3. Click and drag to select a capture rectangle — including **across multiple monitors**.
4. Once a rectangle is selected, a compact **floating drawing toolbar** appears beside the selection.
5. Adjust the selection (move or resize handles) and draw annotations (freehand, arrow, line, rectangle, ellipse, color, stroke size, undo/redo) freely.
6. Press **`Ctrl+C`** to composite the cropped, annotated image and copy it to the clipboard, then exit immediately (while keeping the clipboard content alive).
7. Press **`Esc`** at any time to cancel and exit.

## Hyprland Setup

Build a release binary (`cargo build --release`) and optionally add to `hyprland.conf`:

```ini
# Disable layer animation so screen freeze appears instantaneously (Hyprland >= 0.53)
layerrule = no_anim on, match:namespace ^jscdShot$

# Example keybind
bind = , Print, exec, /path/to/jscdShot/target/release/jscdShot
```

## Documentation

- [Architecture & Wayland Design](docs/ARCHITECTURE.md) — module layout, crate choices, multi-monitor coordinate math, screen freeze & clipboard mechanics, and extensibility design.
- [UX & Controls Specification](docs/UX_AND_CONTROLS.md) — interaction state machine, selection editing, annotation tools, toolbar placement, and keyboard shortcuts.
- [Implementation Roadmap](docs/ROADMAP.md) — milestone plan starting with a Hyprland/Wayland feasibility spike before building out the full editor.

## Design Principles

- **Lightweight & responsive**: GPU-accelerated `iced` (`wgpu`) overlays for silky-smooth multi-monitor dragging paired with fast parallel screen capture and pure-Rust `tiny-skia` PNG export.
- **Simple, flat code**: Avoid unnecessary abstractions; keep only thin platform boundaries for capture, clipboard, and windowing.
- **Easy to extend**: Annotations and tools are simple data + geometry so adding new tools (text, blur, numbering, save-to-file, etc.) stays straightforward.
