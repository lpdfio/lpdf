# Content: text, code, lists, images, barcodes, form fields

The elements that put words, code, pictures, barcodes and form fields on the page.

## `<text>` — paragraph / inline text

Plain text or mixed runs via `<span>` children. Text has one set of defaults wherever it is, in the flow and in a layer's `text-at`: the document's `font` or Helvetica, 11pt (`m`), and the `text` colour (`#1a1a1a`, or the colour the document names `text`). In the flow a text takes its `font`, `font-size` and `color` from the nearest box that sets them.

```xml
<text font-size="m" color="text-muted" align="left">
    Plain text content here.
</text>

<text font-size="m">
    Mix <span font="heading">bold</span> and
    <span color="primary" href="https://lpdf.io">linked</span> runs.
</text>
```

`align`: `left | center | right | justify`. It is not inherited from a box.

`role="h1"` … `"h6"` makes the text a heading in a PDF/UA document (see [PDF/UA](standards.md#pdfua)); it changes nothing a page shows.

**Line height, cap and ellipsis.** `line-height` is the distance between lines as a factor of the font size: a number above 0 (`1.5`) or a token (`xs` 1.0 … `xxl` 2.0), `1.2` (`m`) by default. `max-lines` caps a text: only whole lines are drawn, the rest is dropped, and the dropped lines take no room. There is no cap by default, so a text wraps whole, and a word or a styled run wider than a whole line breaks at the last character that fits, so nothing runs past the box. `ellipsis="true"` ends the last line in dots when text was dropped, and changes nothing without `max-lines`. They are the same attributes as on `<text-at>`; only the defaults differ.

```xml
<table cols="3fr 1fr">
    <tr>
        <td padding="s"><text max-lines="2" ellipsis="true">A product name so long that it would wrap onto more lines than the row has room for</text></td>
        <td padding="s"><text align="right">19.00</text></td>
    </tr>
</table>
<text line-height="1.6">Open lines, a factor of 1.6.</text>
```

`capture`, `capture-ref`, `capture-mode` and `capture-fallback` are also attributes of `<text>`: see [Running headers](document.md#running-headers) under [Layout](document.md#layout).

**Widows and orphans.** `widows` and `orphans` (integers 1–10, both `2` by default) are the fewest lines a paragraph split across pages may carry to the top of the next page, or leave at the bottom of the first:

- When fewer than `orphans` lines fit at the bottom of the page, the whole paragraph moves to the next page.
- When fewer than `widows` lines would go to the next page, lines move there from the first page, so the first page ends earlier.
- `widows="1"` and `orphans="1"` turn this off: the paragraph splits wherever the page ends.
- A paragraph that cannot keep both, even at the top of an empty page, splits where the lines fit.

```xml
<text widows="3" orphans="3">Never fewer than three lines on either page.</text>
```

**`<span>`** — inline run inside `<text>`. `href` is a URL, or `#id` to jump to the bookmark with that id. `bookmark-ref="id"` makes it a cross-reference to that bookmark (see Cross-references under [`<bookmark>`](navigation.md#bookmark--outline-entry-and-link-target)):

```xml
<column gap="m">
    <text>
        <span bold="true" color="primary" href="https://lpdf.io" underline="true">Linked bold text</span>,
        <span href="#results" color="primary">see Results</span>,
        <span bookmark-ref="results" color="primary">{bookmark-label}, on page {bookmark-page}</span>.
    </text>
    <bookmark id="results" label="Results"/>
    <text>The results.</text>
</column>
```

**What a text holds.** A `<text>` holds words, `<span>`, `<code-span>` and `<fn>`, and nothing else. A `<text-at>` holds words, `<span>` and `<code-span>`, an `<fn>` words and `<span>`s, and a `<span>` or a `<code-span>` words only. Any other element in one is an error that names it and what the element around it holds, never dropped with its words: `<b> at line 3, col 12: unknown element in <text>, which holds words, <span>, <code-span> and <fn>`. A text is not HTML, so `<b>`, `<i>`, `<a>` and `<br/>` stop the render: bold words are a `<span bold="true">`, a link a `<span href="…">`, and a new line a new `<text>`. The builders' trees are read the same way: a text's nodes are strings, `L.span`, `L.codeSpan` and `L.fn`, and any other node is an error that names its type (`unknown node type 'b' in 'text', which holds strings, 'span', 'code-span' and 'fn'`).

**No-break spaces.** No line breaks at a no-break space, so the words on
either side of one stay on one line: U+00A0, `&#160;` in XML and `&nbsp;`
in Markdown, and the narrow U+202F, `&#8239;`, which French writes between
the thousands of a number. Other white space collapses; a no-break space is
kept wherever it is, at the edge of a span too, and drawn. A number that
`Intl.NumberFormat('fr-FR', { style: 'currency', currency: 'EUR' })` formats
has both (`1 234,50 €`), so it stays whole in a text, from the data with
`data-value` too, and an `auto` table column is at least as wide as it. A
builder's strings keep them as written, `'10\u00A0kg'` in JavaScript. A
font with no glyph for one draws it as its space, so
PDF/A, PDF/UA and PDF/X don't refuse it as a missing glyph; Helvetica, Times
and Courier have none for U+202F.

```xml
<text>Net weight: 10&#160;kg, total due: 1&#8239;234,50&#160;€</text>
```

**Footnotes.** An `<fn>` inside a layout `<text>` puts a small raised number in the line and its words at the bottom of the page where that number lands, under a short rule. The engine numbers the notes. `footnote-counter` on the `<document>` or a `<section>` says where the numbers start over: `page`, `section` (the default) or `document`, where they run on through the sections that count so. A line whose note would not fit moves to the next page with it, and a note taller than a page is cut at the page. An element taller than a page that can't split, such as a frame, a box with `paginate="no"` or a grid row, is cut at the bottom of the page, and a number cut off there has no note, on that page or any other, and takes no room for one; a number the cut runs through keeps its note. A text splits across pages instead, unless it has `paginate="no"`, so its numbers keep their notes. With `page` the numbers shown run on 1, 2, … without a gap; with `section` and `document` the numbers cut off are skipped. `<fn>` takes no attributes and holds words and `<span>`s. It works only in a `<text>` of the layout: in a table, a region or a `<text-at>` it is an error.

```xml
<text>The record grew longer than the harbor itself<fn>Kept in the museum at the old customs house, in forty volumes.</fn>, and most nights the third column stayed empty.</text>
```

In the builders `L.fn` takes no attributes and goes among a text's strings and spans: `L.text(NoAttr, ['… the harbor', L.fn(NoAttr, ['Kept in the museum.']), ', and …'])`. `footnoteCounter` on the document and section attributes takes `FootnoteCounter.Page`, `.Section` or `.Document` (`FootnoteCounter.PAGE`, `.SECTION` and `.DOCUMENT` in Python and Java).

## `<code>` — code in a box

Code, or any text whose spaces and lines matter, in a box that fills the width and grows with its lines. The text is kept as it is written: every space, and a new line wherever one is written, blank lines too. The line break after the start tag and the indent of the line the end tag stands on are not part of it. It is a column around one text, in Courier on a light tint (`#f3f4f6`) with `padding="m"`, which `font`, `background` and `padding` change; `font-size`, `color`, `border`, `radius`, `opacity`, `shadow`, `width`, `height` and `paginate` are the box's.

```xml
<code>
fn main() {
    let items = [3, 5, 8];
    let total: i32 = items.iter().sum();
    println!("total = {}", total);
}
</code>

<code width="300pt" tab-size="2" font-size="s" background="#ffffff" border="1pt #c8ccd2" radius="m">
// A long comment wraps at a space, and an address with no space in it breaks at the right edge.
let url = "https://example.com/documents/2026/10/25/a-very-long-address-with-no-space-in-it/index.html";
</code>
```

- A line longer than the box wraps at a space. A word with none that is longer than a whole line breaks at the last character that fits, so nothing is cut off and no line breaks need adding. A short word that does not fit what is left of its line moves down whole.
- A tab fills to the next multiple of `tab-size` columns (1 to 16, default `4`), counted in characters from the start of the line.
- It splits across pages between lines, each part in a box of its own with its padding, and takes `widows` and `orphans` (default `2`) like a text. A `height` or `paginate="no"` keeps it whole.
- `<span>` children color a stretch of it and keep its spaces: `<code>let <span color="#c0392b">x</span> = 1;</code>`. The engine knows no language, so the words to color are the ones you wrap. A `<code-span>`, `<fn>` or any other element in a `<code>` is an error.
- It is XML: write `<` and `&` in the code as `&lt;` and `&amp;`, or put the whole code in a CDATA section, `<code><![CDATA[ … ]]></code>`, which keeps it as it is. A `<span>` cannot stand inside a CDATA section.
- `data-value` fills the code from a string in the data, as it is (spaces, lines and tabs). `data-if`, `data-if-not` and `data-source` leave the box out or repeat it.

**`<code-span>`** — a run of code inside a `<text>` or a `<text-at>`: its words in Courier on a tint behind them. It takes `font`, `color` and `background` (default `#f3f4f6`). Like a `<span>` it is not broken inside, unless it is wider than a whole line, and white space in it collapses.

```xml
<text>Run <code-span>cargo test</code-span> before you push, and read <code-span color="#ffffff" background="#1763cf">the output</code-span>.</text>
```

## `<list>` — bulleted and numbered lists

A list of items, each marked with a bullet or a number the engine writes. A `<list>` holds `<li>` items, an `<li>` holds what a layout holds (its words go in a `<text>`), and a `<list>` inside an `<li>` nests, 47 deep at most in a layout, since each level is a `<list>` and an `<li>` and a document nests 100 levels ([Nesting depth](sdk.md#nesting-depth)). Nothing is numbered by hand: add an item and the numbers after it change. It takes the box attributes, `width` and `paginate`; an `<li>` takes the box attributes too, which go around the marker and the content together, and its `gap` goes between its children: the list's `gap`, unless the item sets its own, so a text and a list under it are spaced like two items.

```xml
<list type="number" format="lower-alpha" prefix="(" suffix=")" gap="xs">
  <li><text>The first part of the clause, which wraps under its own words and not under the marker.</text></li>
  <li>
    <text>The second part, with a list under it.</text>
    <list bullet="dash" gap="xs">
      <li><text>A nested item.</text></li>
    </list>
  </li>
  <li data-source="parts"><text data-value="text">A part from the data</text></li>
</list>
```

- `type` is `bullet` (default) or `number`. A bullet is drawn as a shape, so it looks the same in every font: `bullet` is `disc`, `circle`, `square` or `dash`, and without it a list uses a disc, a list inside a bullet list a circle, one inside that a square, then the three again. A number list between them is not a level.
- `format` (number lists) is `decimal` (default), `lower-alpha` (a, b, then aa), `upper-alpha`, `lower-roman` or `upper-roman`. A number a letter or a numeral cannot write, below 1 or above 3999 for a numeral, is written in decimal. `start` (default `1`) is the first number, to continue a list that something cut in two. `prefix` and `suffix` go around each number, and the suffix is a full stop unless it says otherwise: `suffix=")"` writes `a)`, with `prefix="("` too `(a)`.
- `type`, `format`, `start`, `prefix` and `suffix` belong to number lists and `bullet` to bullet lists: the other is an error, so nothing is written that has no effect. A nested list restarts its numbers, and there is no `1.1.1` numbering.
- `indent` (default `24pt`) is the width of the marker column: the words of an item start this far from the list's left edge, and a list inside an item starts there too, so every level indents the same. A number is set at the right of its column, so `9.` and `10.` end together. A marker wider than the column, such as `VIII.`, is not made to fit: give the list an `indent` with room for it.
- The marker takes the font, size and color of the first text of its item, or the list's own when the item does not start with a text.
- `checked` on an `<li>`, `true` or `false`, makes its marker a checkbox in place of the bullet or the number: an outline in the `line` color, with a tick in the color of the item's words when it is `true`, and empty when it is `false`. The words start where a bullet's do, an item without `checked` keeps its bullet, and a checked item of a number list still takes its number. A task item of a Markdown, `- [ ]` or `- [x]`, is one.
- A long item splits across pages through the line the page ends in: the marker stays with the first part, and the lines after the break stand under the words. A list splits between items, and an item with `paginate="no"` stays whole.
- `data-source` on an `<li>` makes one item for each entry, `data-if` leaves one out, and the numbers follow the items that are there.

## `<img>` — image in layout flow

The image must be declared in `<assets>` first.

```xml
<img name="logo" width="120pt" height="40pt"/>
```

**Formats:** JPEG, PNG, WebP, GIF, TIFF and BMP (SVG is below), told from the file's bytes, with transparency kept (an alpha channel, a GIF's transparent color, a PNG's transparent color or palette entries). A JPEG, gray or RGB, goes into the PDF as it is; the others go in as their pixels, compressed without loss, so a photo saved as a lossy WebP takes several times its file's size: use JPEG for photos where the size of the PDF matters. An image draws one picture. A PNG is read as gray, RGB or RGBA at 8 or 16 bits, or a palette at 8 bits; a TIFF as gray or RGB at 8 or 16 bits a sample, with alpha or without, or gray without alpha at 1, 2 or 4 bits, uncompressed or with LZW, Deflate, PackBits or Group 4 fax. Refused, with an error that names the image and says how to save it: a JPEG in CMYK (save it in RGB); a PNG of gray with alpha, of fewer than 8 bits or interlaced (save it without interlacing); an animated GIF or WebP; a TIFF of several pages (a thumbnail stored in it is not a page), with samples of 32 bits, signed or floating-point, in CMYK, compressed as JPEG, a Group 3 fax, with a color palette, gray with alpha stored white as zero, or with each color in a plane of its own; a BMP that holds a JPEG or a PNG; AVIF, HEIC and JPEG 2000.

**SVG** is an image format too, told from the file's bytes, and drawn as vector: sharp at any size, and written to the PDF once however often it is drawn. Its size is the `width` and `height` of its root, else its `viewBox`: a size in `pt`, `pc`, `in`, `mm` or `cm` is the size it says (`width="72pt"` draws 72pt wide, `210mm` draws 595.3pt, when the `<img>` gives no width), one in pixels or with no unit is a pixel to the point as for any image, the `width`'s unit is read for both when they differ, and with none of them it is what it draws. Drawn: `path`, `line`, `polyline`, `polygon`, `rect`, `circle`, `ellipse`, `marker`, `g`, `defs`, `use` (of an element of the same file), `clipPath` and `transform`; fill and stroke in `#rgb`, `#rrggbb`, `rgb()`, a color name, `none` and `currentColor`; `stroke-width`, caps, joins, miter limit, dashes, `fill-rule`, `opacity` (a group's fades its shapes together), `fill-opacity` and `stroke-opacity`, as attributes, in `style` or in a `<style>` block. `currentColor` is the color of the text where the image sits (the nearest box's `color`, else the `text` token), so one icon takes the color of each place it is drawn, unless the SVG sets `color` on its root. Left out, since a still picture shows none of it: `title`, `desc`, `metadata`, comments, `script` and animation. Refused, with an error that names the image, the tag and, where it can say, its line: `text` (convert it to outlines), `image`, `foreignObject`, gradients, `mask`, `filter`, `pattern`, `mix-blend-mode`, a `clipPath` whose shapes mix `clip-rule` values or whose bounding boxes overlap, and any reference to another file or a URL (a `use`, an `feImage` that names anything but an element of the file, a `url()`, an `@import`, an entity that names a file, a parameter entity). An SVG that expands past 100,000 elements once its `use`, marker and clip references are followed, or has over 1,000,000 path commands, 100 levels of nesting, 400,000 XML nodes written or 1,000,000 bytes of entities, is refused naming the limit. In PDF/UA it is a figure and needs the `alt` of its `<img>`.

`alt` says what the image shows, for a PDF/UA document, which needs it on every image of the layout; `alt=""` marks decoration (see [PDF/UA](standards.md#pdfua)).

`height` is a length or a name from the `height` row of the tokens (not `fill`/`full`), and `width` can be `fill`. An image is never stretched. With one size, the other follows the image's proportions. With both, they are a maximum: the image takes the largest size that fits them with its own proportions, and the parent's `align` places it. For images in slots of one size, wrap each in a `<frame>` of that size.

**`width="fill"`** makes the picture as wide as the room it has, and its height follows its proportions. The room is the width of the column, what a row's line leaves after the other children (shared equally with the other `fill` children on the line), or a table cell. A picture smaller than its room grows to it. A `height` limits it, as it does for a picture given a width: the picture takes the largest size that fits the room and the height, and the parent's `align` places it.

```xml
<row gap="m" align="center">
    <img name="photo" width="fill"/>
    <text width="90pt">A caption beside the picture.</text>
</row>
```

An image that sets `padding`, `background` or `border` is a box around its picture: `width` and `height` size the picture, and the box is larger by the padding. With `width="fill"` the box takes the room, and the picture fills what the padding leaves. The border is drawn on the box's edge and takes no room. `radius` rounds the box and clips the picture to the same corners less the smallest padding, and alone it clips the picture. A circle needs a square picture: `<img name="avatar" width="48pt" height="48pt" radius="24pt"/>`.

## `<barcode>` — 2D or linear barcode

```xml
<barcode type="qr"             data="https://lpdf.io" width="80pt" ec="M"/>
<barcode type="datamatrix"     data="LP-2026-0042"   width="60pt"/>
<barcode type="pdf417"         data="Boarding pass LPDF 2026, seat 12A" width="240pt" ec="5"/>
<barcode type="code128"        data="INV-2026-001"   width="200pt" height="48pt" hrt="true"/>
<barcode type="code39"         data="LPDF-2026"      height="48pt" check="true"/>
<barcode type="ean13"          data="5901234123457"  width="xl"/>
<barcode type="ean8"           data="9638507"        height="48pt" hrt="true"/>
<barcode type="upca"           data="03600029145"    height="48pt"/>
<barcode type="gs1-128"        data="(01)09501101530003(17)261231(10)AB12" height="60pt" hrt="true"/>
<barcode type="gs1-datamatrix" data="(01)09501101530003(17)261231(10)AB12" width="60pt"/>
```

`type`: `qr | datamatrix | pdf417 | code128 | code39 | ean13 | ean8 | upca | gs1-128 | gs1-datamatrix`  
- `code39` takes the digits, `A`–`Z`, space and `- . $ / + %` only (no Full ASCII): use `code128` for other text. `check="true"` adds its mod 43 check character (HIBC labels need it; most scanners read it as data otherwise).  
- `ean13`, `ean8` and `upca` take their digits without the check digit (12, 7, 11), which is added, or with it (13, 8, 12), which is checked.  
- `gs1-128` and `gs1-datamatrix` take GS1 fields as printed, `(AI)value…`: FNC1 and the separators after fields of varying length are added, fixed lengths and the check digits of `(00)`, `(01)`, `(02)` and `(410)`–`(417)` are checked, and a GS1-128 holds 48 characters of fields at most.  
- Data a type can't hold draws a gray box with a red border in place of the barcode (no error).  

`ec`: `L | M | Q | H` for a `qr` (default `M`); `0`–`8` for a `pdf417` (default: the level the standard recommends for the data's length). Any other value is an error; each type ignores the other kind, and the other types ignore `ec`.  
`rows`, `columns` (`pdf417`, `datamatrix`, `gs1-datamatrix`): a PDF417 has 1–30 columns of codewords and 3–90 rows; a Data Matrix a standard size in modules (squares 10–144, rectangles 8x18, 8x32, 12x26, 12x36, 16x36, 16x48). Both fix the shape, one narrows it, and data that needs more gets more rows (then columns) or the next size up. A number the type hasn't is an error, and so is a PDF417 whose rows times columns is over 928, the codewords it holds at most; data that doesn't fit in 928 at the rows or columns given draws the gray box.  
`hrt="true"` shows the data below a linear barcode (`code128`, `code39`, `ean13`, `ean8`, `upca`, `gs1-128` with its parentheses). It sits inside the box: `height` is the whole barcode, the text takes its bottom 12pt and the bars the rest.  
`data-value` sets the data the barcode encodes.  
`alt` says what the barcode is for, for a PDF/UA document, which needs it (see [PDF/UA](standards.md#pdfua)).

A barcode takes `width` and `height` only (there is no `size`) and is never stretched. `height` is a length or a name from the `height` row of the tokens. With one size, the other follows the barcode's proportions: a QR code is square, a Data Matrix the smallest square that holds the data, a PDF417 the columns closest to three times as wide as high, an EAN-13, EAN-8 or UPC-A the standard symbol's proportions, and a Code 128, Code 39 or GS1-128 is as wide as its bars. With both, they are a maximum: the barcode takes the largest size that fits (a Data Matrix or PDF417 without `rows` and `columns` picks the shape that comes out largest in the box), and a QR code takes the smaller of the two, so it always scans. A `qr`, `datamatrix`, `gs1-datamatrix` or `pdf417` without `width` or `height` is an error; the linear types have a natural size.

## `<field>` — interactive form field

```xml
<field type="text"     name="full_name" width="xl" height="24pt"/>
<field type="checkbox" name="agree"     checked="false"/>
<field type="dropdown" name="country"   options="US,UK,DE"/>
<field type="radio"    name="plan"      group="plan" value="basic"/>
<field type="button"   name="submit"    label="Submit" action-url="https://example.com/submit"/>
```

A field's `height` is a length or a name from the `height` row of the
tokens. `label` is a push button's caption; on the other kinds it is an
error (`label is for a button, and the field 'agree' is a checkbox`), so a
`<text>` beside the field names it. A push button with `action-url` posts
the form's fields to that URL when pressed, as a web form
(`application/x-www-form-urlencoded`), as an HTML form does: each field
under its `name`, a radio group under its `group`, a checked checkbox with
its `value` (`Yes` without one), a checkbox that isn't checked left out.
Acrobat reads the server's answer as FDF (`application/vnd.fdf`), and shows
an error for an HTML page or an empty answer, though the fields have
arrived. `Off` as a checkbox's or a radio button's `value` is an error
(`the checkbox 'agree' has the value Off`): a PDF keeps that name for the
unchecked state.

- **Its font** is the font around it, as a text's is: the `font` of the document or a box, Helvetica when none is set. There is no `font` attribute on `<field>`. The font of a text field that is not `readonly` is embedded whole, not as a subset, so what a user types in a reader that redraws the field has glyphs, at the cost of at most the font file's size; a checkbox, radio button, dropdown, push button and `readonly` field keep the subset.
- **Its value** is drawn in the field: a text field's `value` and a dropdown's selected value are in its appearance, in the field's font, black, from the left edge inside the border, so a viewer that shows the stored appearance as it is, Chrome's PDF viewer for one, shows them before the field has focus. The size fits the field's height, 55% of it and never under 6pt, so a taller field has larger text; a viewer that lets the user type picks its own once the field has focus. A value longer than the field is cut off at its border.
- **A radio button** belongs to a `group`, the name the buttons of one
  choice share, which is the field the form holds, and has a `value`, what
  the form sends when it is chosen; one with no `group` or no `value` is an
  error that names it (`the radio button 'plan' has no group`). `required`
  or `readonly` on any button of a group makes the whole group required or
  read-only. A radio button is drawn as a circle, so `background` and
  `border` on one are errors (`background is for a text field, a dropdown, a
  checkbox or a button, and the field 'plan' is a radio button`); the other
  kinds draw both, and a push button's background is blue without one.
- **PDF/A** carries a form at every level, text, dropdown, checkbox and radio button, in an embedded font: set a font from `<assets>` on the document and the fields take it. A push button (`type="button"`) is an error there, and so is a field in a built-in font, or one whose value or options have a character the font lacks. PDF/UA and PDF/X refuse every field.
