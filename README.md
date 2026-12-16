# jscdShot

A lightweight, Flameshot-inspired screenshot and quick-annotation tool written in Rust, built for **Hyprland** and **KDE Plasma** (Wayland) multi-monitor setups (including mixed resolutions, orientations, and DPI scales).

## What It Does

1. Launch `jscdShot` (e.g., via a compositor keybind) — **all monitors freeze immediately**.
2. Click and drag to select a capture region, including **across multiple monitors**.
3. Adjust the selection freely (move or resize via 8 handles) while annotating with a compact **Split Dual-Pill** toolbar:
   - **Tools**: Move, Freehand Pen, Arrow, Line, Rectangle, Circle/Ellipse, Blur (stroke width sets its strength, from light pixelation to a heavy smooth blur), Text (handwriting font in hand-drawn mode), Numbered badges
   - **Styles**: 8 preset colors, adjustable stroke width (`1–32px`), Undo/Redo
   - **Excalidraw-style Hand-Drawn Mode (`S`, on by default)**: Toggle between clean vectors and sketchy double-pass shapes + velocity-sensitive calligraphic freehand ink
4. Press **`Ctrl+C`** to composite the cropped, annotated PNG into the Wayland clipboard and exit immediately (a tiny background helper keeps the image pasteable until another app overwrites the clipboard).
5. Or press **`Ctrl+S`** to save it as a PNG in `Pictures/Screenshots` and exit. Click the notification to open the folder.
6. Press **`Esc`** at any time to cancel and exit.

## Where It Works (and Where It Doesn't)

### Supported
- **Hyprland** *(primary tested target — including multi-monitor setups with different sizes/scales)*
- **KDE Plasma 6 on Wayland** *(tested on 6.8; captures through KWin's `ScreenShot2` D-Bus API)*
- Other wlroots-compatible Wayland compositors implementing `zwlr_layer_shell_v1`, `zwlr_screencopy_manager_v1` (or `ext-image-copy-capture`), and `zwlr_data_control_v1` / `ext-data-control` (such as Sway, River, Niri, Wayfire)

### Not Currently Supported
- **GNOME on Wayland** (does not expose `wlr-layer-shell` / `wlr-screencopy`)
- **X11**, **Windows**, and **macOS** *(platform-specific code is isolated in `src/platform/` for future ports)*

## Current Limitations

- **No configuration yet**: the save folder and file name are fixed, and there are no CLI flags or config file.
- **Basic toolset**: Highlighter, and post-draw shape editing are not implemented yet.
- **GPU renderer**: Uses `wgpu` for smooth multi-monitor overlays, so a working Vulkan or OpenGL driver is required.
- **Prebuilt binaries**: GitHub Releases currently publish Linux `x86_64` binaries only; other Linux architectures need to build from source.

## Dependencies

### Runtime (prebuilt binary)
- Linux Wayland session (Hyprland, KDE Plasma, or a wlroots compositor)
- Standard system libraries: `wayland`, `libxkbcommon`, and Vulkan/OpenGL drivers
- No external screenshot or clipboard CLI tools (`grim`, `slurp`, `wl-copy`) are required

### Building from source
- Rust toolchain (`cargo`, Rust 2024 edition) and `git`
- System dev libraries:
  - **Arch Linux**: `base-devel wayland libxkbcommon pkgconf`
  - **Fedora**: `gcc wayland-devel libxkbcommon-devel pkgconf-pkg-config`
  - **Debian / Ubuntu**: `build-essential libwayland-dev libxkbcommon-dev pkg-config`

## Installation

### One-Liner (`curl`)

```sh
curl -fsSL https://raw.githubusercontent.com/kotakitamaru/jscdShot/main/install.sh | sh
```

Downloads the latest prebuilt `x86_64` Linux binary into `~/.local/bin/jscdShot` (no Rust toolchain required) and adds a `jscdShot.desktop` entry. On unsupported architectures it exits cleanly and points you to the source build steps below. Set `INSTALL_DIR=/path/to/bin` to customize the destination.

### Build from Source

```sh
git clone https://github.com/kotakitamaru/jscdShot.git
cd jscdShot
cargo build --release --locked
install -Dm755 target/release/jscdShot ~/.local/bin/jscdShot
```

On KDE Plasma, also add the desktop entry from [KDE Plasma Setup](#kde-plasma-setup).

## Hyprland Setup

Add to `hyprland.conf`:

```ini
# Disable layer animation so the screen freeze appears instantaneously (Hyprland >= 0.53)
layerrule = no_anim on, match:namespace ^jscdShot$

# Example keybind
bind = , Print, exec, ~/.local/bin/jscdShot
```

## KDE Plasma Setup

`install.sh` creates the desktop entry for you. If you built from source, add it manually. Older Plasma 6 versions deny screenshot access without it:

```sh
mkdir -p ~/.local/share/applications
cat > ~/.local/share/applications/jscdShot.desktop <<EOF
[Desktop Entry]
Type=Application
Name=jscdShot
Comment=Screenshot and annotation tool
Exec=$HOME/.local/bin/jscdShot
Icon=applets-screenshooter
Categories=Utility;
StartupNotify=false
X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2
EOF
```

`Exec` must be the absolute path of the installed binary.

To bind a key, open **System Settings → Keyboard → Shortcuts**, add jscdShot as an application, and assign a shortcut. `Print` belongs to Spectacle by default, so reassign it there first if you want to use it.

## Shortcuts

All shortcuts match physical key positions, so they work identically on non-Latin keyboard layouts (e.g. Ukrainian).

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+C` | Copy annotated selection to clipboard & exit |
| `Ctrl+S` | Save annotated selection to `Pictures/Screenshots` & exit |
| `Esc` | Cancel & exit |
| `Ctrl+Z` / `Ctrl+Shift+Z` or `Ctrl+Y` | Undo / Redo |
| `V` `P` `A` `L` `R` `O` `B` `T` `N` | Move, Pen, Arrow, Line, Rectangle, Circle, Blur, Text, Number |
| `Esc` or click elsewhere *(while typing)* | Finish the text; `Enter` adds a line |
| `S` | Toggle Excalidraw hand-drawn style |
| `Shift` *(hold)* | Snap Line/Arrow to 45°, Rect/Circle to square/circle |
| `Alt` + left-drag | Move the selection with any tool active |
| `Alt` + right-drag | Resize the selection from the nearest side or corner |
| `Scroll Wheel` | Adjust stroke width (including while actively drawing) |

## Documentation & License

- [Architecture & Wayland Design](docs/ARCHITECTURE.md)
- [UX & Controls Specification](docs/UX_AND_CONTROLS.md)
- [Implementation Roadmap](docs/ROADMAP.md)
- Licensed under the [MIT License](LICENSE). The bundled Pangolin and Fira Sans fonts use the [SIL Open Font License](assets/fonts/).
