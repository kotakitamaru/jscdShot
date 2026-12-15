# jscdShot

A lightweight, Flameshot-inspired screenshot and quick-annotation tool written in Rust, designed first for **Hyprland** multi-monitor setups (including mixed resolutions, orientations, and DPI scales) with clean seams for broader Wayland, X11, and Windows support later.

## Core Workflow

1. Trigger `jscdShot` (e.g., via a Hyprland keybind).
2. **All monitors freeze immediately**, displaying a full-screen overlay across every output.
3. Click and drag to select a capture rectangle — including **across multiple monitors**.
4. Once a rectangle is selected, a compact **Split Dual-Pill** floating toolbar appears around the selection.
5. Adjust the selection (move or resize handles) and draw annotations (freehand, arrow, line, rectangle, circle, colors, stroke size, undo/redo, clean or Excalidraw-style hand-drawn mode via `S`).
6. Press **`Ctrl+C`** to composite the cropped, annotated image and copy it to the clipboard, then exit immediately (while keeping the clipboard content alive).
7. Press **`Esc`** at any time to cancel and exit.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/kotakitamaru/jscdShot/main/install.sh | sh
```

Installs the latest prebuilt `x86_64` Linux binary to `~/.local/bin/jscdShot` (or falls back to building from source with `cargo` if needed). Override the destination with `INSTALL_DIR=/custom/bin`.

### Build from Source

```sh
git clone https://github.com/kotakitamaru/jscdShot.git
cd jscdShot
cargo build --release
```

## Hyprland Setup

Add to `hyprland.conf`:

```ini
# Disable layer animation so screen freeze appears instantaneously (Hyprland >= 0.53)
layerrule = no_anim on, match:namespace ^jscdShot$

# Example keybind
bind = , Print, exec, ~/.local/bin/jscdShot
```

## Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+C` | Copy annotated selection to clipboard & exit |
| `Esc` | Cancel & exit |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `V` `P` `A` `L` `R` `O` | Move, Pen, Arrow, Line, Rectangle, Circle |
| `S` | Toggle Excalidraw hand-drawn style |
| `Shift` *(hold)* | Snap Line/Arrow to 45°, Rect/Circle to square/circle |
| `Scroll Wheel` | Adjust stroke width (including while actively drawing) |

## Documentation

- [Architecture & Wayland Design](docs/ARCHITECTURE.md)
- [UX & Controls Specification](docs/UX_AND_CONTROLS.md)
- [Implementation Roadmap](docs/ROADMAP.md)
