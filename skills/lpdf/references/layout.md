# Layout boxes: column, row, grid, frame, shape, divider

The attributes every box shares, and the elements that arrange the others.

## Attributes every box shares

All layout elements share **BoxAttrs**: `font`, `font-size`, `gap`, `padding`, `height`, `background`, `border`, `radius`, `paginate` (see [Page breaks](document.md#page-breaks)), `debug`, `ocg` (see [Print and screen content](standards.md#print-and-screen-content)), plus data-binding attrs. The boxes (`column`, `row`, `grid`, `list`, `li`, `frame` and `td`) also take `color`, `opacity` and `shadow`:

- `height` is a length (`48pt`), a name from the `height` row of the tokens (`m`), `fill` or `full`. Any of them stops the box splitting across pages.
- `background` is a colour or `gradient:name`.
- `color` is the colour of the text inside. A `<text>` that sets none takes the nearest box's, else the `text` token (`#1a1a1a`). A divider or a barcode keeps its own colour. `font` and `font-size` are inherited the same way. `align` is not: on a box it places the children.
- `opacity` (0–1) fades the box and everything in it as one, so overlapping children do not show through each other. A box inside a faded box is faded further: 0.5 inside 0.5 is drawn at 0.25. Links stay clickable, a form field is not faded, and `0` draws nothing.
- `shadow="x y color"`, with an optional opacity after the colour (`"2pt 3pt #000000 0.2"`): a hard-edged copy of the box under it, moved right and down (negative is left and up), with the box's `radius`. There is no blur, and it takes no room in the layout: it can run into a margin or a neighbour, and later siblings paint over it. A box with no background shows it only outside the box. The box's own `opacity` fades box and shadow together.

```xml
<column padding="m" gap="xs" background="#1763cf" color="#ffffff" radius="m" shadow="3pt 3pt #000000 0.2">
    <text font-size="l">White on blue</text>
    <text>Every text in the card takes the white.</text>
    <text color="#ffd54f">Except one that sets its own.</text>
</column>
```

## `<column>` — children top to bottom

Children go top to bottom, each at the full width by default. The primary composition element. Splits across pages between children.

```xml
<column gap="m" padding="l" align="center" justify="between" width="xl">
    <text>Item 1</text>
    <text>Item 2</text>
</column>
```

`align`: `start | center | end | stretch` (cross-axis, default `stretch`)  
`justify`: `start | center | end | between` (main-axis)

## `<row>` — children side by side, wrapping

Children go left to right, each at its own width, and wrap to a new line when they run out of width, like words in a paragraph. Splits across pages between lines, and through a line: each child stops at its last line above the page edge and goes on at the top of the next page at the same width, so a long bullet breaks mid-text with its marker on the first page. The cut moves up to the top of an image, a frame, a box with a `height` or a child with `paginate="no"`, and leaves that space blank. Every side-by-side arrangement is a row: tags, label + value, title + date or badge, bullets, opposite edges, equal halves.

- **`width="fill"`** on a child takes the width its line leaves after the other children, shared equally when several children on the line use it. A fill child counts as zero width when the row breaks its children into lines, so it never wraps: the other children keep their widths and it gets what is left. Put it on the value of a label + value line (with `align="right"` for the text at the right edge), on a title beside a date or badge, or on the text of a bullet. On an `<img>` it makes the picture as wide as that room (see `<img>`).
- **`justify="between"`** puts each line's first child at the left edge, its last at the right, and the others evenly between. Each child keeps its own width, so a child too long for the space left wraps to the next line. When a child can be long (a paragraph, or text from data), use a `width="fill"` child with `align="right"` text instead.
- `align`: `start | center | end | stretch` (vertical, per line, default `start`). `stretch` makes each child as tall as the tallest child of its line, so boxes side by side share one bottom edge, such as a sidebar with a background beside the content: `<row align="stretch"><column width="150pt" background="#fdf1e3">…</column><column width="fill" background="#f5f7fa">…</column></row>`. A child with a `height` keeps it, and an image, a barcode, a shape, a chart and a form field their size, at the top of the line (the box an image draws around its picture with a `padding`, `background` or `border` grows as any box does), a vertical `divider` runs its height, and a `column` places its content with its own `justify` in the height it gets. The tallest child sets the height, so a line is never taller for it. A row that wraps stretches each line on its own, and a row split across pages each part on its page. For columns of one width, `<grid>` does the same.
- Equal halves: two `width="fill"` children, which keeps `align`. For two or more equal columns `<grid>` is the usual choice; for explicit widths use `<table>`.

```xml
<!-- label + value: the value fills, its text at the right edge -->
<row align="center">
    <text font="heading">Invoice Total</text>
    <text width="fill" align="right">$1,200.00</text>
</row>

<!-- title + badge: the title fills, the badge sits at the right -->
<row align="center" gap="m">
    <text width="fill" font="heading">Order 1042</text>
    <frame padding="xs" background="#16a34a" radius="s"><text color="#fff">Paid</text></frame>
</row>

<!-- bullet: a narrow marker, then text that fills the line and wraps within it -->
<row gap="s">
    <text width="8pt">•</text>
    <text width="fill">Cut p99 latency by forty percent with a custom allocator and lock-free queues.</text>
</row>

<!-- opposite edges, each child at its own width -->
<row justify="between" align="center">
    <text font-size="xl">Invoice</text>
    <text color="#888888">2026-05-04</text>
</row>

<!-- equal halves -->
<row gap="m">
    <column width="fill"><text>Bill to</text></column>
    <column width="fill"><text>Ship to</text></column>
</row>

<!-- tags that wrap -->
<row gap="s" justify="center">
    <frame padding="xs" border="s #ccc" radius="s"><text>Tag A</text></frame>
    <frame padding="xs" border="s #ccc" radius="s"><text>Tag B</text></frame>
</row>
```

## `<grid>` — uniform column grid

Children fill equal columns left to right, then start a new row; a row never splits across pages, and one taller than a page is cut at the bottom of the page. Use `cols` (integer 1–12, default 1) for a fixed count, or `col-width` for a **minimum** column width: the grid fits as many columns as the width allows (at least one) and stretches them to fill the row. `col-width` overrides `cols`.

```xml
<grid cols="3" gap="m">
    <column> … </column>
    <column> … </column>
    <column> … </column>
</grid>
```

## `<frame>` — centered single-child wrapper

Wraps exactly one child and centers it. No `gap` attribute (centering is automatic). A frame with a `width` in a `<column>` sits centered itself, whatever the column's `align`; in a `<row>` it sits where the row puts it, so a logo tile at the left is `<row><frame width="56pt" height="56pt">…</frame></row>`, and at the right `<row justify="end">`.

```xml
<frame padding="m" background="surface" radius="m" width="200pt">
    <text align="center">Centered content</text>
</frame>
```

## `<shape>` — rectangle, circle or ellipse in the flow

For a status dot, a colour swatch or a progress bar. A shape takes room as an `<img>` does, has no children, and is drawn centered in its box, which the parent's `align` places. `type` is `rect`, `circle` or `ellipse`. A `rect` and an `ellipse` need `width` and `height`, each a length or a token (`height` reads the `height` row). A `circle` needs `r`, and its box is the square of side `2r`. A shape that lacks what its type needs is an error that says what, such as `a circle needs 'r'`. `radius` rounds a rect's corners. `fill` is a colour or `gradient:name`, and `stroke`, `stroke-width`, `stroke-dash` and `opacity` work as on a layer's shapes. A shape with no fill and no stroke draws nothing but keeps its box, and a stroke is centered on the edge of the box, so half of it lies outside and takes no room.

```xml
<!-- a status dot -->
<row gap="s" align="center">
    <shape type="circle" r="5pt" fill="#2f9e44"/>
    <text>Active</text>
</row>

<!-- a swatch -->
<row gap="s" align="center">
    <shape type="rect" width="14pt" height="14pt" radius="2pt" fill="#1763cf"/>
    <text>primary</text>
</row>

<!-- a progress bar: the part that is done, then the rest -->
<row width="180pt">
    <shape type="rect" width="120pt" height="8pt" fill="#1763cf"/>
    <shape type="rect" width="60pt" height="8pt" fill="#dde3ed"/>
</row>
```

The builder is `L.shape(ShapeAttr)`: `L.shape({ type: 'circle', r: '5pt', fill: '#2f9e44' })` in Node.js. For a shape at a place on the page, use a layer's `<rect>`, `<circle>` or `<ellipse>` (see [Layers](layers.md#layers)).

## `<divider>` — horizontal or vertical rule

```xml
<divider/>                                      <!-- horizontal rule: the `line` color token (#737373) at `xs` (0.5pt) -->
<divider direction="horizontal" color="#ddd" thickness="s"/>
<divider direction="vertical"   color="line-muted" thickness="1pt"/>
```
