# Layers

Content placed at a position on the page, under or over the layout: shapes, text, images and barcodes at coordinates.

## Layers

`<layer>` is fixed content on the page: shapes, text, images and barcodes, each at the position and size it is given. Use it for watermarks, stamps, page numbers, running heads, page borders, letterhead and backgrounds that reach the edge. A layer is a child of the section, beside its layout, and is painted in the order it is written (see [Section](document.md#section)).

- Coordinates have a **top-left origin, y down**, in `pt`, `mm` or `in`, relative to the **full page**. A negative `x` or `y` is an offset from an anchor.
- A layer ignores the layout's margin. To put a header or footer inside the margins, taking up space, use a `<region>`. To put it on the page, taking up none, use a layer.
- Layers cannot nest, and hold no flow elements. Text in a layer is a `<text-at>`, an image an `<img-at>` and a barcode a `<barcode-at>`: a `<text>`, `<img>` or `<barcode>` there is an error that says what to write.
- Each number that places, sizes or draws something in a layer is 1,000,000 at most, either side of zero, as it is written, a length counted in points (1,000,000pt is about 350 m): each element's position and size, `radius`, `stroke-width`, `stroke-dash` and `shadow` offsets, a line's ends, each number of a path's data (a relative one as written, whatever point it reaches), the layer's `clip` and each number of its `transform`, a factor of `scale` or `matrix` too. A rotation's angle has no limit, and a `text-at`'s text attributes, such as `font-size`, are read as a `<text>`'s are. Past it is an error that names the element and the number: `<rect> at line 3, col 5: x '2000000' is past the limit of 1,000,000pt a layer takes, either side of zero`, or in a tree built with `L` `rect: x '2000000' is past …`.

```xml
<section>
    <layer page="each">
        <!-- under the layout -->
    </layer>
    <layout margin="40pt"> … </layout>
    <layer page="last">
        <!-- over the layout -->
    </layer>
</section>
```

### Layer attributes

| Attribute | Values |
|---|---|
| `page` | `PageScope`: `each` `first` `last` `odd` `even` `1-3` `1,3-5` (default `each`). `odd` and `even` follow the printed page number; `first`, `last` and ranges count the section's own pages |
| `opacity` | 0–1, applied to everything in the layer as one. `0` draws nothing |
| `transform` | SVG-compatible: `translate(x)` or `translate(x, y)`, `scale(s)` or `scale(sx, sy)`, `rotate(deg)` (around the page's top-left corner) or `rotate(deg, cx, cy)`, `matrix(a, b, c, d, e, f)`, with plain numbers in points. Any other form, a number with a unit and two transforms in one are an error that names it (`invalid transform 'translate(10pt 20pt)': '10pt' is not a number…`): write two as one `matrix` |
| `clip` | `x y w h`, in points from the page's top-left corner: what the layer draws outside it is cut off |
| `font` `font-size` `color` | the defaults of the `text-at` in the layer that sets none of its own (the document's font, 11pt and the `text` colour otherwise) |
| `data-if` `data-if-not` | draw the layer only when the value at the path is truthy / falsy |
| `alt` | in a PDF/UA document, what the layer shows: it is read as one figure at its place. Without it the layer is decoration (see [PDF/UA](standards.md#pdfua)) |
| `ocg` | `print` or `screen`: the layer and everything it draws show only in print or only on screen. Each element in a layer takes `ocg` too (see [Print and screen content](standards.md#print-and-screen-content)) |

The layer and the layout's boxes have `opacity`. On a shape or an `-at` element it is an error: to fade one element, put it in a layer of its own.

### Positioning

`x` and `y` place the element's **box**: its top-left corner, or with `anchor`, a signed offset from one of nine points of the page, where the box's matching point is placed. `anchor="bottom-right" x="-36pt" y="-36pt"` puts the box's bottom-right corner 36pt in from the page's, on any page size. Give `anchor`, or both `x` and `y`.

**Anchor values**: `top-left`, `top-center`, `top-right`, `center-left`, `center`, `center-right`, `bottom-left`, `bottom-center`, `bottom-right`.

A `line` and a `path` have no box and no anchor. A stroke is centred on a shape's outline, so half of `stroke-width` falls outside its box.

### Shapes

A layer's shapes sit at a place on the page. For a shape that takes room in the flow, as a status dot or a progress bar does, use the layout's [`<shape>`](layout.md#shape--rectangle-circle-or-ellipse-in-the-flow).

#### `<rect>`

`width` and `height` are required. `fill` is a colour or `gradient:name`, and `shadow` (`"x y color"`, with an optional opacity) draws a hard-edged copy under the shape, as on a box. A rect, a circle and an ellipse take `shadow`.

```xml
<rect x="50pt"   y="50pt"  width="200pt" height="100pt" fill="surface" stroke="primary" stroke-width="1pt" radius="4pt"/>
<rect x="50pt"   y="170pt" width="200pt" height="60pt" fill="surface-alt" shadow="3pt 3pt #000000 0.2"/>
<rect anchor="top-left"    width="595.28pt" height="8pt" fill="primary"/>
<rect anchor="bottom-left" width="595.28pt" height="4pt" fill="primary"/>
```

#### `<circle>` and `<ellipse>`

Placed by their box like a `rect`: the square of side `2r` for a circle, `2rx` × `2ry` for an ellipse. The centre is `r` further in, so to centre a circle on a point subtract the radius: `x = 100pt − r`. There is no `cx` or `cy`.

```xml
<circle x="60pt" y="60pt" r="40pt" fill="primary" stroke="#fff" stroke-width="2pt"/>
<circle anchor="center" r="60pt" fill="surface"/>
<ellipse x="120pt" y="110pt" rx="80pt" ry="40pt" fill="accent"/>
<ellipse anchor="top-center" rx="100pt" ry="30pt" stroke="primary" stroke-width="1pt"/>
```

#### `<line>`

```xml
<line x1="0pt" y1="40pt" x2="595.28pt" y2="40pt" stroke="#ddd" stroke-width="0.5pt"/>
<line x1="0pt" y1="0pt"  x2="595.28pt" y2="841.89pt" stroke="line-muted" stroke-dash="4 2" line-cap="round"/>
```

`line-cap`: `butt | round | square`

#### `<path>` — SVG-compatible

```xml
<path d="M 50 50 L 200 50 L 200 150 Z"
      fill="surface" stroke="primary" stroke-width="1pt" fill-rule="nonzero"/>
```

`fill` is a colour or `gradient:name`, which spans the path's bounding box.
`fill-rule`: `nonzero | evenodd`. `d` is SVG path data as a design tool
writes it, compact (`M10 20L30 40h20v-10c5 0 10 5 10 10z`) or spaced:
`M L H V C S Q T Z`, lowercase for numbers relative to the point before,
and the numbers are plain points with no unit. An arc (`A`, `a`) is an
error that names it, so draw arcs with `C` curves. Data that can't be read
is an error that names the character where it stops (`the path data can't
be read at character 6, at 'pt 100pt L 3': its numbers are plain, in
points, with no unit`).

### `<text-at>` — text at a position

The layout's text at a fixed place, with the same defaults, spans and attributes (`font`, `font-size`, `bold`, `color`, `align`, and `max-lines`, `ellipsis` and `line-height` as in `<text>`), plus a box. For what it sets none of itself it takes its layer's `font`, `font-size` and `color`.

| Attribute | Meaning |
|---|---|
| `width` | width of the box. Without it the text is one line at its natural width, and `align` has no effect |
| `max-lines` | the most lines drawn, default `1`. Above 1 it needs a `width` |
| `ellipsis` | end the last line drawn in an ellipsis when the text does not fit |
| `line-height` | distance between lines, as a factor of the font size: a number or a token. Default `1.2` (`m`) |

```xml
<text-at x="100pt" y="200pt" font-size="12pt" font="body" color="primary">Plain label</text-at>
<text-at anchor="top-center" y="20pt" font-size="20pt" font="heading" align="center" width="400pt">Page Title</text-at>
<text-at x="40pt" y="400pt" width="200pt" max-lines="3" ellipsis="true">A note kept to three lines, ending in an ellipsis when it is longer.</text-at>
<text-at x="40pt" y="60pt">Invoice <span color="primary" bold="true">#1042</span></text-at>
```

- With a `width`, a line past it is cut off (or ends in an ellipsis), and `max-lines` above 1 wraps the text within it, drawing whole lines only. The rest of the text is dropped.
- The box is its width by the lines drawn × `font-size` × `line-height`, so a text anchored at the bottom grows upwards as lines are added.
- `{page}` and `{pages}` are replaced: the page's number and how many pages its run has (see [Page numbers](document.md#page-numbers) under [Section](document.md#section)).
- A text cut off by the page edge is still in the PDF.
- Text whose length you can't control, such as text from data, belongs in the layout: in a layer it can lose its end without a warning.

### `<img-at>` — image at a position

The image must be declared in `<assets>`. It needs `width` or `height`: without either it is an error, since a fixed page's layout must not depend on the file's resolution. With one, the other follows the image's proportions. With both, they are a maximum: the image takes the largest size that fits with its own proportions, its box becomes that size, and `anchor` places it, so a logo anchored `top-right` hugs the corner.

```xml
<img-at name="logo" x="40pt"  y="40pt"   width="120pt"/>
<img-at name="logo" anchor="top-right" x="-40pt" y="20pt" width="80pt" height="28pt"/>
```

### `<barcode-at>` — barcode at a position

The layout barcode's attributes (`type`, `data`, `ec`, `hrt`, `rows`, `columns`, `check`, `color`, `background`), placed by `x`, `y` and `anchor`. It needs `width` or `height`, and fits like an image: never stretched, a QR code always square.

```xml
<barcode-at type="qr" data="https://lpdf.io" anchor="bottom-right" x="-36pt" y="-36pt" width="72pt"/>
<barcode-at type="code128" data="INV-2026-001" x="48pt" y="48pt" width="160pt" height="48pt" hrt="true"/>
<barcode-at type="pdf417" data="Ticket LPDF-2026-0042" x="48pt" y="120pt" width="220pt"/>
```

### Data in a layer

- `data-value` sets the text of a `text-at` and the data of a `barcode-at`. `data-if` and `data-if-not` work on `text-at`, `img-at`, `barcode-at` and on the `layer`, which switches the whole layer on or off (a DRAFT watermark while the status is draft). The shapes take none of them: put a shape that comes and goes in a layer with `data-if`.
- `data-source` is not allowed on a layer's elements: every copy would sit in the same place. A list from data belongs in the layout.
- A layer reads single values, and an array item by its index, `signers[0].name`.
- A layer drawn on several pages shows the same values on each. Only `{page}` and `{pages}` change.

### Common layer patterns

**Page header bar on every page:**

```xml
<layer page="each">
    <rect anchor="top-left" width="595.28pt" height="40pt" fill="primary"/>
    <img-at name="logo" anchor="top-left" x="24pt" y="8pt" height="24pt"/>
</layer>
```

**Watermark on all pages:**

```xml
<layer opacity="0.08">
    <text-at anchor="center" font-size="72pt" font="heading" color="primary">DRAFT</text-at>
</layer>
```

**Page-number footer (even/odd variants):** the number sits on the outer edge, right on odd pages and left on even ones. `odd` and `even` follow the printed number, so it stays on the outer edge in a section that starts on an even page.

```xml
<layer page="odd">
    <text-at anchor="bottom-right" x="-40pt" y="-20pt" font-size="9pt" color="text-muted">Page {page} of {pages}</text-at>
</layer>
<layer page="even">
    <text-at anchor="bottom-left" x="40pt" y="-20pt" font-size="9pt" color="text-muted">Page {page} of {pages}</text-at>
</layer>
```
