# Architecture

## Flow

1. `main.rs` captures every monitor before any window opens, so the screen looks frozen. Fonts, the GPU driver and the list of windows load in the background meanwhile.
2. `platform/shell_wl.rs` opens one fullscreen overlay per monitor. A Wayland surface cannot span monitors.
3. `AppState` (`app/mod.rs`) handles every event. All overlays draw the same state.
4. `render/export.rs` renders the selection to PNG, which goes to the clipboard or a file, and the app exits.

## Modules

```text
src/
├── main.rs          Entry point, also runs the background helpers
├── geometry.rs      Point, Rect and resize handles
├── color.rs         HSV and color codes
├── config.rs        Reading and writing the config file
├── capture.rs       MonitorCapture and stitching monitors into one image
├── save.rs          Writing screenshot files
├── app/
│   ├── mod.rs       AppState and AppEvent: everything the user can do
│   ├── selection.rs Creating, moving and resizing the selection
│   ├── keymap.rs    Actions and their shortcuts, which can be changed
│   ├── motion.rs    Animations of the bars, settings and shortcuts
│   ├── shortcuts.rs Turns key presses and mouse buttons into events
│   └── palette.rs   The colors to choose from, and changing them
├── annotations/
│   ├── mod.rs       Annotation and Style
│   ├── tool.rs      ToolKind: names, default keys and options
│   ├── store.rs     Drawing in progress, undo and redo
│   ├── paint.rs     Turns an annotation into shapes to draw
│   ├── shapes.rs    Paths for clean shapes, Shift constraints
│   ├── rough.rs     Paths for hand-drawn shapes
│   ├── freehand.rs  Pen outline that gets thinner with speed
│   ├── text.rs      Bundled fonts and text layout
│   └── badge.rs     Number badge size and colors
├── render/
│   ├── export.rs    Selection and annotations to PNG
│   ├── raster.rs    Draws shapes with tiny-skia
│   ├── blur.rs      Blur, shared by the preview and the export
│   └── shadow.rs    Soft shadows, shared by the preview and the export
├── ocr/
│   ├── mod.rs        Reader: reads the text in an image
│   ├── finder.rs     Finds lines of text
│   ├── recognizer.rs Reads one line with a language pack
│   ├── alphabet.rs   Decides which alphabet a word is in
│   ├── layout.rs     Puts the lines in order
│   ├── reveal.rs     Shows them one after another
│   └── pack.rs       The languages that can be downloaded
├── ui/
│   ├── mod.rs       Layers of one monitor's overlay
│   ├── canvas.rs    Scrim, selection and annotations; pointer input
│   ├── toolbar.rs   Tools bar and style bar
│   ├── settings.rs  Settings pane, which the style bar grows into
│   ├── text_panel.rs The text that was read, in place of the tools bar
│   ├── picker.rs    Color picker in the settings pane
│   ├── placement.rs Where the bars and the settings go
│   ├── icons.rs     Toolbar icons
│   └── theme.rs     Shared colors
└── platform/
    ├── mod.rs           Desktop detection, starts the background helpers
    ├── capture/
    │   ├── mod.rs       Captures all monitors at once
    │   ├── kwin.rs      KDE Plasma, through KWin's D-Bus API
    │   └── wlr.rs       Hyprland and other wlroots compositors
    ├── windows/
    │   ├── mod.rs       Lists visible windows, so that `W` + click can select one
    │   ├── kwin.rs      KDE Plasma, through a KWin script
    │   └── hyprland.rs  Hyprland, through its socket
    ├── clipboard_wl.rs  Clipboard helper
    ├── file_uri.rs      Paths to file:// addresses and back
    ├── folder_dialog.rs The system's folder dialog, through the desktop portal
    ├── gpu.rs           Picks and preloads the GPU driver
    ├── notify.rs        Notifications
    ├── packs.rs         Downloads language packs, reads text with them
    ├── shell_wl.rs      Overlay windows and keyboard input
    └── update.rs        Checks for and installs new versions
```

Only `platform/` talks to Wayland or D-Bus. Tests live in `tests/`. GitHub checks formatting, lint and tests on every push.

## Coordinates

Selection, annotations and pointer positions are always in **global logical coordinates**: the desktop layout as the compositor sees it. `MonitorCapture` converts to and from one monitor's local coordinates, so selections and drawings cross monitors without special cases.

Only the export works in pixels. It uses the highest scale among the selected monitors, so nothing is downscaled.

## Annotations

`paint::shapes_of` turns an annotation into a list of filled or stroked paths. The canvas and the export both draw that list and know nothing about individual tools, so the result always matches the preview.

Blur changes pixels instead of drawing paths, so it has its own code in `blur.rs` and is always painted beneath everything else.

Shadows are small blurred images made in `shadow.rs` from the same shapes. They are painted above blurs and beneath all shapes.

### Adding a tool

1. Add it to `ToolKind` (`tool.rs`) and `Annotation` (`mod.rs`).
2. Create and update it in `AnnotationStore` (`store.rs`).
3. Describe how it looks in `shapes_of` (`paint.rs`).
4. Give it an icon (`icons.rs`) and a place in `TOOL_GROUPS` (`toolbar.rs`).
5. Add it to `Action::ALL` (`keymap.rs`), so that its key works and can be changed.

## Reading text

`finder.rs` finds the lines of text with a small model that is part of the app. Several threads then read one line each. `layout.rs` puts them in order, and `reveal.rs` shows them from top to bottom, one at a time, even when several are ready at once. Closing the panel stops the reading. The models come from PaddleOCR and run in `rten`.

A language pack reads one alphabet and gets the others wrong, so with both installed, every word is read by the right one:

1. If the middle of the widest line is Latin, lines are read with the Latin pack, and the Cyrillic one only gets those with gaps or unsure letters.
2. Otherwise the Cyrillic pack goes first. Letters that only one alphabet has decide the alphabet of each word, and lookalike letters follow.
3. Latin words in a Cyrillic line are cut out and read again with the Latin pack.

## Background helpers

The app exits right after copying or saving, but some work must outlive it. It starts itself again with a flag:

- `--serve-clipboard`: on Wayland the clipboard content belongs to a running process. This one reads the image or text from stdin and exits when something else is copied.
- `--notify-saved <path>`: shows the notification and waits up to 10 minutes for a click that opens the folder.
- `--check-update`: looks up the newest release, offers it in a notification, and runs that release's `install.sh`. It starts at most once a day, and only if the desktop file written by `install.sh` points to this binary. In `~/.local/state/jscdShot`, `latest-version` holds the newest version found, and its modification time is the time of the last check. `skipped-update` holds the skipped version.
- `--install-update <version>`: the same installation, started from the settings pane. It finishes even if the app is closed meanwhile.
- `--install-language <name>`: downloads a language pack to `~/.local/share/jscdShot/languages` and checks its checksum. While it downloads, the file ends with `.part`. Deleting that file cancels the download.

An update replaces the binary while the app may still be open. Linux then reports a different path for it, so `platform::own_path` reads the path once at startup.

## Folder dialog

The overlay covers every window, including the system's folder dialog. While the dialog is open, `shell_wl.rs` moves the overlay below normal windows and gives up the keyboard, then takes both back.

## Workarounds

- **Loading every installed GPU driver** takes about 100 ms. `gpu.rs` keeps only the Vulkan drivers for the GPUs in the machine. If none of them works, the app restarts itself with all drivers and OpenGL. Setting `WGPU_BACKEND` or `VK_DRIVER_FILES` turns this selection off.
- **Textures over 2 MB** load asynchronously in `iced_wgpu`, and `iced_exwlshell` 0.21 ignores the redraw that follows. `shell_wl.rs` requests redraws until all screenshots are visible.
- **Holding a key** does nothing on KWin with `iced_exwlshell` 0.21, which ignores the "repeated" key events KWin sends. `shell_wl.rs` repeats held keys itself.
- **The clipboard in text fields** does not work by itself, because the app turns iced's clipboard off. `shell_wl.rs` handles `Ctrl+V` and reads the clipboard itself. The text panel also handles `Ctrl+C` and `Ctrl+X`.
- **Images in an iced canvas** render above its strokes, so blurs and shadows have a separate canvas underneath.
- **Canvas paths in iced** add a full-screen pass per layer, making animations slow on integrated GPUs. `icons.rs` renders each icon once to an image with `tiny-skia` and caches it.
- **Transparency** is blended in linear light by iced but in sRGB by the export. `canvas.rs` adjusts shadows so both look the same.
- **Releasing the button on another monitor** may come without a position. The last known one is used.
- **`linux-theme-detection`** stays disabled in `iced_exwlshell`, because it delays startup by about 200 ms.
- **KWin animates new overlays** up to at least 6.8. On KDE the overlay uses the namespace `utility`, a window type KWin does not animate.
- **Plasma 6.4 and older** only allow screenshots for apps whose desktop file asks for it. `install.sh` adds that file.

## Porting

A new platform needs its own capture, clipboard and overlay window in `platform/`. GNOME would need `xdg-desktop-portal` for capture and a different overlay, because it has no layer-shell.
