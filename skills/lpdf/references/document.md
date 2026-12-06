# The document: structure, values, assets, tokens, sections, the layout

The XML file from its root down to the layout: the value types every attribute takes, fonts and images, design tokens, the document and its sections, page numbers, columns, regions, running headers and page breaks.

## Root Structure

Every Lpdf file starts with `<lpdf version="1">`. The three optional/required top-level children are:

```xml
<lpdf version="1"
  xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
  xsi:noNamespaceSchemaLocation="https://lpdf.io/schema/1/lpdf.xsd">

  <assets>…</assets>     <!-- optional: declare fonts and images -->
  <tokens>…</tokens>     <!-- optional: define design tokens -->
  <document>…</document> <!-- required: page settings + content -->

</lpdf>
```

## Value Types

Understand these types — they are used everywhere.

A **length** is a number and a unit, `pt`, `mm` or `in`, and every attribute that takes a length takes all three: padding, gap, margin, width, height, radius, font size, border thickness, a custom page size, the six values of a token row, a table's fixed `cols`, and the places and sizes of a layer. `1in` is `72pt`. No other unit works: `cm`, `px` and `em` are errors that name the three. (`%` is a unit of a table's `cols`, not of a length.) Write the unit on every length. The one exception is `0`, which needs none: `0`, `0pt`, `0mm` and `0in` are the same length. A page size takes no `0`: a page is 3pt at least.

| Type | Format | Examples |
|---|---|---|
| `Boolean` | `true \| false`, nothing else | `true` |
| whole number | digits, with a `-` where it can be negative (`start`), in the range the schema gives (a grid's `cols` 1 to 12) | `3`, `-1` |
| `PtValue` | `\d+(pt\|mm\|in)` | `10pt`, `25.4mm`, `1in` |
| `SignedPtValue` | `-?\d+(pt\|mm\|in)` | `-5pt`, `20mm` |
| `TokenScale` | `xs \| s \| m \| l \| xl \| xxl` | `m`, `xl` |
| `TokenScaleOrPt` | token name or length | `m`, `14pt`, `5mm` |
| `TokenScaleOrFactor` | token name, or a factor above 0 | `m`, `1.5` |
| `OpacityValue` | number from 0 to 1 | `0.5` |
| `Fill` | a colour, or `gradient:name` | `#1763cf`, `gradient:sky` |
| `ShadowValue` | `x y color`, with an optional opacity | `3pt 3pt #000000`, `2pt 3pt #000 0.2`, `2pt 3pt cmyk(0, 0, 0, 100)` |
| `CaptureMode` | `first \| last` | `first` |
| `SpacingValue` | 1–4 lengths (shorthand) | `10pt`, `10mm 5mm`, `8pt 12pt 8pt 0.2in` |
| `SpacingOrToken` | spacing shorthand or token | `m`, `8pt 16pt` |
| `Color` | hex, `cmyk()`, `rgb()`, `hsl()`, a named token (see *Colors*), or a spot color, alone or with a tint (see *Spot colors*) | `#1763cf`, `#fff`, `cmyk(91, 61, 0, 19)`, `rgb(23 99 207)`, `hsl(215, 80%, 45%)`, `primary`, `brand 30%` |
| `BorderValue` | `(token\|length) color` | `s #ccc`, `1.5pt primary`, `0.4mm #ccc`, `s cmyk(0 0 0 40)` |
| `PageSize` | named, or a width and a height | `A0`, `A1`, `A2`, `A3`, `A4`, `A5`, `A6`, `B4`, `B5`, `Letter`, `Legal`, `Tabloid`, `595.28pt 841.89pt`, `210mm 297mm` |
| `HeightValue` | `full`, `fill`, a token name, or a length | `full`, `fill`, `m`, `48pt`, `15mm` |
| `Anchor` | 9 reference points | `top-left`, `center`, `bottom-right` |
| `PageScope` | keyword or range | `each`, `first`, `last`, `odd`, `even`, `1-3`, `1,3,5-last`. `odd` and `even` follow the printed page number; the rest count the section's own pages |

**Every attribute is checked against its type** before anything is laid out. A value that is not of its type is an error that names the element, the attribute and the type: `bold="yes"` and `bold="1"` fail (`<text> at line 3, col 5: bold must be true or false, not "yes"`), and so do `cols="x"` and `opacity="x"`. An attribute the element doesn't have is an error that lists the ones it has: `<gradient> at line 4, col 7: unknown attribute 'agle' — expected name, type, from, to, angle`. A typo is caught this way, not ignored. The `data-*` attributes are checked too: an element takes the ones [Data Binding](data.md#data-binding) gives it, and any other `data-` name is an error that lists the data attributes it takes (`<text> at line 5, col 9: unknown attribute 'data-vlaue' — expected data-color, data-value, data-source, data-if, data-if-not`). Namespaced attributes such as `xsi:noNamespaceSchemaLocation` are left out of the check. An attribute a layer element no longer has still says what to write instead (`'w' renamed to 'width'`).

## Assets

Declare fonts, images and color profiles before using them anywhere in the document.

```xml
<assets>
    <!-- built-in PDF core font -->
    <font name="body"    core="Helvetica"/>
    <font name="heading" core="Helvetica-Bold"/>

    <!-- custom embedded font -->
    <font name="brand" src="assets/fonts/Brand-Regular.ttf"/>

    <!-- image (src = a file path; URLs are not fetched) -->
    <image name="logo" src="assets/logo.png"/>

    <!-- ICC press profile, named by <output profile> for PDF/X (see PDF/X) -->
    <profile name="press" src="assets/printer-coated.icc"/>
</assets>
```

A `<profile>` takes `name`, `src` and `ref`, as an `<image>` does: the SDK reads `src`, or the bytes are loaded with `loadProfile` (`LoadProfile`, `load_profile`) under `ref` or the name. It must be a printer profile, in gray, RGB or CMYK.

**Built-in fonts:** `Courier`, `Courier-Bold`, `Courier-Oblique`, `Courier-BoldOblique`, `Helvetica`, `Helvetica-Bold`, `Helvetica-Oblique`, `Helvetica-BoldOblique`, `Times-Roman`, `Times-Bold`, `Times-Italic`, `Times-BoldItalic`, `Symbol`, `ZapfDingbats`.

`Symbol` and `ZapfDingbats` are not supported for text: Lpdf writes their
text as Windows-1252 codes, under glyph names the two fonts mostly lack, so
what a viewer draws differs from one viewer to the next, and measures it
with Helvetica's widths. For Greek letters, math signs or dingbats, embed a
font that has them.

## Tokens

Design tokens let you name sizes and colors once and reference them everywhere, and the spot colors, gradients and rulings below.

```xml
<tokens>
    <space  xs="2pt"  s="4pt"  m="8pt"  l="16pt" xl="32pt" xxl="64pt"/>
    <border xs="0.5pt" s="1pt" m="1.5pt" l="2pt" xl="3pt" xxl="4pt"/>
    <radius xs="2pt"  s="4pt"  m="6pt"  l="8pt"  xl="12pt" xxl="16pt"/>
    <text-size xs="8pt" s="10pt" m="12pt" l="16pt" xl="24pt" xxl="36pt"/>
    <colors>
        <color name="primary"  value="#1763cf"/>
        <color name="muted"    value="#737373"/>
        <color name="surface"  value="#f5f7fa"/>
    </colors>
</tokens>
```

After defining tokens, use their names directly in attributes: `gap="m"`, `padding="l"`, `color="primary"`, `border="s #ccc"`.

Each attribute reads its own scale, so `m` is 8pt as a `gap` and 11pt as a `font-size`. Without a `<tokens>` block the scales are:

| Token | space: `gap` `padding` `margin` | text-size: `font-size` | border: `border` `thickness` | `radius` | `width` | `height` | grid: `col-width` | line-height: `line-height` |
|-------|------|------|-------|------|-------|------|-------|-----|
| `xs`  | 2pt  | 7pt  | 0.5pt | 2pt  | 120pt | 16pt | 60pt  | 1.0 |
| `s`   | 4pt  | 9pt  | 1pt   | 4pt  | 200pt | 24pt | 100pt | 1.1 |
| `m`   | 8pt  | 11pt | 1.5pt | 6pt  | 280pt | 32pt | 140pt | 1.2 |
| `l`   | 14pt | 14pt | 2pt   | 10pt | 360pt | 48pt | 180pt | 1.4 |
| `xl`  | 20pt | 20pt | 3pt   | 16pt | 440pt | 64pt | 220pt | 1.6 |
| `xxl` | 32pt | 28pt | 4pt   | 24pt | 515pt | 96pt | 280pt | 2.0 |

The `height` row is for heights: `height="m"` works on a box, a table, an `<img>`, a `<shape>`, a `<barcode>` and a `<field>`. `width` is a page-wide scale with no use for the height of a card or a row, so heights have a row of their own. A token `height` on a barcode or a field read the `width` row before v0.29.0; it reads the `height` row now.

The `line-height` row (`<line-height xs="1.0" s="1.1" m="1.2" l="1.4" xl="1.6" xxl="2.0"/>`) takes factors of the font size, not `pt` values. A text without `line-height` is the same as one with `line-height="m"`.

### Aliases

A name of your own for a slot of the scale, in `<aliases>` inside `<tokens>`. An attribute that takes a slot (`xs` to `xxl`) takes the name in its place, and reads the slot of its own row: `caption` for `xs` is the text size `xs` as a `font-size`, the space `xs` as a `gap` and the height `xs` as a `height`. A document that changes a row changes what the alias means, and the shorthand of `padding`, `margin` and `border` takes aliases too (`padding="tight roomy"`, `border="hairline #ccc"`).

```xml
<tokens>
    <aliases>
        <alias name="caption" value="xs"/>
        <alias name="body" value="m"/>
    </aliases>
</tokens>
<column gap="body">
    <text font-size="caption">Set in the text size xs</text>
    <text font-size="body">Set in the text size m</text>
</column>
```

A name is lowercase letters, digits and `-`, starting with a letter, and it cannot be `xs` to `xxl`, `fill` or `full`. The `value` is a slot, never another alias, and a name defined twice is an error. **Any name passes the schema**, so a typo such as `gap="medum"` is caught by the engine and not by validation: it stops with `invalid space value: 'medum': expected a slot from xs to xxl, an alias (body, caption) or a pt value`. In the builders, `tokens` takes `aliases`, a map from a name to a slot: `{ aliases: { caption: 'xs', body: 'm' } }` in Node.js.

### Colors

A colour is written as hex, `cmyk()`, `rgb()` or `hsl()`, or as the name of a colour in `<colors>`, and every form goes wherever a colour does: `color`, `background`, `fill`, `stroke`, the colour of a `border` or a `shadow`, a `<color>` token's `value`, a gradient's colours and a value `data-color` finds. In the builders it is the same string in every SDK.

| Form | Values | Example |
|---|---|---|
| `#rrggbb`, `#rgb` | hex | `#1763cf` |
| `cmyk(C, M, Y, K)` | cyan, magenta, yellow, black, 0–100 | `cmyk(91, 61, 0, 19)` |
| `rgb(R, G, B)` | 0–255, no `%` | `rgb(23, 99, 207)` |
| `hsl(H, S%, L%)` | hue 0–360, saturation and lightness 0%–100%, the `%` required | `hsl(215, 80%, 45%)` |

```xml
<tokens>
    <colors>
        <color name="ink"     value="cmyk(0, 0, 0, 100)"/>
        <color name="primary" value="cmyk(91, 61, 0, 19)"/>
        <color name="screen"  value="rgb(23, 99, 207)"/>
        <color name="tint"    value="hsl(215 80% 92%)"/>
    </colors>
    <gradients>
        <gradient name="press" type="linear" from="cmyk(0, 100, 100, 0)" to="cmyk(0 0 0 100)" angle="90"/>
    </gradients>
</tokens>
<column padding="m" gap="s" background="cmyk(0, 0, 0, 5)" border="s cmyk(0 0 0 40)" shadow="2pt 3pt ink">
    <text color="primary">Print blue, in ink</text>
    <column padding="s" background="tint">
        <text color="screen">Screen blue on a tint, in RGB</text>
    </column>
    <shape type="rect" width="120pt" height="8pt" fill="gradient:press"/>
</column>
```

- **Print or screen.** `cmyk()` goes into the PDF as CMYK (the `k`/`K` operators and DeviceCMYK shadings), for a printer to separate into plates without converting it. Hex, `rgb()` and `hsl()` are RGB, and `rgb()` and `hsl()` become their hex when the document is read: `rgb(23, 99, 207)` and `hsl(215, 80%, 45%)` render the same PDF as `#1763cf`. Lpdf never converts between RGB and CMYK. The two mix freely in one document, on one page too, but not in one gradient.
- **Keep print colours opaque.** Anything faded is drawn as a transparency group that is blended in RGB: a box or a layer with `opacity` below 1, and a shadow with an opacity. CMYK inside it stays in the content as `k`/`K`, but the viewer or the printer converts it to RGB to blend it, so print colours should stay at full opacity.
- **Commas or spaces**, as in CSS: `cmyk(0, 0, 0, 100)` is `cmyk(0 0 0 100)`. One colour uses one or the other.
- **Read strictly.** A malformed colour, commas mixed with spaces (`rgb(23, 99 207)`), a value out of its range, a hue past 360 (it doesn't wrap: `hsl(2150, 80%, 45%)` is an error, not a red), a `%` in `rgb()` and a missing `%` in `hsl()` (`hsl(215, 0.8, 0.45)`) are errors that name the value: `invalid color 'rgb(23, 99 207)': it mixes commas and spaces: separate the values with one or the other`. The schema rejects the malformed ones too; the ranges only the engine checks.
- **No alpha.** `rgba()`, `hsla()`, a fourth value in `rgb()` or `hsl()` and `/ 50%` are errors that point to `opacity`: fade a box or a layer, or give the shadow its own opacity, which blends in RGB (above).

### Spot colors

An ink of its own, printed from a plate of its own: a brand colour such as a Pantone, a varnish, or a die line that marks where the sheet is cut. Declared in `<spots>` inside `<tokens>`, and used by name wherever a colour goes, solid or as a **tint**, a percentage of the ink after a space.

```xml
<tokens>
    <spots>
        <spot name="brand"   ink="PANTONE 1665 C" value="cmyk(0, 85, 100, 0)"/>
        <spot name="varnish" ink="Varnish"        value="cmyk(0, 0, 0, 10)" overprint="true"/>
        <spot name="die"     ink="Dieline"        value="#ff00ff"           overprint="true"/>
    </spots>
    <gradients>
        <gradient name="brand-fade" type="linear" from="brand" to="brand 10%" angle="90"/>
    </gradients>
</tokens>
<column padding="m" gap="s" background="brand 20%" border="s die">
    <text color="brand">Printed in PANTONE 1665 C</text>
    <column height="30pt" background="gradient:brand-fade"/>
    <column height="30pt" background="varnish"/>
</column>
```

- `<spot>`: `name` (required, a token name), `ink` (required, the ink's name as the printer knows it, which names the plate; not `All`, `None`, `Cyan`, `Magenta`, `Yellow` or `Black`), `value` (required, the colour that stands in for the ink on a screen or a proof: hex, `cmyk()`, `rgb()` or `hsl()`, not a token) and `overprint` (default `false`).
- **Where it goes:** every colour attribute, `color`, `background`, `fill`, `stroke`, a `border`'s or a `shadow`'s colour (`shadow="2pt 2pt brand 40% 0.5"`), a ruling's lines, a gradient's colours, and a value `data-color` finds.
- **Tints:** `brand 30%`, from `0%` to `100%`, decimals allowed; `brand 100%` is `brand`. Only a spot colour takes one: `primary 30%` is an error that says to write the lighter colour itself. So is a tint out of range or without its `%`.
- **In the PDF:** each ink a page uses is a Separation colour space named after the ink, with the stand-in as its alternate (DeviceCMYK for a `cmyk()` value, DeviceRGB otherwise), so the printer prints it from its own plate and Acrobat's Output Preview lists it. A document without spot colours writes the same bytes as before.
- **Overprint:** an ink with `overprint="true"` prints on top of the inks under it, fill and stroke, instead of knocking them out. A varnish and a die line need it. A screen doesn't show it; Acrobat's Overprint Preview and a press do.
- **Gradients** of a spot colour run between tints of that one ink; one that mixes it with any other colour, another spot colour included, is an error that names both.
- **Names:** a spot colour can't share a name with a colour the document's `<colors>` writes; it may take a built-in one (`primary`) and is used in its place. Declaring one twice, two with the same ink, or a reserved ink is an error.
- **Standards:** PDF/X keeps each ink as its plate, and a `cmyk()` value needs a CMYK press profile there. PDF/A takes spot colours with an RGB `value` only.
- **In the builders**, `tokens` takes `spots`, a map from the name to the ink, the value and the overprint: `{ spots: { brand: { ink: 'PANTONE 1665 C', value: 'cmyk(0, 85, 100, 0)' } } }` (`SpotToken`) in Node.js, `new DocumentTokens(Spots: new() { ["brand"] = new Spot { Ink = "PANTONE 1665 C", Value = "cmyk(0, 85, 100, 0)" } })` in .NET, `new DocumentTokens(spots: ['brand' => new Spot(ink: 'PANTONE 1665 C', value: 'cmyk(0, 85, 100, 0)')])` in PHP, `DocumentTokens(spots={"brand": {"ink": "PANTONE 1665 C", "value": "cmyk(0, 85, 100, 0)"}})` in Python and `new DocumentTokens().spots(Map.of("brand", new Spot().ink("PANTONE 1665 C").value("cmyk(0, 85, 100, 0)")))` in Java. A tint is a string, as a colour is: `background: 'brand 30%'`.

### Gradients

A named blend of colours, in `<gradients>` inside `<tokens>`, used as `gradient:name` wherever a **background** or a **fill** goes: the `background` of the boxes (`column`, `row`, `grid`, `frame`, `td`), `table`, `thead`, `tr`, `section` and `document`, and the `fill` of `rect`, `circle`, `ellipse` and `path`. It spans the box it fills. A stroke, a text's `color` and the backgrounds of `barcode`, `img` and `field` take colours only: `gradient:` there is an error.

```xml
<tokens>
    <gradients>
        <gradient name="sky" type="linear" from="#1763cf" to="#0f3e8a" angle="90"/>   <!-- two colours, left to right -->
        <gradient name="sunset" type="linear" angle="90">                            <!-- more colours: stops -->
            <stop offset="0%"   color="#f97316"/>
            <stop offset="55%"  color="#ec4899"/>
            <stop offset="100%" color="#8b5cf6"/>
        </gradient>
        <gradient name="spotlight" type="radial" from="#ffffff" to="#1763cf"/>      <!-- centre out to the farthest corner -->
    </gradients>
</tokens>
<column padding="l" background="gradient:sky"> … </column>
<circle x="40pt" y="40pt" r="60pt" fill="gradient:spotlight"/>
```

- `angle` (default `0`): `0` runs from the top to the bottom, `90` from the left to the right, `180` from the bottom to the top, `45` from the top-left corner to the bottom-right. The first and last colours reach the corners. A radial gradient has no angle.
- `stop` offsets are percentages and must increase. The first colour holds up to the first stop, and the last colour after the last. At least two colours: `from` and `to`, or two `stop`s.
- Colours are any colour form or colour tokens, never another gradient, and a gradient's colours are all CMYK, all RGB (hex, `rgb()`, `hsl()`), or all tints of one spot colour (`from="brand" to="brand 10%"`): a PDF shading has one colour space, so a mix is an error that names the gradient. The name is lowercase letters, digits and hyphens, starting with a letter.
- A box split across pages gets its own gradient on each page. A page or section `background` spans the page. A border is drawn flat over a gradient, a shadow under it, and a box's `opacity` fades it with the rest.

### Rulings

Lines on every page of a section: ruled paper to write on, squared paper to draw on, or a grid to place things by. A ruling is defined once in `<rulings>` inside `<tokens>` and named by a section with `ruling="name"`. Its lines are drawn under everything else on each page of the section, over its background.

```xml
<tokens>
    <rulings>
        <ruling name="graph" origin="margin">                       <!-- graph paper inside the margin -->
            <lines step="5mm"  color="#dde6f0" thickness="0.3pt"/>  <!-- a fine line every 5mm -->
            <lines step="25mm" color="#b5c4d6" thickness="0.6pt"/>  <!-- a heavier one every 25mm, drawn after it -->
        </ruling>
        <ruling name="notes" edges="false">                         <!-- ruled paper: lines across only -->
            <lines step-y="8mm" color="#cccccc"/>
        </ruling>
        <ruling name="grid" origin="margin" ocg="screen">           <!-- 12 by 16 parts, on screen only -->
            <lines count-x="12" count-y="16" color="#f2b8b8" thickness="0.25pt"/>
        </ruling>
    </rulings>
</tokens>
<section ruling="graph"> … </section>
```

- `<ruling>`: `name` (required, a token name), `origin` (`page`, the default, the whole page up to its trim edge, or `margin`, inside the margin of the section's `<layout>` or `<markdown>`: the space the lines fill and a count divides), `edges` (default `true`: the lines on the edges of that space) and `ocg` (`print` or `screen`). It holds one or more `<lines>`, drawn in order, so a later set paints over an earlier one.
- `<lines>`: `step` (a length such as `5mm`, both directions), `step-x` (the distance between the lines that run down the page) and `step-y` (between the ones across it), or `count`, `count-x`, `count-y` (equal parts, 1 to 100), and `color` (default `line-muted`) and `thickness` (a length or a `border` slot, default `0.4pt`). `step-x` takes the place of `step` in x, and `count-x` of `count`. A direction with neither has no lines: `step-y` alone is ruled paper.
- A step makes cells of one size from the top left corner and leaves what is over at the right and the bottom; a count makes cells that stretch, with lines on both edges. With edges a count of 12 draws 13 lines, without them 11. A step keeps its size on every page size, a count its number of parts.
- Errors: a step and a count in one direction (it names both), a set that cuts no direction, a cell under 2.5pt, from a step or from a count on its page (the error gives the count that fits), a count over 100, a ruling without `<lines>`, and a section that names a ruling the tokens don't declare (the error lists the ones they do).
- The lines stop at the trim edge with a `bleed`, ignore `columns`, and are decoration in a PDF/UA file. With `pdfa` or `pdfua` the `ocg` is dropped and they show. A CMYK color is refused where a CMYK color is (PDF/A, PDF/X with a profile that isn't CMYK). A section that holds only a ruling, `<section ruling="graph"/>`, is one page of paper.
- The lines are written once, as one drawing every page of the section refers to: a 2.5pt grid makes a file no larger than a 5mm one.

## Document

`<document>` sets page defaults. All attributes are optional and can be overridden per section, except `font`.

| Attribute | Default | Values |
|---|---|---|
| `size` | `A4` | `A0` `A1` `A2` `A3` `A4` `A5` `A6` `B4` `B5` `Letter` `Legal` `Tabloid`, or custom, a width then a height: `"595pt 842pt"`, `"210mm 297mm"`. Any other paper is a custom size: A7 is `"74mm 105mm"`, Executive `"7.25in 10.5in"`, Ledger `Tabloid` with `orientation="landscape"`, an envelope DL `"110mm 220mm"`. Each 3pt at least, the smallest page PDF 1.7 recommends: `"80mm 0"` is an error. A page as long as its content is a section with `grow` (*A page that grows*) |
| `orientation` | `portrait` | `portrait` `landscape`: the shape of the page, taller than wide or wider than tall, whatever its size. `size="297mm 210mm" orientation="portrait"` is 210 × 297 mm and `landscape` leaves it as it is. A page that already has the shape, and a square page, is left alone |
| `bleed` | none | how far each page reaches past its trim edge, such as `3mm`: the page grows by it and its background fills it, the layout keeps to the trimmed page (see [PDF/X](standards.md#pdfx)) |
| `font` | `Helvetica` | default font name from `<assets>` |
| `background` | none | page background: a colour, or `gradient:name` (it spans the page) |
| `footnote-counter` | `section` | where the numbers of the footnotes start over: `page`, `section` or `document` (see `<fn>` under [`<text>`](content.md#text--paragraph--inline-text)) |
| `debug` | `false` | draw debug outlines |

There is no `margin` here: the margin belongs to the layout (see *Layout*), and a `margin` on the document or a section is an error.

`<meta>`, in `<document>` before `<output>` and the sections, holds what the file says about itself: `title`, `author`, `subject`, `keywords`, `creator`, and `lang`, the language of the text as a language tag (`en`, `en-US`, `de-CH`). Every file carries `lang` as its `/Lang`, tagged or not, so a read-aloud voice or a screen reader reads the text in that language, and a `lang` that is not a language tag, such as `en_US`, is an error in every file. PDF/UA needs it (see [PDF/UA](standards.md#pdfua)). In code it is `meta: { title, lang }` in Node and `DocumentMeta` in the other SDKs.

The canonical structure is `document > section > layer* layout? layer*`:

```xml
<document size="A4">
    <section>
        <layout margin="40pt">
            <column gap="m">
                <text font-size="xl">Hello, Lpdf</text>
            </column>
        </layout>
    </section>
</document>
```

Multiple sections each paginate independently. A `<bookmark>` as a section's first child puts its first page in the PDF's outline.

```xml
<document size="A4">
    <section>
        <bookmark label="Cover"/>
        <layout margin="40pt"> … </layout>
    </section>
    <section size="A4" orientation="landscape">
        <bookmark label="Content"/>
        <layout margin="40pt"> … </layout>
        <layer> … </layer>
    </section>
</document>
```

> **Always use `<section>`**: `<layout>` and `<layer>` go inside a section, never directly inside `<document>`. The engine stops with "unexpected element in `<document>`", and a document needs at least one section.

## Attachments

A PDF can carry files inside it, which a reader lists in its attachments panel: an e-invoice's XML, the spreadsheet a report was made from, the terms of an offer. `<attachments>` goes in `<document>`, after `<meta>` and `<output>` and before the sections, with one `<file>` per file. The engine carries each file as it is and draws nothing.

```xml
<document>
    <attachments>
        <file name="invoice.xml" src="data/invoice.xml" mime="text/xml" relationship="data"
              description="The invoice as data"/>
        <file name="terms.txt" src="terms.txt" mime="text/plain" relationship="supplement"/>
    </attachments>
    <section>
        <layout margin="40pt"><text>Invoice 2026-0412</text></layout>
    </section>
</document>
```

| Attribute | Default | Values |
|---|---|---|
| `name` | required | the name a reader shows and saves the file as; each file of a document has its own |
| `src` | none | path the SDK reads the bytes from, when they were not loaded on the engine |
| `ref` | the name | key the bytes were loaded on the engine under |
| `mime` | `application/octet-stream` | a type and a subtype: `text/xml`, `application/pdf`, `text/csv`. A Factur-X invoice file defaults to `text/xml` |
| `relationship` | `unspecified` | `source` `data` `alternative` `supplement` `unspecified`. A Factur-X invoice file defaults to the one its profile asks ([Factur-X e-invoices](invoices.md#factur-x-e-invoices)) |
| `description` | none | a line a reader shows beside the name |

The bytes come as an image's do: the SDK reads `src`, or you load them under the file's name or `ref`. A loaded file wins over its `src`.

```typescript
// Node
await L.engine().loadFile('invoice.xml', readFileSync('data/invoice.xml')).render(xml)
// builder: L.document({ attachments: [{ name: 'invoice.xml', mime: 'text/xml', relationship: FileRelationship.Data }] }, [...])
```

```csharp
// .NET: a src is read only through SrcFallback, as an image's is
using var engine = L.Engine(new() { SrcFallback = File.ReadAllBytes });
engine.LoadFile("invoice.xml", File.ReadAllBytes("data/invoice.xml"));
// builder: new DocumentAttr(Attachments: [new FileAttr { Name = "invoice.xml", Mime = "text/xml", Relationship = FileRelationship.Data }])
```

```php
// PHP
$pdf = L::engine()->loadFile('invoice.xml', file_get_contents('data/invoice.xml'))->render($xml);
// builder: new DocumentAttr(attachments: [new FileAttr(name: 'invoice.xml', mime: 'text/xml', relationship: FileRelationship::Data)])
```

```python
# Python
pdf = L.engine().load_file('invoice.xml', Path('data/invoice.xml').read_bytes()).render(xml)
# builder: DocumentAttr(attachments=[FileAttr(name='invoice.xml', mime='text/xml', relationship=FileRelationship.DATA)])
```

```java
// Java: a src is read only through srcFallback, as an image's is
byte[] pdf = L.engine(new EngineOptions().srcFallback(src -> Files.readAllBytes(Path.of(src))))
    .loadFile("invoice.xml", Files.readAllBytes(Path.of("data/invoice.xml"))).render(xml);
// builder: new DocumentAttr().attachments(List.of(new FileAttr().name("invoice.xml").mime("text/xml").relationship(FileRelationship.DATA)))
```

- **Errors that say what to change:** a file with no bytes (no `src`, nothing loaded; the error names the key to load), a `src` the SDK can't read (names the file and the path), two files with the same name, an unknown `relationship`, a `mime` that isn't a type and a subtype, a file without a name, and `attachments` with `<output pdfa="2a">`, `"2b"` or `"2u"`: PDF/A-2 may carry only PDF/A files, which the engine can't check, while `3a`, `3b` and `3u` carry any file. `attachments` with `<output pdfx>` is an error too: a PDF/X file holds only what the press prints. A file named `factur-x.xml` or `xrechnung.xml` makes a PDF/A-3 document a Factur-X invoice, and is an error in any other ([Factur-X e-invoices](invoices.md#factur-x-e-invoices)).
- **Encryption:** in a document whose `<output>` has `encrypt`, the files are encrypted with the rest, under the same passwords.
- **Memory:** no size limit of its own: a file's bytes count toward the render's memory cap ([Memory limit](sdk.md#memory-limit)), 1024 MB unless the engine sets another. In .NET, PHP, Python and Java the bytes travel to the engine as base64 in the request, so a large file costs several times its size in memory during the render, and each copy counts toward the cap (request, decoded bytes, the PDF), with the base64 PDF back besides. Node hands the bytes over directly, before the render, so only the PDF that holds them counts.
- **The date:** each file's `ModDate` is the render's `createdOn` when it has one; without it the files are undated, and the same input gives the same bytes.
- In VS Code the preview and **Export PDF** read each `<file src>` as they read an image's, next to the document or in the workspace root; a `<file>` with no `src` is an error there.

## Section

`<section>` overrides document-level page settings for that section only.

A section starts from the page of its document, with the document's orientation applied, and its own `orientation` sets the shape in either direction: a `portrait` section of a landscape document has upright pages, and a `landscape` section of a portrait one has pages on their side. A section with its own `size` and no `orientation` takes that size as written, so `size="A3"` in a landscape document is an upright A3.

| Attribute | Values |
|---|---|
| `size` `orientation` `background` `debug` | as on the document |
| `ruling` | the name of a ruling of the tokens, whose lines are drawn on every page, under everything else (see [Rulings](#rulings)) |
| `bleed` | as on the document, for this section's pages; `0mm` takes it away |
| `footnote-counter` | as on the document, for this section: it overrides the document's |
| `type` | `toc` makes it the table of contents |
| `toc-indent-step` | in a table of contents: indent per level below the first |
| `page-start` | the number of the section's first page, which starts a new run of pages: `1` restarts the count. 1 or more |
| `page-format` | how its page numbers are written: `decimal`, `lower-alpha`, `upper-alpha`, `lower-roman`, `upper-roman` |
| `page-prefix` | text before its page numbers, such as `A-`; `""` takes the one before away |
| `columns` | sets the flow in this many columns, 1 to 12; missing or 1 is one column (see [Columns](#columns)) |
| `column-gap` | the space between two columns, as `gap` takes it; default `l` |
| `column-rule` | a line in the middle of each gap, as `border` takes it: `0.5pt #cccccc` |
| `column-fill` | how the last page's columns fill: `auto` (default), in order, or `balance`, levelled. CSS's default is `balance` |
| `grow` | lets the page grow to fit the content: `width`, `height` or `width height`; `size` is then the starting size (see [A page that grows](#a-page-that-grows)) |

A section holds **any number of layers and at most one layout, or one `<markdown>`** (see [Markdown](markdown.md#markdown)), painted in the order they are written: each is drawn over the ones before it. A layer before the layout paints under it, and a layer after it paints over it. Before them a section can hold one `<bookmark>`, as its first child, which marks the section's first page. Use it for a page with no layout to put a bookmark in, such as a cover made of layers.

### Page numbers

Pages count on from one section to the next, from 1, in decimal. A section changes the count only with `page-start`, `page-format` or `page-prefix`; one that sets none carries on the count, the format and the prefix of the section before. A new format alone doesn't restart the count: `page-start` does.

```xml
<section page-format="lower-roman">…</section>                 <!-- cover i, its back ii -->
<section>…</section>                                           <!-- preface iii, iv: carries on -->
<section page-start="1" page-format="decimal">…</section>      <!-- chapter 1: 1, 2, 3 -->
<section>…</section>                                           <!-- chapter 2 carries on: 4, 5 -->
<section page-start="1" page-prefix="A-">…</section>           <!-- appendix: A-1, A-2 -->
```

- `{page}` (in a region or a `text-at`) prints the page's number in its format and prefix: `ii`, `19`, `A-1`. `{pages}` counts the pages of the run, from one `page-start` to the next or the end, in the run's format and without the prefix: "Page ii of iv", "Page 1 of 5". A file of invoices sets `page-start="1"` on each section, so each says "Page 1 of 2".
- `page-start` above 1 continues a count from outside the file, such as volume 2 from 321. Below 1 is an error.
- The table of contents' `page`, a cross-reference's `{bookmark-page}` and the viewer's page box show the same number: the PDF gets `/PageLabels` with a range at each section that sets any of the three. A document that sets none gets no labels.
- Past z, page letters repeat one letter, `aa`, `bb`, `cc`, as viewers count page labels, where a list's go `aa`, `ab`. A number past 3999 in letters or numerals is written in decimal.
- Page tokens work only in a region and a `text-at`, not in the flow.
- `page="odd"` and `page="even"` on a region or a layer follow the printed number, in any format and after any prefix: a section that starts on page 4, by `page-start` or by counting on, shows its `even` regions and layers on its first page and its `odd` ones on its second. `first`, `last` and ranges such as `2-last` count the section's own pages, whatever is printed on them, so `2-last` leaves out a chapter's opening page wherever it starts.

### A page that grows

`grow` lets a section's page grow to fit its content, where it would start a new page or squeeze it: `grow="height"`, `grow="width"` or `grow="width height"`. `size` is then the starting size, the smallest the page can be. Use it for a till receipt, one page as long as the order on a roll the printer cuts where the page ends, and for a table wider than the page, which gets a page as wide as its columns need.

```xml
<section size="80mm 40mm" grow="height">
    <layout margin="4mm">
        <text font-size="l" align="center">The Harbour Café</text>
        <divider/>
        <table cols="15pt auto 35pt" gap="xs">
            <tr data-source="lines">
                <td><text data-value="qty">1</text></td>
                <td><text data-value="item">Item</text></td>
                <td><text align="right" data-value="price">0.00</text></td>
            </tr>
        </table>
        <divider/>
        <row justify="between"><text bold="true">Total</text><text bold="true" data-value="total">0.00</text></row>
        <region pin="bottom"><text font-size="s" align="center">Thank you</text></region>
    </layout>
</section>

<section grow="width">
    <layout margin="36pt">
        <table cols="auto auto auto 160pt"> … </table>
    </layout>
</section>
```

```text
// builder: L.section({ size: '80mm 40mm', grow: Grow.Height }, [...])              Node
// builder: new SectionAttr(Size: "80mm 40mm", Grow: Grow.Height)                    .NET
// builder: new SectionAttr(size: '80mm 40mm', grow: Grow::Height)                   PHP
// builder: SectionAttr(size='80mm 40mm', grow=Grow.HEIGHT)                          Python
// builder: new SectionAttr().size("80mm 40mm").grow(Grow.HEIGHT)                    Java
```

In the builders `grow` takes `Grow.Width`, `.Height` or `.WidthHeight` (`Grow::` in PHP; `Grow.WIDTH`, `.HEIGHT` and `.WIDTH_HEIGHT` in Python and Java).

- **Height:** the flow is one page, as tall as the content and the layout's margin, never shorter than `size`. The header, the footer and the footnotes are on it, and `break-before`, `break-after` and `keep-next` start no new page.
- **Width:** the page grows until nothing is squeezed. Each `auto` column of a table is as wide as its cells on one line, but beside a `%` column, whose share comes first, a long cell can still wrap, between its words, while the `%` columns leave room. A column with a width of its own (`160pt`) keeps it and wraps its cells: give a column of long notes one, or it goes on one line. `fr` and `%` columns are measured as `auto` columns for the growth, then take their share of the grown page, so a long cell can still wrap there, and a word longer than the share can break. A `%` column is a share of the whole table, so the page grows until the columns with a width of their own fit beside it, with room for the longest words of the `auto` and `fr` columns together, which the `fr` columns split by their shares: `cols="400pt 50%"` makes a table at least 800pt wide. `%` columns that add up to the whole table leave the other columns no room, on any page. Close to the whole, beside a gap or another column, they need a page wider than 14,400pt, the largest a page grows to, which is an error: write equal columns as `1fr 1fr 1fr`, not `33.33%` each. A box or an image of a fixed width grows the page too. Paragraphs and code never widen it: they wrap at its width.
- **On a grown page** the footer and the notes of the footnotes sit right under the content, at the foot of the page. `height="fill"` is as tall as its content (on a page that didn't grow, it takes the rest of the starting size), and `height="full"` the room of the starting size: neither grows the page. The flow is laid out at the final width, so a divider above a wide table spans the page. A layer's `anchor` places against the grown page; plain `x` and `y` stay from the top left. The background and the ruling cover the whole page.
- **Limits:** a page grows to 14,400pt (200in) at most in each size, the largest PDF 1.7 recommends; content that needs more is an error that names the section, `the page of section 1 would grow past 14,400 pt (200 in) in height, the largest page PDF 1.7 recommends`. `grow` with `columns` above 1 or an inset is an error. Without `grow` the section paginates.

### Columns

`columns` sets the section's flow, its `<layout>` or its `<markdown>`, in columns: it runs down the first, on at the top of the next, and on to the next page after the last. Each column fills like a small page. Use it for long text or long lists of short items, above all ones from `data-source`, which can't be split into a `row` of `column`s by hand: glossaries, price lists, directories, small print, newsletters.

```xml
<section columns="3" column-gap="m" column-rule="0.5pt #c5ccd6" column-fill="balance">
    <layout margin="40pt">
        <region pin="top"><text font-size="xl">The Harbour Chandlery</text></region>
        <column data-source="items" gap="xs">
            <row gap="s">
                <text font-size="s" data-value="name">Item</text>
                <text width="fill" align="right" font-size="s" data-value="price">0.00</text>
            </row>
        </column>
    </layout>
</section>
```

- Regions pinned `top` and `bottom`, footnotes and layers keep the full width; the notes go under all the columns, numbered column by column.
- What ends a page ends a column: `break-before` moves to the next column; `break-after` and `keep-next` act per column. A new page is a new section.
- A text splits between lines across columns, a table between rows with its header row repeated at the top of each column. `width="fill"` is the column's width; a fixed width wider than a column runs over the gap.
- `column-rule` runs from the top of the columns to the foot of the tallest on the page, only between columns that hold something, and skips an inset across its gap.
- `column-fill="balance"` levels only the last page, to the least height that holds what is left; a node that isn't cut can leave it a little uneven. `auto` fills the last page in order.
- `column-gap`, `column-rule` and `column-fill` are ignored with one column. No hyphenation: avoid `align="justify"` in narrow columns.

| Combination | Structure |
|---|---|
| Layout only | `<layout>` |
| Layers over the layout | `<layout>` then `<layer>`s |
| Layers under the layout | `<layer>`s then `<layout>` |
| Both | `<layer>`s, `<layout>`, `<layer>`s |
| Layers only (one page) | `<layer>`s |

A second `<layout>` in a section is an error: put all of its flowing content in the first. A `<layout>` and a `<markdown>` in one section is an error too.

## Layout

`<layout>` is the document-flow container. It holds layout elements and pinned regions. Content auto-paginates — the engine breaks pages automatically. An element taller than a page that can't split (an image, a frame, a box with a `height` or `paginate="no"`) starts a page and is cut at its bottom, above the footer, and what follows starts the next page.

| Attribute | Default | Meaning |
|---|---|---|
| `margin` | `36pt` | Space between the page edges and the flowing content and its regions: one value, or two to four (`SpacingValue`: top, right, bottom, left), each a length or a space token |

The margin is the flow's alone. A layer ignores it and measures from the page edges.

```xml
<layout margin="48pt">
    <!-- layout elements go here -->
    <column gap="m"> … </column>

    <!-- pinned region: reserved at an edge, not part of the flow -->
    <region pin="bottom" page="each">
        <text align="center" color="text-muted">Page footer</text>
    </region>
</layout>
```

### Regions

`<region>` pins content to an edge of the content area on specific pages.

```xml
<region pin="top"    page="each"> … </region>   <!-- header on every page -->
<region pin="bottom" page="each"> … </region>   <!-- footer on every page -->
<region pin="top"    page="first"> … </region>  <!-- only on first page -->
```

`pin` values: `top`, `bottom`, `inset`.  
`page` values: `each`, `first`, `last`, `odd`, `even`, or numeric range `1-3`. `odd` and `even` follow the printed page number, and `first`, `last` and ranges count the section's own pages (see [Page numbers](#page-numbers)).

`pin` chooses the edge wherever a region is written among the flow, and regions on one edge stack in the order written (a header and a first-page banner can both be `pin="top"`).

### Insets

`<region pin="inset">` is a block at a spot inside the section's [columns](#columns), or inside a one-column flow, that the flow goes around: the columns it covers fill above it and carry on below it. It holds any layout content.

```xml
<section columns="4" column-gap="m">
    <layout margin="36pt">
        <region pin="inset" col="2" colspan="2" top="110pt" height="210pt">
            <img name="photo" width="fill" height="160pt"/>
            <text font-size="s">The quay at the evening tide.</text>
        </region>
        <text>…the article…</text>
    </layout>
</section>
```

| Attribute | Meaning |
|---|---|
| `top`, `height` | required: from the top of the columns, under the headers, and its exact height. Content taller than it is clipped |
| `col`, `colspan` | the first column it covers, from 1, and how many (both default 1); past the section's `columns` is an error |
| `page` | as any region's; default `each` |

- It is never cut: one whose `top + height` reaches below the room the headers and footers leave on a page it is on is an error. `col`, `colspan`, `top`, `height` on a region pinned `top` or `bottom` are errors.
- Footnotes give way to it: a line whose note would need room above the inset's foot goes on to the next page with its note.
- `page="last"` goes on the last page of the flow filled without it; if it then pushes text on to a new page, it stays one page before the end, with no error.
- Several insets per layout are fine; overlapping ones each keep the flow out and draw in the order written.

### Running headers

A header or a footer can show text from its own page. `capture="name"` on a `<text>` in the flow records its words, and `<text capture-ref="name"/>` in a region shows what was recorded, as of the page it is on.

```xml
<layout>
    <region pin="top">
        <row gap="m">
            <text width="fill" font-size="s" color="text-muted" capture-ref="chapter" capture-fallback="Front matter"/>
            <text font-size="s" color="text-muted">Page {page}</text>
        </row>
    </region>
    <column gap="m" paginate="break-before">
        <text font-size="xl" capture="chapter">Chapter 1: The Lamp Room</text>
        <text> … </text>
    </column>
</layout>
```

- `capture-mode` on the `capture-ref` text picks among the texts captured under the name on that page: `last` (default) or `first`. A dictionary header takes the first and last entry from one `capture="entry"` on every entry: `<text capture-ref="entry" capture-mode="first"/> – <text capture-ref="entry" capture-mode="last"/>`.
- The page that holds a capture counts it, the text above it on that page included. A page where nothing is captured shows the latest value of an earlier page, and before any, `capture-fallback` (nothing by default). Each section starts with nothing captured. A text that splits across pages is recorded where it starts.
- A table's `thead` that repeats on each page the table continues on records its `capture` once, on the page where the table starts. The copies on later pages are drawn but capture nothing, so they do not put the header's words back over what the rows captured since.
- All four attributes are on the layout `<text>`, not on `<text-at>`. A text cannot have both `capture` and `capture-ref`.
- A `capture-ref` text always takes its line, whatever it shows: one line, or `max-lines`. A longer value is cut there, and ends in dots with `ellipsis="true"`.

### Page breaks

`paginate` on a box, a `<text>`, a `<table>`, an `<img>` or a `<barcode>` says where it falls in the page flow:

| Value | Effect |
|---|---|
| `no` | Never split: it moves whole to the next page when it does not fit |
| `break-before` | It starts a new page |
| `break-after` | The element after it starts a new page |
| `keep-next` | It stays on one page with the element after it |

`break-before`, `break-after` and `keep-next` act on the children of `<layout>` only: inside a `<column>` or any other box they do nothing. A heading kept with what follows it goes in the layout beside it, not in a column with it. `no` works at any depth.

**`keep-next`** is for a heading, a caption or a label above what it names. When the element after it doesn't fit in the room left on the page, the two move to the next page together, so the heading isn't left alone at the foot of the page. An element that splits starts on the page instead when its first part fits there: a table with its header and a row, a text with its first `orphans` lines (two by default). The heading then stays with that first part. Before v0.30.0 the two moved to the next page whenever the second didn't fit whole, and left the page half empty.

```xml
<layout margin="48pt">
    <text font-size="l" bold="true" paginate="keep-next">Line items</text>
    <table cols="3fr 1fr">
        <thead><td padding="s"><text bold="true">Item</text></td><td padding="s"><text bold="true">Amount</text></td></thead>
        <tr><td padding="s"><text>Design</text></td><td padding="s"><text>1,200.00</text></td></tr>
        <tr><td padding="s"><text>Build</text></td><td padding="s"><text>4,800.00</text></td></tr>
    </table>
</layout>
```

- Elements with `keep-next` one after another, a chapter title over a section title, go on to the next page together, as many as it holds with the element after them.
- It does nothing when the element is already at the top of its page, or when the two together are taller than a page: a heading above a long table that can't start on the page stays behind. With `debug="true"` on the heading, that case writes `keep-next ignored` in red in the PDF.
- In a table, `keep="with-next"` on a `<tr>` keeps rows together (see `<table>`), and a Markdown heading is kept with the block after it the same way.
