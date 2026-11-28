# Visual bugs found in the live app (2026-11-28)

Found by walking the Editor panels in the running desktop build. Fix one at a time.

| # | Where | Bug | Status |
|---|---|---|---|
| 1 | Editor top bar | Native "No colour" `<select>` doesn't match the other controls | Fixed (370acfe7) |
| 2 | Editor tool rail | Light, Texture and Crop icons are drawn in the accent red even when unselected; Look, Colour, Masks and Metadata are white | Not a bug: red marks a panel with active edits (`.fx-rail-btn.edited`) |
| 3 | Editor top bar, zoom slider | A stray dot floats above the slider thumb | Not a bug: every `.fx-slider` draws a dot at its default value (06-html.html `--sl-def-pct`) |
| 4 | Texture panel | The sub-tab row wraps to two lines (Grain / Artifacts / Effects) | By design: `#sk2-sub` is `flex-wrap:wrap`, so every tab stays visible without horizontal scrolling |
| 5 | Crop panel | "Crop" and "Apply to all photos" look like text fields (grey box, left-aligned text), not buttons | By design: the same full-width action style as Auto-enhance and Pick from photo |
| 6 | Texture › Noise Reduction | The Off / Fast / High segmented control uses literal "\|" characters as separators | By design: the design system's `data-k-segdiv=bar` divider; these are CSS bars, not text |
| 7 | Library / Editor top bar | The activity chip changes width and pushes buttons around | Fixed: fixed bottom-right corner (2ac5b521 + tidy-ups) |
| 8 | Studio | After a fresh launch, clicking a filmstrip photo doesn't load it; the preview stays on "Open a photo" | Couldn't reproduce: 3 attempts all loaded the photo with no JS errors. It was likely a stalled open while launch-time RAW caching was busy |
