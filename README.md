# jscdShot

<img src="assets/jscdShot.svg" width="96" alt="">

A fast screenshot and annotation tool for Wayland, written in Rust. Works on **Hyprland** and **KDE Plasma**, including several monitors with different sizes and scales.

> **Note:** This is a personal project. I built it for my own use and share it as is, in case it's useful to you. It's mostly tested on my own setup. Bug reports and ideas are welcome, but I can't promise support.

## Usage

1. Start `jscdShot`, usually from a keyboard shortcut. All monitors freeze.
2. Drag to select an area, across monitors if you like. Adjust it at any time by its handles.
3. Draw on it with the tools below.
4. Press `Ctrl+C` to copy or `Ctrl+S` to save, and the app closes. `Esc` cancels.

Saved screenshots go to `Pictures/Screenshots`, or to the folder you choose in the settings. Click the notification to open the folder.

### Tools

| Key | Tool | |
| :--- | :--- | :--- |
| `V` | Move | Drag inside the selection to move it, or outside to select a new area |
| `P` | Pen | |
| `A` | Arrow | `Shift` snaps to 45° |
| `L` | Line | `Shift` snaps to 45° |
| `R` | Rectangle | `Shift` makes a square |
| `O` | Circle | `Shift` makes a perfect circle |
| `T` | Text | Click and type. `Enter` adds a line; `Esc` or a click elsewhere finishes |
| `N` | Number | Places 1, 2, 3… with each click |
| `B` | Blur | `Shift` makes a square |

The bar next to the selection sets the color, size, hand-drawn style, shadow and fill. Size means line width, text or number size, or blur strength, depending on the tool. Your choices are remembered between runs.

### Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+C` | Copy and exit |
| `Ctrl+S` | Save and exit |
| `Ctrl+T` | [Read the text](#copying-text) in the selection |
| `Esc` | Close the text or the settings, or cancel |
| `Ctrl+Z` | Undo |
| `Ctrl+Y` or `Ctrl+Shift+Z` | Redo |
| `S` | Switch between hand-drawn and clean style |
| `D` | Turn shadows on or off for new annotations |
| `F` | Fill new rectangles and circles, which also hides what is behind them |
| Scroll | Change the size |
| Arrow keys | Move the selection by 1 pixel, or by 10 with `Shift` |
| `Ctrl` + `,` | Open or close the settings |
| Hold `W` + click | Select the window under the pointer |
| `Alt` + left-drag | Move the selection with any tool |
| `Alt` + right-drag | Resize the selection from the nearest side or corner |

These are the default keys, and you can change them in the settings. Shortcuts follow key positions, so they also work on non-Latin layouts such as Ukrainian.

### Copying text

`Ctrl+T` reads the text in the selection and shows it line by line, where you can check and change it once it is all read. **Copy text** or `Ctrl+C` copies it and exits. With a part selected, `Ctrl+C` copies only that part. **Back** or `Esc` returns to the tools.

Add a language first, in the **Languages** tab of the settings:

- **Cyrillic**: Ukrainian, Bulgarian, Serbian, Kazakh and more
- **Latin**: English, German, Polish, French, Spanish and more

With both, they can be mixed, even in one line. Each is an 8 MB download from [Hugging Face](https://huggingface.co/PaddlePaddle), kept in `~/.local/share/jscdShot/languages`. Text is read on your computer, and the screenshot is not sent anywhere.

It reads the screenshot itself, without your drawings and blurs. Expect a wrong letter now and then, and check code, whose indentation is lost.

### Settings

Click the gear next to the selection, or press `Ctrl` + `,`. Click the screenshot to close them.

The **General** tab:

- **Colors**: select a color, then pick a new one or paste its code. Right-clicking a color next to the selection brings you here too.
- **Save folder**: type a path or choose a folder. An empty one means the default.

The **Shortcuts** tab lists every key, with a search. Click a key and press a new one. If another action uses it, the two swap. The arrow next to a changed key brings back the default. `Esc`, the arrow keys, scrolling and the mouse shortcuts cannot be changed.

The **Languages** tab adds and removes languages for [copying text](#copying-text).

The version is at the bottom of every tab, with a button to check for updates.

Everything is stored in `~/.config/jscdShot/config.toml`. Two options are only there:

- `animations = false` turns the animations off.
- `check_updates = false` turns [updates](#updates) off.

## Installation

```sh
curl -fsSL https://raw.githubusercontent.com/kotakitamaru/jscdShot/main/install.sh | sh
```

This installs the latest `x86_64` release to `~/.local/bin`, with an icon and a menu entry. Set `INSTALL_DIR` to install the binary elsewhere.

### Updates

Once a day, after you close the app, it asks GitHub for the newest version. If there is one, a notification lets you update, wait until tomorrow or skip that version. You can also check and update in the settings.

Only copies installed with `install.sh` check daily and can update themselves.

If you got jscdShot from somewhere else, such as a package manager that updates it, turn updates off in `~/.config/jscdShot/config.toml`:

```toml
check_updates = false
```

Then the app never looks for new versions or mentions them, and the settings have no button to check.

### Build from source

You need Rust, `git` and these packages:

- **Arch Linux**: `base-devel wayland libxkbcommon pkgconf`
- **Fedora**: `gcc wayland-devel libxkbcommon-devel pkgconf-pkg-config`
- **Debian / Ubuntu**: `build-essential libwayland-dev libxkbcommon-dev pkg-config`

```sh
git clone https://github.com/kotakitamaru/jscdShot.git
cd jscdShot
cargo build --release --locked
./install.sh --local
```

### Hyprland

Add to `hyprland.conf`:

```ini
# Freeze instantly, without a fade (Hyprland >= 0.53)
layerrule = no_anim on, match:namespace ^jscdShot$

bind = , Print, exec, ~/.local/bin/jscdShot
```

### KDE Plasma

Open **System Settings → Keyboard → Shortcuts**, add jscdShot as an application and assign a key. `Print` belongs to Spectacle by default, so free it there first if you want to use it.

## Compatibility

- **Hyprland** and **KDE Plasma 6** (tested on 6.8) are supported.
- **Other wlroots-style compositors**, such as Sway, River, Niri and Wayfire, should work but are not tested. `W` + click does not select windows there.
- **GNOME**, X11, Windows and macOS are not supported.

A working Vulkan or OpenGL driver is required. `grim`, `slurp` and `wl-copy` are not.

## Development

See [Architecture](docs/ARCHITECTURE.md) and [Roadmap](docs/ROADMAP.md).

Licensed under the [MIT License](LICENSE). The bundled Pangolin and Fira Sans fonts use the [SIL Open Font License](assets/fonts/). Text is read with models from [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), under the [Apache License 2.0](assets/ocr/PaddleOCR-LICENSE.txt).
