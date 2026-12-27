# SVG Rendering

> [!abstract]
> Icon Picker draws SVGs with resvg, never lets an SVG load anything outside itself, and always copies what it draws into the folder as an ordinary `folder-icon.ico`. The same renderer draws SVG candidates, the built-in icons and every icon made in the builder.

## Renderer Choice

resvg is a Rust library that draws static SVGs by itself, without Windows' or the web view's help. It was compared with Edge's drawing, and with that of Svg.Skia, which versions up to 0.4.0 used, on several thousand distinct SVGs from a real PC. A drawing counts as different when more than 2% of its pixels match neither Edge's pixel nor anything between that pixel's neighbors.

| Differ from Edge | resvg, with the cleaning below | Svg.Skia |
| --- | --- | --- |
| At 256 px | 22 | 46 |
| At 32 px | 19 | 41 |

By itself, resvg draws CSS variables (`var(--name)`) and wide colors (`color(display-p3 …)`) in black, so `svg_css.rs` rewrites both into what it reads. Some of the differences left aren't errors: animations caught at another moment, and files without a namespace, which Edge refuses.

## Nothing Loaded From Outside

A folder search never starts a download, and the elevated helper re-renders the sources it is handed with admin rights, so an SVG must never reach another file or the network. With its default settings, resvg opens linked pictures from disk. Two layers stop that:

1. **The renderer's own switches**, on every render: `render_svg` never opens a linked picture, and draws an embedded one only when it is a PNG, JPEG, GIF or WebP. An SVG inside the SVG is left out, since it wouldn't have been cleaned.
2. **Cleaning the XML** before resvg sees it (`SvgFile`): `href` and `xlink:href` values that aren't `#…` or `data:`, every `url()` that isn't `#…`, `<?xml-stylesheet?>` instructions, `<script>` elements, `on…` attributes, `@import` and `@font-face` rules, and the DOCTYPE, whose entities are expanded first with no resolver and a size cap.

Links, `url()` references and stylesheets each have a test pointing at a real file whose content would change the pixels if it were loaded; fonts, scripts, event handlers and the DOCTYPE are checked on the cleaned XML.

resvg draws nested elements and same-file references (`<use>`, patterns, gradients) recursively, so `SvgFile` refuses a document deeper than 256 levels or drawing more than 100,000 elements once references are expanded, and treats a reference loop the same way. Such a file counts as unreadable: a deeply nested SVG would otherwise overflow the stack, which ends the process, and a few chained `<use>` take minutes and gigabytes.

## Failures Stay Contained

`SvgFile` and `render_svg` report every failure per file as a result (unreadable, or nothing visible drawn), so no SVG can stop a folder search, a batch scan, a preview or the elevated helper. An SVG that draws nothing fails to apply with its own reason ("the SVG can't be read, or draws nothing") rather than giving an invisible icon.

## SVGs Among a Folder's Candidates

1. **Size**: an SVG is sharp at any size, so it reports its viewBox scaled to 1,024 px on its longest side. A square SVG therefore counts as 256 px or more and ranks with the sharpest square pictures, always after executables and `.ico` files of 48 px or more.
2. **Cheap search**: the search reads only the root element's viewBox, width and height, skips SVGs over 1 MB, and opens at most 100 per folder, listed after pictures of the same name rank. Apps carry hundreds of interface SVGs, which would otherwise take the inspection slots and the time.
3. **Checked where seen**: whether an SVG draws anything (sprite sheets, SVG fonts and templates waiting for a color draw nothing) is only known by drawing it, so only the vectors among the first 50 candidates, the picker's first page, are drawn once at 64 px and dropped when empty.
4. **Effect**: across several hundred real game and app folders, no top pick changed, and searches took 5 to 13% longer in total, at most about 0.4 s more for folders full of interface SVGs.

## Colors

An SVG counts as drawn in one color when every fairly opaque pixel of a 64 px render has the same color within a small tolerance; one that draws nothing yet counts too, so templates come back once colored. Recoloring edits the XML: every solid paint in `fill`, `stroke`, `stop-color`, `flood-color` and `color` attributes, in `style=""` and in `<style>` rules becomes the chosen color, `none`, `transparent`, `inherit` and `url()` stay, and the root gets the color and a fill. Two-tone icons (white details on a color) count as several colors, so recoloring never erases their details, and so does any SVG with a mask, whose own black and white paints decide what shows.

## Built Icons Are Always Copied

Explorer can only show an `.ico`, `.exe` or `.dll` through `IconResource`, never an SVG or a recipe, so whatever the builder makes reaches a folder as a finished `.ico`: a saved icon's `icon.ico` in `%LocalAppData%\Icon Picker\My icons\<id>\`, or an unsaved one in `%LocalAppData%\Icon Picker\Built\` (deleted after a day). Both are marked as built (`IconSource`'s `is_app_data`), so they are copied as `folder-icon.ico` even under the Link setting and even into a folder that holds the app's data, Remove and the script treat them like any other copy, and the elevated helper needs nothing new. Editing a saved icon doesn't change folders already using it, since each holds its own copy.

## Built-In Icons

The built-in icons are Microsoft's Fluent UI System Icons (MIT), kept as `icon-picker\assets\FluentIcons.zip` with their license beside it, and built into the program. `Scripts\Build-FluentIconLibrary.ps1` makes the zip: the SVGs come from the npm package `@fluentui/svg-icons`, the names, descriptions and keywords from the `metadata.json` files of github.com/microsoft/fluentui-system-icons (a shallow, blobless, sparse clone), and each icon keeps its largest size in its regular and filled styles. The zip holds `index.json` and `icons/<id>_<style>.svg`.
