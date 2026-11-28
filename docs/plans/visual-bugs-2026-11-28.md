# Visual bugs found in the live app (2026-11-28)

Found by walking the Editor panels in the running desktop build. Fix one at a time.

| # | Where | Bug | Status |
|---|---|---|---|
| 1 | Editor top bar | Native "No colour" `<select>` doesn't match the other controls | Fixed (370acfe7) |
| 2 | Editor tool rail | Light, Texture and Crop icons are drawn in the accent red even when unselected; Look, Colour, Masks and Metadata are white | Open |
| 3 | Editor top bar, zoom slider | A stray dot floats above the slider thumb | Open: check whether it's an intended 100% marker |
| 4 | Texture panel | The sub-tab row wraps to two lines (Grain / Artifacts / Effects) | Open |
| 5 | Crop panel | "Crop" and "Apply to all photos" look like text fields (grey box, left-aligned text), not buttons | Open |
| 6 | Texture › Noise Reduction | The Off / Fast / High segmented control uses literal "\|" characters as separators | Open |
| 7 | Library / Editor top bar | The activity chip changes width and pushes buttons around | In progress (corner indicator) |
