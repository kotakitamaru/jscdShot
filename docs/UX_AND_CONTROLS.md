# UX & Controls Specification

## 1. Interaction State Machine

The overlay lifecycle has three simple states:

```text
  [Launch] --> capture all monitors --> spawn overlays
      |
      v
  (1) Selecting        All screens dimmed; click + drag creates selection rect.
      |                (Esc exits immediately)
      | mouse release (width >= 4px && height >= 4px)
      v
  (2) Editing          Selection bright, outside dimmed, 8 resize handles visible,
      |                floating drawing toolbar appears beside the selection.
      |                User can modify the rectangle OR draw annotations freely.
      |
      | Ctrl+C (or Copy button)
      v
  (3) Export & Exit    Composite selection + annotations -> PNG -> Wayland clipboard -> exit.
```

---

## 2. Selection Rectangle Behavior

### Initial Selection (`Selecting` state)
- All monitors are overlaid with a dark translucent scrim (`rgba(0, 0, 0, 0.45)`).
- Left-click + drag starts a rectangle from `anchor` to `cursor` in **global logical coordinates**, crossing monitor seams freely.
- Releasing with a tiny accidental click (`w < 4` or `h < 4`) discards the draft and stays in `Selecting`.
- Show a small live dimension badge (e.g., `842 × 416`) near the corner of the selection.

### Modifying the Selection (`Editing` state)
The user must be able to keep adjusting the capture rectangle at any time until pressing `Ctrl+C`:

- **8 Resize Handles**: 4 corners (`NW`, `NE`, `SW`, `SE`) + 4 edge midpoints (`N`, `S`, `E`, `W`), rendered as small circles/squares along the selection border with generous hit-test radius (~8px).
  - Dragging a handle past the opposite edge cleanly flips/normalizes the rectangle instead of collapsing or inverting.
- **Move Selection**:
  - When **Select / Move mode** is active (default right after creating the rectangle, OR whenever dragging on the selection border outside handles), dragging inside the selection translates the rectangle across monitors.
  - When a **drawing tool** is active:
    - Dragging **anywhere** (inside or outside the selection) draws with the active tool (useful when starting arrows/boxes from outside the crop or expanding the selection later).
    - Dragging any of the **8 resize handles** still resizes the selection immediately (just like Flameshot — no need to switch tools just to tweak an edge!).
- **Modifier Drags** (work with any tool, from anywhere on screen):
  - `Alt` + left-drag moves the selection.
  - `Alt` + right-drag resizes it from the nearest side or corner. On a 3x3 grid over the selection, the outer cells pick their side or corner and the center cell picks the nearest corner. The border moves with the pointer instead of jumping to it.
- **Annotations stay anchored to global screen coordinates**: Resizing the selection reveals/clips more or less of the frozen screen and any annotations already drawn, without shifting or distorting existing strokes.

---

## 3. Drawing Tools (v1)

All tools draw inside the global logical coordinate space using the current `Style { color, stroke_width }`:

| Tool | Interaction | Visual Details |
| :--- | :--- | :--- |
| **Select / Move** *(default after initial drag)* | Drag inside selection to move rect; drag handles to resize. | Standard move / resize cursors. |
| **Freehand Brush** | Click + drag records smoothed polyline points; release commits. | Round line caps and joins; minimum point spacing (~2px) to keep strokes smooth and lightweight. |
| **Arrow** | Click start point, drag to end point (arrowhead at `end`). | Straight shaft + filled/stroked triangular arrowhead scaled proportionally to `stroke_width`. |
| **Line** | Click start point, drag to end point. | Straight segment with round caps. Holding `Shift` snaps to 45° increments (nice-to-have). |
| **Rectangle** | Click corner, drag opposite corner. | Crisp stroked outline (non-filled in v1). Holding `Shift` constrains to square. |
| **Circle / Ellipse** | Click bounding-box corner, drag opposite corner. | Stroked ellipse inscribed in the dragged box. Holding `Shift` constrains to circle. |
| **Blur** | Click corner, drag opposite corner. `Shift` constrains to square. | Stroke width sets the strength, from small hard pixels (thin, for normal text) to a heavy smooth blur (thick, for large headings). Always applied to the screenshot beneath all other annotations. |
| **Text** | Click to place the cursor, then type. `Enter` adds a line, `Esc` or a click elsewhere finishes. Only `Ctrl` shortcuts stay active while typing. | Stroke width sets the size. Pangolin (handwriting) in hand-drawn mode, Fira Sans otherwise. |
| **Number** | Click to place the next number; drag before releasing to adjust its position. Undo frees the last number. | Filled circle in the chosen color with a contrasting digit. Stroke width sets the size. |

### Shared Controls
- **Color Palette**: Compact row of 6–8 high-contrast preset swatches (e.g., Red `#FF3B30`, Orange `#FF9500`, Yellow `#FFCC00`, Green `#34C759`, Cyan `#00C7BE`, Blue `#007AFF`, White `#FFFFFF`, Black `#1C1C1E`), with active swatch highlighted.
- **Stroke Size**: Compact selector (e.g., S / M / L presets like `2px`, `4px`, `8px`, plus mouse-wheel adjustment while a drawing tool is active).
- **Undo / Redo**: Buttons + keyboard shortcuts to step backwards/forwards through committed annotations.
- **Copy (`Ctrl+C`) & Cancel (`Esc`)**: Optional compact action buttons at the end of the toolbar for mouse-only use.

---

## 4. Floating Toolbar Placement (Multi-Monitor Safe)

Because monitors can have different sizes and offsets (creating non-rectangular virtual desktops with dead corners), the toolbar must never appear in an invisible region:

1. **Anchor Monitor**: Pick the monitor that contains the bottom-right corner of `selection` (fallback: the monitor with the largest overlap area with `selection`).
2. **Preferred Position**: Centered horizontally below the selection's visible portion on that monitor, with an `8px` gap.
3. **Edge Clamping**:
   - If there isn't enough room below the selection on that monitor, place it **above** the selection.
   - If the selection covers nearly the full monitor height, place it **inside** the bottom edge of the selection.
   - Clamp horizontally within `[margin, monitor.width - toolbar.width - margin]`.
4. **Render Only Once**: Only the chosen anchor monitor renders the toolbar widget; other monitors render only the frozen canvas + scrim + selection/annotations.

---

## 5. Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + C` | Export cropped & annotated PNG to clipboard and exit |
| `Ctrl + S` | Save cropped & annotated PNG to `Pictures/Screenshots` and exit; clicking the notification opens the folder |
| `Esc` | Cancel screenshot and exit immediately |
| `Ctrl + Z` | Undo last annotation |
| `Ctrl + Shift + Z` or `Ctrl + Y` | Redo undone annotation |
| `V` | Select / Move tool |
| `P` | Freehand brush |
| `A` | Arrow tool |
| `L` | Line tool |
| `R` | Rectangle tool |
| `O` | Circle / Ellipse tool |
| `B` | Blur tool |
| `T` | Text tool |
| `N` | Numbered badge tool |
| `Alt` + left-drag | Move the selection with any tool active |
| `Alt` + right-drag | Resize the selection from the nearest side or corner |
| `Scroll Wheel` *(optional)* | Adjust stroke width when a drawing tool is active |
