# Lpdf features

What Lpdf officially supports, area by area: the version each feature is
in since, where it stops, and its page in the docs. Checked against the
engine of v0.39.0.

- **Since** is the first version that has the feature as this file describes it.
- **Refused** means the render stops with an error that says what to change. Lpdf repairs nothing in a document by itself.
- What this file doesn't list is not supported.
- The same document gives the same PDF in every SDK: JavaScript, Python, Java, C# and PHP. Options and methods, such as `createdOn` and `loadImage`, are named here as JavaScript names them, and each SDK has them in its own case.
- JavaScript runs on Node.js 20 or later, or [in a
  browser](#javascript-in-a-browser). Python, Java and C# need their
  runtime and nothing else: Python 3.11, Java 17 and .NET 8, or later. PHP
  8.2 or later needs `ext-dom` too, and either `ext-ffi` on Linux with
  glibc 2.17 or newer (x86_64, arm64) or the `wasmtime` program on the
  `PATH`: see [Installation](https://lpdf.io/docs/install/).

**Areas:** [PDF standards and output](#pdf-standards-and-output) ·
[What combines with what](#what-combines-with-what) · [Images](#images) ·
[Color](#color) · [Fonts and text](#fonts-and-text) · [Layout](#layout) ·
[Barcodes](#barcodes) · [Charts](#charts) · [Forms](#forms) ·
[Graphics](#graphics) · [Attachments](#attachments) ·
[Stamping existing PDFs](#stamping-existing-pdfs) ·
[Merging PDFs for print](#merging-pdfs-for-print) ·
[Splitting PDFs for print](#splitting-pdfs-for-print) ·
[Data binding](#data-binding) ·
[Constants in the SDKs](#constants-in-the-sdks) ·
[JavaScript in a browser](#javascript-in-a-browser) ·
[Command line and agent skill](#command-line-and-agent-skill) ·
[Render limits](#render-limits)

## PDF standards and output

A document asks for a standard, for encryption and for linearization in its `<output>` element, and without one of the standards the file is a plain PDF. The column *Written with* says where each of the others is set. Which standard fits which job: [Standards and print](https://lpdf.io/docs/standards/).

| Supported | Written with | Since | Docs |
|---|---|---|---|
| PDF/A-2b and PDF/A-2u (ISO 19005-2) | `pdfa="2b"`, `pdfa="2u"` | 0.31.0 | [PDF/A](https://lpdf.io/docs/pdfa/) |
| PDF/A-2a, the tagged level | `pdfa="2a"` | 0.33.0 | [PDF/A, level a](https://lpdf.io/docs/pdfa/#level-a) |
| PDF/A-3b, PDF/A-3u and PDF/A-3a (ISO 19005-3), which carry attachments of any kind | `pdfa="3b"`, `pdfa="3u"`, `pdfa="3a"` | 0.33.0 | [PDF/A](https://lpdf.io/docs/pdfa/) |
| Factur-X 1.09.2 and ZUGFeRD 2.5.2 e-invoices, in the profiles MINIMUM, BASIC WL, BASIC, EN 16931, EXTENDED and XRECHNUNG | an attachment named `factur-x.xml` or `xrechnung.xml` in a PDF/A-3 document | 0.33.0 | [Factur-X / ZUGFeRD, attach the XML yourself](https://lpdf.io/docs/factur-x-zugferd/#attach-the-xml-yourself) |
| A Factur-X / ZUGFeRD invoice made from its XML: the values read through a map into a template or into code, the file made PDF/A-3, and the XML attached | `LCrossIndustryInvoice.generatePdf`, `extractInvoiceData` and `defaultInvoiceMap` | 0.36.0 | [Factur-X / ZUGFeRD, from the invoice XML](https://lpdf.io/docs/factur-x-zugferd/#from-the-invoice-xml) |
| PDF/UA-1 (ISO 14289-1), a tagged PDF for screen readers | `pdfua="1"` | 0.32.0 | [PDF/UA](https://lpdf.io/docs/pdfua/) |
| PDF/X-4 (ISO 15930), for commercial printing, with the press profile as its output intent | `pdfx="4" profile="…"` | 0.32.0 | [PDF/X](https://lpdf.io/docs/pdfx/) |
| Encryption with AES-256, a user and an owner password, and seven permissions | `encrypt="aes-256" allow="…"` | 0.31.0 | [Encryption](https://lpdf.io/docs/encryption/) |
| Encryption with RC4-128, for readers that cannot open AES-256 | `encrypt="rc4-128"` | 0.31.0 | [Encryption](https://lpdf.io/docs/encryption/#cipher) |
| Linearization (ISO 32000-1, Annex F), which readers call fast web view | `linearize="true"` | 0.32.0 | [Fast web view](https://lpdf.io/docs/fast-web-view/) |
| Print-only and screen-only content, as optional content groups | `ocg="print"`, `ocg="screen"` on an element | 0.32.0 | [Print and screen content](https://lpdf.io/docs/print-and-screen/) |
| Bleed, with a TrimBox and a BleedBox on every page | `bleed` on `<document>` or `<section>` | 0.32.0 | [PDF/X, bleed](https://lpdf.io/docs/pdfx/#bleed) |
| Metadata: title, author, subject, keywords and creator | `<meta>` | 0.24.0 | [All elements](https://lpdf.io/docs/xml/elements/#meta) |
| The document's language, as a language tag such as `en-US`, which every file carries, tagged or not: a read-aloud voice and a screen reader read the text in it. A `lang` that is not a language tag is refused | `lang` on `<meta>` | 0.39.0 | [All elements, meta](https://lpdf.io/docs/xml/elements/#meta) |
| The creation date, as an ISO 8601 date, or date and time | `createdOn` in the render options | 0.31.0 | [PDF/A, the date](https://lpdf.io/docs/pdfa/#the-date) |
| Bookmarks, the outline a viewer shows, in 6 levels | `<bookmark>` | 0.25.0 | [Bookmark](https://lpdf.io/docs/doc/layout/bookmark/) |
| Page labels, so a viewer's page box shows the printed numbers | `page-start`, `page-format`, `page-prefix` on `<section>` | 0.32.0 | [Section, page numbers](https://lpdf.io/docs/doc/section/#page-numbers) |

### PDF/A

- `pdfa` takes `2a`, `2b`, `2u`, `3a`, `3b` and `3u`, and no other value.
- The render needs `createdOn`: the engine has no clock. A render without it, or with one that is not a date, is refused.
- Refused, since a PDF/A file embeds every font: text in a built-in font (`the text "…" is in Helvetica, a font built into PDF readers, which is not embedded`), a declared font whose file was not loaded, a font whose license forbids embedding, and a character its font has no glyph for.
- Refused, since the sRGB output intent covers RGB colors only: a CMYK color or gradient, and a spot color whose `value` is `cmyk()`.
- A form field is carried at every level, text, dropdown, checkbox and radio button, set in the font around it (`font` on the document or a box). The font of a text field a user can type in is embedded whole, so that what is typed has glyphs. Each widget prints, as a link does. At level a the field is not a Form element of the file's structure, which PDF/UA asks and refuses a field for.
- Refused, as a font is: a field in a built-in font (`the form field 'name' is in Helvetica, a font built into PDF readers, which is not embedded`), and a field whose value or options have a character its font has no glyph for.
- Refused: a push button (`the push button 'name' can't be in a PDF/A file yet`), since PDF/A asks a button's appearance to be a set of states, which macOS Preview doesn't draw for a push button, and a barcode's printed digits (`hrt`), drawn in Helvetica.
- Refused: `encrypt` (`pdfa="2b" and encrypt don't go together`) and `pdfx` on the same `<output>`.
- Refused at part 2: attachments, since a PDF/A-2 file carries only files that are PDF/A themselves. Part 3 carries files of any kind.
- Refused at level a: a character of Unicode's private use area.
- Print and screen content shows everywhere: PDF/A has no switching between the two.

Each error is listed under [PDF/A, errors](https://lpdf.io/docs/pdfa/#errors). Lpdf's tests validate a document at each of the six levels with veraPDF on every change.

### Factur-X and ZUGFeRD

- The invoice is a PDF/A-3 document. `factur-x.xml` or `xrechnung.xml` in a document without `pdfa`, or with a level of part 2, is refused.
- Lpdf reads the profile from BT-24 of the XML and writes the Factur-X metadata. It checks nothing else in the XML: the invoice's content is the caller's to check.
- Refused: XML that does not parse or is not UTF-8, a BT-24 that is missing or names none of the six profiles, and `factur-x.xml` beside `xrechnung.xml` in one document.
- `facturx-strict="true"` also refuses an invoice file whose `mime` is not `text/xml`, an invoice `relationship` its profile doesn't allow, and another attachment with no `mime` or of a format the spec doesn't list.
- The legacy ZUGFeRD 2.0 metadata, and document types other than an invoice, are not written.

Each error is listed under [Factur-X / ZUGFeRD, errors](https://lpdf.io/docs/factur-x-zugferd/#errors). Lpdf's tests check an invoice of each profile with the Mustang CLI on every change.

`LCrossIndustryInvoice` starts from an invoice's XML, a Cross Industry Invoice, and never writes one:

- It reads the profiles BASIC, EN 16931, EXTENDED and XRECHNUNG. MINIMUM and BASIC WL are refused: their XML is only a booking aid, and the lines their PDF shows are not in it.
- A map names where each value sits in the XML: Lpdf's default map, which has the values EN 16931 numbers but the parties' identifiers BT-29, BT-46, BT-60 and BT-71, what a line may hold several of, and an attached file's content ([The default invoice map](https://lpdf.io/docs/invoice-map/)), or one of the caller's. Each path of the map is checked against FeRD's EXTENDED schema before the invoice is read, and a value whose path may find several is refused. Paths have a closed form: elements, an attribute at the end, and a test in `[ ]` on an attribute or a child's text.
- A value the map marks `required` and the invoice lacks is refused, and so is a value that finds several in the invoice.
- `generatePdf` checks a template's paths under the map's prefix against the map, makes the file PDF/A-3b, or keeps the template's 3a or 3u, and attaches the XML as `factur-x.xml`, or `xrechnung.xml` for XRECHNUNG. Refused: another PDF/A level, `encrypt`, `pdfx`, and a document that declares the invoice file itself.
- The invoice's XML is not validated in full: XML with a DTD, and XML of more than 2,000,000 nodes, are refused, and the rest of its content is the caller's to check.

Each error is listed under [Factur-X / ZUGFeRD, what it checks](https://lpdf.io/docs/factur-x-zugferd/#what-it-checks). Lpdf's tests read an invoice of each case of the default map to its expected values, and check the files `generatePdf` makes with the Mustang CLI on every change.

### PDF/UA

- `pdfua` takes `1`, and no other value.
- The tags come from the document's own elements: paragraphs, headings (`role="h1"` to `"h6"`), tables with the header cells of their `<thead>`, lists, links, footnotes, the table of contents, and images, barcodes, charts and layers with their `alt`. Headers, footers, backgrounds and borders are marked as decoration.
- Refused: no `title` or no `lang` on `<meta>`, an `<img>`, a `<barcode>` or a `<chart>` of the layout without `alt` outside a header or a footer, a first heading that is not an `h1`, and a heading that skips a level going down.
- Refused, as for PDF/A: text in a built-in font, a font whose file was not loaded or whose license forbids embedding, a character its font has no glyph for, and a barcode's printed digits.
- Refused: a form field, which a PDF/UA file holds as a Form element of its structure (`the form field 'name' can't be in a PDF/UA file yet`). A field in a header or a footer is refused too.
- Refused: an encrypted file whose `allow` leaves out `accessibility`.
- Refused: bulk records (`a bulk table is not tagged for a reader`).
- The render needs `createdOn`.
- A header in the first column of each row of a table is not marked as one.

Each error is listed under [PDF/UA, errors](https://lpdf.io/docs/pdfua/#errors). Lpdf's tests validate a document with veraPDF's PDF/UA-1 profile on every change.

### PDF/X

- `pdfx` takes `4`, and no other value. PDF/X-1a is not written.
- `pdfx` and `profile` need each other. The profile is an ICC printer profile, in gray, RGB or CMYK, which the printer gives out: Lpdf bundles none. A display profile, such as sRGB, is refused.
- RGB colors and images are tied to sRGB, CMYK colors stay CMYK, and spot colors stay inks of their own. Opacity, shadows and gradients are kept.
- Links print their content and are not clickable, since PDF/X allows no link annotations, with `pdfua` too. Bookmarks stay.
- The file is the print version of print and screen content: screen content stays in the file, off. With `pdfua` as well, everything shows.
- Refused: no `title` on `<meta>`, a render without `createdOn`, text in a built-in font, a font whose file was not loaded or whose license forbids embedding, a character its font has no glyph for, a barcode's printed digits, and a form field.
- Refused: a CMYK color or gradient, or a spot color whose `value` is `cmyk()`, when the press profile is a gray or an RGB one.
- Refused: `encrypt`, `pdfa` and attachments on the same document.

Each error is listed under [PDF/X, errors](https://lpdf.io/docs/pdfx/#errors).

### Encryption

- The document says that it is encrypted, with which cipher and what a reader may do, in its `<output>`, since 0.31.0. The passwords come with each render call.
- `allow` names what a reader may do without the owner password: `print`, `modify`, `copy`, `annotate`, `fill-forms`, `accessibility`, `assemble`, or `all`. What it doesn't name is denied.
- The owner password is required. Refused: a document that asks for encryption rendered without one, passwords for a document that doesn't ask for encryption, and passwords together with `skipEncryption`.
- Refused: `allow` without `encrypt`, a word in `allow` that is not one of the eight, and a cipher that is not `aes-256` or `rc4-128`.
- A password is read as UTF-8 and cut at 127 bytes for AES-256 and at 32 for RC4-128. Lpdf does not prepare it with SASLprep.
- An AES-256 render uses a fresh random key, so the same document gives two different files. RC4-128 gives the same bytes.
- Attachments are encrypted with the rest of the file.

Each error is listed under [Encryption, errors](https://lpdf.io/docs/encryption/#errors).

### Print and screen content

- `ocg` takes `print` or `screen`, on every element that draws. Any other value is refused.
- Hidden content keeps its place in the layout, and stays in the file.
- A link in print content is not clickable.
- Refused: a form field in print content (`a form field can't be ocg="print"`).

## What combines with what

Two settings of `<output>` on one document:

| | PDF/A | PDF/UA | PDF/X | Encryption | Linearization | Attachments |
|---|---|---|---|---|---|---|
| **PDF/A** | | Yes | Refused | Refused | Yes | PDF/A-3: yes. PDF/A-2: refused |
| **PDF/UA** | Yes | | Yes | Yes, when `allow` names `accessibility` | Yes | Yes |
| **PDF/X** | Refused | Yes | | Refused | Yes | Refused |
| **Encryption** | Refused | Yes, when `allow` names `accessibility` | Refused | | Yes: encrypted first, linearized last | Yes: the files are encrypted too |
| **Linearization** | Yes | Yes | Yes | Yes | | Yes |
| **Attachments** | PDF/A-3: yes. PDF/A-2: refused | Yes | Refused | Yes | Yes | |

A Factur-X invoice is a PDF/A-3 file, so it combines as PDF/A-3 does: with PDF/UA and with linearization, and with neither PDF/X nor encryption. Docs: [What combines with what](https://lpdf.io/docs/combinations/), with the error of each refusal.

What a document holds, in each kind of file. A file of two standards keeps
to both columns: what either refuses is refused, and what either asks, such
as an `alt`, is asked. A file can't keep to both in two rows, links and
print and screen content, and those two say which standard a file of PDF/UA
and PDF/X follows.

| Content | Plain PDF | PDF/A | PDF/UA | PDF/X |
|---|---|---|---|---|
| Text in an embedded font | Yes | Yes | Yes | Yes |
| Text in a built-in font | Yes | Refused | Refused | Refused |
| Form fields | Yes | Yes, in an embedded font, but no push button | Refused | Refused |
| A barcode's printed digits (`hrt`) | Yes | Refused | Refused | Refused |
| RGB colors: hex, `rgb()`, `hsl()` | Yes | Yes | Yes | Yes, tied to sRGB |
| CMYK colors, and spot colors with a `cmyk()` value | Yes | Refused | Yes | With a CMYK press profile: yes. With a gray or an RGB one: refused |
| Spot colors with an RGB value | Yes | Yes | Yes | Yes |
| Opacity, shadows and gradients | Yes | Yes | Yes | Yes |
| Images of every format, SVG included | Yes | Yes | Yes, each with an `alt` | Yes |
| Charts | Yes | Yes | Yes, each with an `alt` | Yes |
| Links | Clickable | Clickable | Clickable, and tagged | Printed, not clickable, with PDF/UA too: a screen reader reads the link's text as text |
| Bookmarks | Yes | Yes | Yes | Yes |
| Print and screen content (`ocg`) | The viewer switches it | Everything shows | Everything shows, with PDF/X too | The print version: screen content is off |
| Bulk records (`bulk`) | Yes | Levels b and u: yes. Level a: refused | Refused | Yes |

## Images

An image is declared in `<assets>`, and its bytes come from its `src`,
which the SDK reads, in Java and C# through the engine's `srcFallback`, or
from `loadImage` on the engine. JavaScript [in a
browser](#javascript-in-a-browser) reads no `src`. The engine tells the
format from the file's bytes. An image is never stretched. Docs:
[Image](https://lpdf.io/docs/doc/layout/img/).

| Format | Since | Read | Refused |
|---|---|---|---|
| JPEG | 0.24.0 | A gray or an RGB JPEG, which goes into the PDF as it is. A gray one is written as gray since 0.35.0 | A CMYK JPEG, and one of 2 components, since 0.35.0 (`the JPEG is in CMYK, which Lpdf doesn't read: save it in RGB`) |
| PNG | 0.24.0 | Gray, RGB and RGBA at 8 or 16 bits, and a palette at 8 bits. The alpha channel of an RGBA PNG is kept, and, since 0.35.0, the transparent color of a gray or RGB PNG and the transparent entries of a palette | Gray with alpha, fewer than 8 bits, and, since 0.35.0, an interlaced PNG (`the PNG is interlaced, which an image does not read: save it without interlacing`) |
| WebP | 0.35.0 | A still image, with its alpha channel | An animated one |
| GIF | 0.35.0 | A still image, with its transparent color | An animated one |
| TIFF | 0.35.0 | Gray or RGB at 8 or 16 bits a sample, with alpha or without, and gray without alpha at 1, 2 or 4 bits; uncompressed, LZW, Deflate, PackBits or Group 4 fax | Samples of 32 bits, signed or floating-point samples, CMYK, JPEG compression, Group 3 fax, a color palette, gray with alpha that stores white as zero, a plane for each color, and several pages |
| BMP | 0.35.0 | Palettes of 1, 4 and 8 bits, run-length encoded or not, and 16, 24 and 32 bits to a pixel, with alpha when the file has an alpha mask | A BMP that holds a JPEG or a PNG |
| SVG | 0.35.0 | Drawn as vector: see below | See below |
| AVIF, HEIC, JPEG 2000 | | | Refused, with an error that names the format and the ones to use: `AVIF/HEIC images are not supported; use JPEG, PNG, WebP, GIF, TIFF, BMP or SVG` |

- The raster formats other than JPEG go into the PDF as their pixels, compressed without loss, and their pixels count toward the render's [memory cap](#render-limits).
- The engine does not fetch URLs or read data URIs.
- Details and each refusal's way out: [Image, formats](https://lpdf.io/docs/doc/layout/img/#formats).

### SVG

- **Drawn:** `path`, `line`, `polyline`, `polygon`, `rect`, `circle` and `ellipse`, a `marker` at each vertex of its path, `svg`, `g`, `defs`, `use` of an element of the same file, `clipPath`, and `transform` on any element.
- **Painting:** `fill`, `stroke`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `stroke-miterlimit`, `stroke-dasharray`, `stroke-dashoffset`, `fill-rule`, `opacity`, `fill-opacity` and `stroke-opacity`, as attributes, in a `style` attribute or in a `<style>` block.
- **Colors:** `#rgb`, `#rrggbb`, `rgb()`, a color name, `none`, and `currentColor`, which is the color of the text where the image sits.
- **Refused,** with an error that names the tag: `text`, an `image` inside
  the SVG, `foreignObject`, a gradient, `mask`, `filter`, `pattern`,
  `mix-blend-mode`, a `clipPath` whose shapes have different `clip-rule`
  values or bounding boxes that overlap, a `clip-path` on a shape of a
  `clipPath`, and any reference to another file or a URL. A gradient, a
  mask, a filter or a pattern is refused where something uses it: one the
  SVG defines and never uses is no reason to refuse it.
- **Limits,** each refused with an error that names it: 100,000 elements
  once `use`, marker and clip path references are followed, 1,000,000 path
  commands, 100 levels of nesting, 400,000 XML nodes, entities that expand
  to 1,000,000 bytes, and entities that name one another more than 10 levels
  deep.
- Animation and scripts are left out of the picture.
- Docs: [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg).

## Color

Which form of color is for what, and the press profile, bleed and print-only content of a job for a printer: [Color and print](https://lpdf.io/docs/color-and-print/).

| Supported | Since | Docs |
|---|---|---|
| Hex colors, and named colors in `<tokens>` | 0.24.0 | [Colors](https://lpdf.io/docs/xml/schema/#colors) |
| `rgb()` and `hsl()`, written to the PDF as RGB | 0.31.0 | [Colors](https://lpdf.io/docs/xml/schema/#colors) |
| `cmyk()`, written to the PDF as CMYK | 0.31.0 | [Colors](https://lpdf.io/docs/xml/schema/#colors) |
| Spot colors, each an ink printed from its own plate, with tints from 0% to 100% and overprint | 0.35.0 | [Spot colors](https://lpdf.io/docs/xml/schema/#spot-colors) |
| Linear and radial gradients, of two colors or of stops | 0.28.0 | [Gradients](https://lpdf.io/docs/xml/schema/#gradients) |
| The sRGB output intent of a PDF/A file | 0.31.0 | [PDF/A](https://lpdf.io/docs/pdfa/#what-the-file-gets) |
| The press profile of a PDF/X file, an ICC printer profile in gray, RGB or CMYK | 0.32.0 | [PDF/X, the press profile](https://lpdf.io/docs/pdfx/#the-press-profile) |

- RGB and CMYK colors can share a document and a page. Lpdf never converts between the two.
- A color has no alpha: `rgba()` is refused. Opacity is set on a layer, a box or a shadow.
- Content that is faded is blended in RGB, its `cmyk()` colors included.
- A color is read strictly. Refused: a malformed color, a value out of its range, a percentage in `rgb()`, `hsl()` without its `%`, commas mixed with spaces, and a color name the tokens don't define.
- A gradient's colors are all CMYK, all RGB, or all tints of one spot color. One that mixes them is refused.
- A gradient fills a `background` or a `fill`. As a text color, a stroke or a border it is refused.
- Only a spot color takes a tint. Refused: a tint of another color, a tint out of its range, a spot color declared twice, two spot colors with one ink, and an ink named `All`, `None`, `Cyan`, `Magenta`, `Yellow` or `Black`.
- Lpdf ships no ink library: a spot color's ink name and the color that stands in for it on screen are the document's.

## Fonts and text

| Supported | Since | Docs |
|---|---|---|
| The standard PDF fonts Helvetica, Times and Courier, built in, in four faces each | 0.24.0 | [All elements, font](https://lpdf.io/docs/xml/elements/#font) |
| TrueType fonts (`.ttf`), embedded with only the glyphs the document uses | 0.24.0 | [Installation, images and fonts](https://lpdf.io/docs/install/#images-and-fonts) |
| OpenType fonts with CFF outlines (`.otf`), embedded the same way | 0.31.0 | [Installation, images and fonts](https://lpdf.io/docs/install/#images-and-fonts) |
| Variable fonts, with TrueType or CFF2 outlines, embedded at their default instance | 0.31.0 | [Installation, images and fonts](https://lpdf.io/docs/install/#images-and-fonts) |
| Text aligned left, center or right, and justified | 0.24.0 | [Text](https://lpdf.io/docs/doc/layout/text/) |
| Justified text in an embedded font, and text measured with each character's own width | 0.30.0 | [Text](https://lpdf.io/docs/doc/layout/text/) |
| Spans with their own font, color, underline, strikethrough or link | 0.24.0 | [Text, inline spans](https://lpdf.io/docs/doc/layout/text/#inline-spans-for-mixed-styling) |
| `line-height`, `max-lines` and `ellipsis` | 0.28.0 | [Text, capping a text](https://lpdf.io/docs/doc/layout/text/#capping-a-text) |
| No-break spaces, U+00A0 (`&#160;`, Markdown's `&nbsp;`) and the narrow U+202F (`&#8239;`): kept, and no line breaks at one | 0.39.0 | [Text, keeping words together](https://lpdf.io/docs/doc/layout/text/#keeping-words-together) |
| `widows` and `orphans`, from 1 to 10 lines | 0.25.0 | [Text, widows and orphans](https://lpdf.io/docs/doc/layout/text/#widows-and-orphans) |
| Footnotes, numbered by page, section or document | 0.29.0 | [Footnote](https://lpdf.io/docs/doc/layout/footnote/) |
| Code blocks and inline code, with `tab-size` from 1 to 16 | 0.30.0 | [Code](https://lpdf.io/docs/doc/layout/code/) |
| Markdown: CommonMark with tables, strikethrough and footnotes | 0.30.0 | [Markdown](https://lpdf.io/docs/doc/markdown/) |

- Helvetica, Times and Courier draw the Windows-1252 characters and `≥`,
  `≤`, `≠` and `≈`. They draw `?` for most other characters, so text in
  another script needs an embedded font: see [Markdown,
  styling](https://lpdf.io/docs/doc/markdown/#styling).
- A font with no glyph for a no-break space draws it as its space, so
  PDF/A, PDF/UA and PDF/X don't refuse it as a missing glyph. Helvetica,
  Times and Courier have none for U+202F, and draw it as their space too.
- Symbol and ZapfDingbats, the other two of PDF's 14 standard fonts, are not
  supported for text. A document may name them, but Lpdf writes their text
  as Windows-1252 codes, under glyph names the two fonts mostly lack, so
  what a viewer draws differs from one viewer to the next, and measures it
  with Helvetica's widths.
- A built-in font is not embedded, so PDF/A, PDF/UA and PDF/X refuse text in one.
- Lpdf does not hyphenate words: see [Section, columns](https://lpdf.io/docs/doc/section/#columns).
- A word wider than a whole line breaks at the last character that fits.
- A footnote goes in a `<text>` of the layout. In a table, a region or a `<text-at>` it is refused.
- A `<text>` holds words, `<span>`, `<code-span>` and `<fn>`, a `<text-at>` words, `<span>` and `<code-span>`, a footnote words and `<span>`, and a span or a code span words only. Any other element in one, such as an HTML `<b>`, `<a>` or `<br/>`, is refused with an error that names it and what the element around it holds (`unknown element in <text>, which holds words, <span>, <code-span> and <fn>`): see [Text, what a text holds](https://lpdf.io/docs/doc/layout/text/#what-a-text-holds).
- In Markdown, a `$` is text: there is no math. Raw HTML is left out with its words kept, except `<br>` and `<img>`, and an image at a URL is left out. A Markdown nests 31 quotes or 47 list items in one another at most: see [Markdown, how deep it nests](https://lpdf.io/docs/doc/markdown/#how-deep-it-nests).

## Layout

| Supported | Since | Docs |
|---|---|---|
| Page sizes A3, A4, A5, Letter and Legal, a custom width and height, portrait and landscape, set for the document or for each section | 0.24.0 | [XML schema, page sizes](https://lpdf.io/docs/xml/schema/#page-sizes) |
| The page sizes A0, A1, A2, A6, B4, B5 and Tabloid, by name, beside the five above. Any other paper size is a custom width and height, and the docs give the `size` to write for the common ones | 0.37.0 | [XML schema, page sizes](https://lpdf.io/docs/xml/schema/#page-sizes) |
| A named size is written as its paper is named, `size="A4"`, `size="Letter"`, in XML and in the `PageSize` constants of the SDKs. A name in lowercase, `a4`, is an error that lists the names | 0.38.0 | [XML schema, page sizes](https://lpdf.io/docs/xml/schema/#page-sizes) |
| `orientation` names the shape of the page, on a document and on a section, whatever size the page starts from: `portrait` is taller than wide and `landscape` wider than tall, so a `portrait` section turns the pages of a landscape document upright. A section with its own `size` and no `orientation` takes the size as written | 0.37.0 | [XML schema, orientation](https://lpdf.io/docs/xml/schema/#orientation) |
| Automatic pagination, with `paginate`: `no`, `break-before`, `break-after`, `keep-next` | 0.24.0 | [Layout, pagination rules](https://lpdf.io/docs/doc/layout/#pagination-rules) |
| Boxes: `column`, `row`, `grid` of 1 to 12 columns, `frame`, `divider` and `link`, with padding, gaps, backgrounds, borders and rounded corners | 0.26.0 | [Layout](https://lpdf.io/docs/doc/layout/) |
| A row's children as tall as the tallest child of their line (`align="stretch"`) | 0.39.0 | [Row, children as tall as their line](https://lpdf.io/docs/doc/layout/row/#children-as-tall-as-their-line) |
| Tables with `fr`, length and `%` columns, striped rows, and a header row that repeats on every page | 0.24.0 | [Table](https://lpdf.io/docs/doc/layout/table/) |
| `colspan`, `rowspan`, and `keep="with-next"` on a row | 0.29.0 | [Table](https://lpdf.io/docs/doc/layout/table/#spanning-columns) |
| `auto` table columns, `head-border` and `row-border` | 0.30.0 | [Table](https://lpdf.io/docs/doc/layout/table/#column-width-units) |
| Lists with bullets, numbers and checkboxes, nested | 0.30.0 | [List](https://lpdf.io/docs/doc/layout/list/) |
| Headers and footers (`<region pin="top">`, `"bottom"`) on every page, the first, the last, odd or even pages, or a range, with `{page}` and `{pages}` | 0.24.0 | [Layout, pinned regions](https://lpdf.io/docs/doc/layout/#pinned-regions) |
| Running headers, which show the heading of the page they are on | 0.28.0 | [Layout, running headers](https://lpdf.io/docs/doc/layout/#running-headers) |
| Page numbers that count on across sections, in decimal, letters or roman numerals, with a prefix | 0.32.0 | [Section, page numbers](https://lpdf.io/docs/doc/section/#page-numbers) |
| Links within the document, and a table of contents in an XML document | 0.25.0 | [Table of contents](https://lpdf.io/docs/doc/toc/) |
| Cross-references that print a bookmark's page and label | 0.32.0 | [Bookmark, referring to a bookmark](https://lpdf.io/docs/doc/layout/bookmark/#referring-to-a-bookmark) |
| A section's flow in 1 to 12 columns, with a gap, a rule, balancing, and inset blocks the text goes around | 0.33.0 | [Section, columns](https://lpdf.io/docs/doc/section/#columns) |
| A section's page that grows to fit its content, in width, in height or both, from `size` as the starting size (`grow`) | 0.36.0 | [Section, a page that grows](https://lpdf.io/docs/doc/section/#a-page-that-grows) |
| Design tokens: scales for space, text size, border, radius, width and grid, and named colors | 0.24.0 | [XML schema, tokens](https://lpdf.io/docs/xml/schema/#tokens) |
| A `line-height` row in the tokens | 0.28.0 | [XML schema, tokens](https://lpdf.io/docs/xml/schema/#tokens) |
| A `height` row in the tokens, and aliases | 0.29.0 | [XML schema, aliases](https://lpdf.io/docs/xml/schema/#aliases) |
| Lengths in `pt`, `mm` and `in` on every attribute that takes a length | 0.34.0 | [XML schema, units](https://lpdf.io/docs/xml/schema/#units) |

- A length is written with its unit. A few attributes also take a plain
  number, read as points: `font-size`; in a layer, the position of each
  element, the size and `radius` of a `rect`, the `r` of a `circle`, the
  `rx` and `ry` of an `ellipse`, the ends of a `line`, `stroke-width`,
  `stroke-dash` and the layer's `clip`; `bleed`; the `top` and `height` of
  an inset; the offsets of a `shadow`; the `r`, `stroke-width` and
  `stroke-dash` of a `<shape>`; the `stroke-width` of a chart; and the
  `step` of a ruling. A bare `0` needs no unit wherever a length goes. A
  length in another unit, such as `cm`, `px` or `em`, is refused
  everywhere.
- A `stroke-dash` is the lengths of the dashes and the gaps in turn,
  `"4pt 2pt"` or `"4 2"`, separated by spaces or commas. A part that is not
  a length, a negative part and a pattern of zeros are refused, with an
  error that names the part: `invalid stroke-dash '4pt 2cm': '2cm' is not
  a length in pt, mm or in, like 4pt`.
- A document nests 100 levels at most, `<lpdf>` included. A deeper one is refused: `is nested 101 levels deep, past the limit of 100`. Lists nest 47 deep. See [XML schema, document structure](https://lpdf.io/docs/xml/schema/#document-structure).
- A container narrower than 2.5 mm, or with a `height` set lower, holds no other containers.
- Every attribute is checked against the schema. Refused: a value that is not of its type, and an attribute the element doesn't have.
- A section holds any number of layers and at most one `<layout>` or one `<markdown>`. A second one is refused, and so is a `<layout>` directly in `<document>`.
- A table row and a grid row never split across pages. Content taller than a page that can't split is cut at the bottom of the page.
- `break-before`, `break-after` and `keep-next` take effect on elements directly inside `<layout>`.
- In a table, `auto` columns with `fr` columns are refused, and so are a row that spans more columns than the table has, a `rowspan` that runs past the last row, and a `rowspan` on a `<thead>`.
- A document has one table of contents at most. A second one is refused.
- A table of contents lists the bookmarks through data binding,
  `data-source="$toc"`, which a document built in code doesn't have: see
  [Table of contents, in the SDKs](https://lpdf.io/docs/doc/toc/#in-the-sdks).
- A `<bookmark>` in a layout needs an element after it in the same
  container. A section takes one of its own, for its first page, and a
  second is refused. A layer cannot hold one.
- An inset that reaches below the room the page leaves, and a `col` and `colspan` past the section's `columns`, are refused.
- A page is 3pt at least in each size, the smallest PDF 1.7 recommends: a smaller `size` on a document or a section is refused (`page size '80mm 0' is under 3pt high, the smallest page PDF 1.7 recommends`). See [XML schema, page sizes](https://lpdf.io/docs/xml/schema/#page-sizes).
- A page that grows in height holds its flow on one page, where `break-before`, `break-after` and `keep-next` start no new page. It grows to 14,400pt (200in) at most in each size: content that needs more is refused (`the page of section 1 would grow past 14,400 pt (200 in) in height, the largest page PDF 1.7 recommends`). `grow` with `columns` above 1 or an inset is refused.

## Barcodes

A barcode is never stretched. Docs: [Barcode](https://lpdf.io/docs/doc/layout/barcode/).

| Type | `type` | Since | Data |
|---|---|---|---|
| QR code, with error correction `L`, `M`, `Q` or `H` | `qr` | 0.24.0 | Any text |
| Code 128 | `code128` | 0.24.0 | Printable ASCII |
| EAN-13 | `ean13` | 0.24.0 | 12 digits, or 13 with the check digit |
| EAN-8 | `ean8` | 0.35.0 | 7 digits, or 8 with the check digit |
| UPC-A | `upca` | 0.35.0 | 11 digits, or 12 with the check digit |
| Code 39, with an optional mod 43 check character | `code39` | 0.35.0 | Digits, the capitals `A` to `Z`, the space and `- . $ / + %` |
| Data Matrix (ECC 200) | `datamatrix` | 0.35.0 | Any text |
| PDF417, with error correction levels 0 to 8 | `pdf417` | 0.35.0 | Any text |
| GS1-128 | `gs1-128` | 0.35.0 | GS1 fields, 48 characters at most |
| GS1 Data Matrix | `gs1-datamatrix` | 0.35.0 | GS1 fields |

- A QR code needs a `height`, or a `width` that is a length, and a Data Matrix and a PDF417 need a `width` or a `height`. Without it they are refused.
- An EAN-13, EAN-8 or UPC-A without its check digit gets it added, and one with it has it checked.
- Data a type can't hold, such as a lowercase letter in a Code 39 or a wrong check digit, draws a gray box with a red border in place of the barcode.
- A PDF417 has 1 to 30 columns and 3 to 90 rows, and holds 928 codewords at most. A Data Matrix has one of the standard's sizes: the squares from 10×10 to 144×144, and the rectangles 8×18, 8×32, 12×26, 12×36, 16×36 and 16×48. A number of `rows` or `columns` its type doesn't have, such as 2 rows of a PDF417 or 11 of a Data Matrix, is refused, and so is a PDF417 whose `rows` times `columns` is over 928.
- GS1 data is checked: an application identifier of 2 to 4 digits before each value, GS1's characters, the length of each field whose identifier has a fixed one, and the check digit of a GTIN, an SSCC and a GLN. See [Barcode, GS1](https://lpdf.io/docs/doc/layout/barcode/#gs1).
- `hrt` prints the data under a linear barcode, in Helvetica, so PDF/A, PDF/UA and PDF/X refuse it.

## Charts

A chart is drawn from numbers, written like a table: `<series>` are its columns, each `<category>` a row and each `<value>` a cell. Docs: [Chart](https://lpdf.io/docs/doc/layout/chart/).

| Supported | Written with | Since | Docs |
|---|---|---|---|
| Bar charts: vertical, horizontal, side by side and stacked | `<chart type="bar">`, `direction`, `stacked` | 0.39.0 | [Chart](https://lpdf.io/docs/doc/layout/chart/) |
| Line charts: a line through the values of each series, on an axis fitted to them, with the width of the lines set | `<chart type="line">`, `stroke-width` | 0.39.0 | [Chart, lines](https://lpdf.io/docs/doc/layout/chart/#lines) |
| Area charts: each series filled down to zero, or stacked, each filled down to the one under it | `<chart type="area">`, `stacked` | 0.39.0 | [Chart, areas](https://lpdf.io/docs/doc/layout/chart/#areas) |
| Pie and donut charts: a slice for each category, clockwise from the top, with no axis and a legend that lists each slice's label, color and share; a donut has a hole of a set size, with a text in it | `<chart type="pie">`, `<chart type="donut">`, `hole`, `hole-text`, `data-hole-text` | 0.39.0 | [Chart, pies and donuts](https://lpdf.io/docs/doc/layout/chart/#pies-and-donuts) |
| Sparklines: one small line with no axis, labels or legend, for a table cell, in its own color | `<chart type="sparkline">`, `color`, `stroke-width` | 0.39.0 | [Chart, sparklines](https://lpdf.io/docs/doc/layout/chart/#sparklines) |
| Series, categories and values written in the document or repeated from the data, with labels and colors from the data | `data-source` on `<series>`, `<category>` and `<value>`, `data-label`, `data-color` | 0.39.0 | [Chart, from the data](https://lpdf.io/docs/doc/layout/chart/#from-the-data) |
| A value axis in round steps, written in full, with gridlines, and a zero line under negative values: from zero for bars and areas, and for a line from a round step under its lowest value to one over its highest | `min` and `max`, which widen it | 0.39.0 | [Chart, the axis and the labels](https://lpdf.io/docs/doc/layout/chart/#the-axis-and-the-labels) |
| Numbers with any thousands mark and decimal mark, a prefix and a suffix, and the value of each bar written at its end, or of each point over it, or under it at a low point | `thousands-mark`, `decimal-mark`, `prefix`, `suffix`, `decimals`, `value-labels` | 0.39.0 | [Chart, numbers](https://lpdf.io/docs/doc/layout/chart/#numbers) |
| A legend at the bottom, the top or the right, colors from a fixed palette of eight or set on a series, or on a category of a pie, a donut or a bar chart of one series, and the room between the bars and the categories | `legend`, `color`, `gap`, `bar-gap`, `category-gap` | 0.39.0 | [Chart, colors and spacing](https://lpdf.io/docs/doc/layout/chart/#colors-and-spacing) |
| `LChart` in the five SDKs, whose `value` takes a number | `L.chart`, `LChart.series`, `LChart.category`, `LChart.value` | 0.39.0 | [Chart](https://lpdf.io/docs/doc/layout/chart/) |

- `type` takes `bar`, `line`, `area`, `pie`, `donut` and `sparkline`.
- A label wider than its room wraps at spaces onto three lines at most, and what still doesn't fit ends in an ellipsis, so a chart always renders. In a horizontal chart the labels take a column as wide as the longest, a third of the chart's width at most, and none where a category is thinner than a line of text.
- A line or an area writes every label where they all fit on one line, and else every 2nd, 3rd or 5th, starting with the first; every point keeps its place.
- A line's axis doesn't cross zero where its values don't, and `min="0"` brings it down to zero. A sparkline spans its values, or `min` and `max` past them.
- An area is filled faded, so the gridlines and an area behind it show through, and its line is drawn over it. The lines are `1.5pt` wide, a sparkline's `1pt`, unless `stroke-width` sets them, and `0` draws none.
- A sparkline's line is in the chart's own `color`, else the palette's first color.
- A pie or a donut draws a slice for each category, in order from the top,
  clockwise, as wide as its share of the whole, in the largest circle its
  plot holds, centered in it. The legend is at the right unless `legend`
  places it, and `none` drops it: each entry is a slice's color, its label
  and its share as a percent, a whole number unless `decimals` sets them,
  written with `decimal-mark`. A zero or missing value draws no slice, and a
  missing value has no share.
- A donut's `hole` is from `0.1` to `0.9` of its size, `0.6` by default. `hole-text`, or `data-hole-text` from the data, is written as given in the middle of the hole, which the engine never adds up for, wrapped at spaces onto three lines at most and ending in an ellipsis where it is still too wide; a hole too small for a line of text holds none.
- A chart takes its box in the flow, never splits across pages, and moves whole to the next page when it doesn't fit. It is a leaf: no `padding`, `background` or `border`, and no title, which a `<text>` above it is. A chart can't be in a layer.
- Without `color`, the series, or the categories of a pie or a donut, take the palette's colors in order, starting over past the eighth.
- A legend at the bottom or the top takes half the chart's height at most, and one at the right its height and a third of its width: the entries that don't fit give way to an ellipsis.
- With `value-labels`, a stacked chart writes the total of each stack. A
  value label is written with `decimals`, from 0 to 6, else with the
  decimals the value was written with, and rounds half up: `72.25` with
  one decimal is `72.3`.
- Each kind takes the attributes it uses and refuses the others, which
  would change nothing on it: `direction`, `bar-gap` and `category-gap` on
  a bar chart; `stacked` on a bar and an area chart; `prefix`, `suffix`,
  `thousands-mark` and `value-labels` on a bar, a line and an area chart,
  since a pie or a donut writes only shares; `decimals`, `decimal-mark`,
  `legend`, `gap`, `font` and `font-size` on every kind but a sparkline,
  which has no text; `min` and `max` on every kind but a pie and a donut;
  `stroke-width` on a line, an area and a sparkline; and `hole`,
  `hole-text` and `data-hole-text` on a donut. `type`, `width`, `height`,
  `color`, `alt`, `data-source`, `data-if` and `data-if-not` go on every
  kind. A category's `label` and `data-label` go on every kind but a
  sparkline, and its `color` and `data-color` on a pie, a donut and a bar
  chart of one series. [Chart, which kind takes
  which](https://lpdf.io/docs/doc/layout/chart/#which-kind-takes-which).
- Refused, with an error that names it: a value that is not a plain number
  (`'41,200' is not a plain number`), a category with more or fewer values
  than the chart has series, a negative value in a stacked chart, a pie or a
  donut, values that add up to zero in a pie or a donut, a value, a stack's
  total, `min` or `max` past 1,000,000,000,000,000 either side of zero, a
  value of more than one number from code, `thousands-mark` and
  `decimal-mark` the same on a bar, a line or an area chart, a `<series>`,
  `<category>` or `<value>` outside its chart or category, a `<series>`
  after a category, an attribute of `<chart>` or `<category>` on a kind that
  doesn't take it (above), naming it and the kind (`direction is for a bar
  chart, and this is a line chart`), a category's `color` in a bar chart of
  two series or more, from `data-color` too, which the error names with its
  path, a `<series>` in a pie, a donut or a sparkline, a `hole` outside
  `0.1` to `0.9`, and a negative `stroke-width`.
- `null` or a missing key in the data, or an empty `<value/>`, is no value: no bar, and a break in a line, an area or a sparkline, where a value with no value next to it is a dot. In a stacked area it counts as zero.
- A chart holds 10,000 categories and 100 series at most, after the data is bound. See [Render limits](#render-limits).

## Forms

| Supported | Since | Docs |
|---|---|---|
| Fillable AcroForm fields: text, checkbox, dropdown, radio button and push button, with a text field's or a dropdown's default value, `required`, `readonly`, `max-len`, and a `background` and a `border` (not on a radio button) | 0.24.0 | [Field](https://lpdf.io/docs/doc/layout/field/) |
| A push button that posts the form's fields to its `action-url` as a web form, as an HTML form does, a checked checkbox sending its `value` | 0.39.0 | [Field, submit](https://lpdf.io/docs/doc/layout/field/#submit) |
| Fields in the font around them (`font` on the document or a box), so a PDF/A file carries a form in an embedded font | 0.39.0 | [Field, font](https://lpdf.io/docs/doc/layout/field/#font) |
| The value of a text field and a dropdown drawn in the field, so a viewer that draws what a file stores shows it before the field has focus | 0.39.0 | [Field, value](https://lpdf.io/docs/doc/layout/field/#value) |

- A field's text is set in the font around it, as a text's is: the `font` of the document or a box, Helvetica when none is set. The font of a text field that is not `readonly` is embedded whole, not as a subset of the document's characters, so that what a user types in a reader that redraws the field has glyphs, at the cost of at most the font file's size. A checkbox, radio button, dropdown, push button and `readonly` field keep the subset with the characters they show.
- The value of a text field and a dropdown is drawn in the field's appearance, in the field's font, black, from the left edge inside the border, so a viewer that shows the stored appearance as it is, such as Chrome's PDF viewer, shows the value before the field has focus. Its size fits the field's height, 55% of it and never under 6pt, as a push button's caption does; the field's `/DA` still leaves the size to a viewer that draws the field itself. A value longer than the field is cut off at its border.
- PDF/UA and PDF/X refuse a form field: `the form field 'name' can't be in a PDF/X file`. PDF/A carries one in an embedded font, and refuses a push button (see [PDF/A](#pdfa)).
- A field in print-only content is refused.
- A radio button belongs to a `group`, which is the field the form holds,
  and one with no group is refused (`the radio button 'name' has no group`),
  as is one with no `value`, which names the state it turns on and is what
  the form sends when it is chosen. `required` and `readonly` on any button
  of a group make the whole group required or read-only. A radio button is
  drawn as a circle, and `background` and `border` on one are refused.
- `label` is a push button's caption. The other kinds draw no label, and
  refuse one (`label is for a button, and the field 'name' is a checkbox`).
- A checkbox's or a radio button's `value` names the state it turns on.
  `Off` is refused on both (`the checkbox 'name' has the value Off`): a PDF
  keeps that name for a box that isn't checked and a group with no button
  chosen.

## Graphics

| Supported | Since | Docs |
|---|---|---|
| Layers: drawing at exact positions, under or over the flow, on every page or on the pages a scope names, with `opacity` and a `transform` | 0.27.0 | [Layer](https://lpdf.io/docs/doc/layer/) |
| In a layer: `rect`, `circle`, `ellipse`, `line`, `path` with SVG path data, `text-at`, `img-at` and `barcode-at`, placed by coordinates, and all but `line` and `path` by one of nine anchor points too | 0.27.0 | [Layer, elements](https://lpdf.io/docs/doc/layer/#elements) |
| A layer's `path` reads SVG path data as a design tool writes it: compact (`M10 20L30 40`) or spaced, absolute or relative, with `M`, `L`, `H`, `V`, `C`, `S`, `Q`, `T` and `Z` | 0.39.0 | [Path, path data](https://lpdf.io/docs/doc/layer/path/#path-data) |
| Shapes in the flow: `rect`, `circle` and `ellipse` | 0.29.0 | [Shape](https://lpdf.io/docs/doc/layout/shape/) |
| `opacity` on a box, which fades the box and everything in it as one | 0.28.0 | [Layout, opacity](https://lpdf.io/docs/doc/layout/#opacity) |
| Drop shadows on boxes, and on a layer's `rect`, `circle` and `ellipse` | 0.28.0 | [Layout, shadow](https://lpdf.io/docs/doc/layout/#shadow) |
| Gradients as a background or a fill | 0.28.0 | [Gradients](https://lpdf.io/docs/xml/schema/#gradients) |
| Ruled and squared pages: lines by a step or by a count, drawn under everything else on a section's pages | 0.33.0 | [Rulings](https://lpdf.io/docs/xml/schema/#rulings) |
| SVG images, drawn as vector | 0.35.0 | [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg) |

- A `transform` is `translate`, `scale`, `rotate` or `matrix`, in plain
  numbers of points. Any other form, a number with a unit and two
  transforms in one are refused with an error that names the transform.
- An arc in a path (`A`, `a`) is refused with an error that names it: draw
  it with `C` curves. Path data that can't be read, a number with a unit
  among it, is refused with the character where it stops.
- A shadow is hard, with no blur.
- In a layer, `opacity` is set on the `<layer>`. On a layer's shape or `-at` element it is refused.
- A layer holds no flow elements and no other layer: a `<text>`, an `<img>` or a `<barcode>` in a layer is refused.
- An `<img-at>` and a `<barcode-at>` need a `width` or a `height`. Without one they are refused.
- A ruling's count goes from 1 to 100, and its smallest cell is 2.5pt. A smaller step, a count that cuts finer, and a step with a count in one direction are refused.

## Attachments

| Supported | Since | Docs |
|---|---|---|
| Files embedded in the PDF, for the whole document, each with a name, a MIME type, a relationship and a description | 0.31.0 | [Attachments](https://lpdf.io/docs/attachments/) |

- A file's bytes come from its `src`, which the SDK reads, in Java and C#
  through the engine's `srcFallback`, or from `loadFile` on the engine.
  JavaScript [in a browser](#javascript-in-a-browser) reads no `src`. A
  file that was loaded neither way is refused; a loaded file of no bytes is
  embedded.
- A file has no size limit of its own: its bytes count toward the render's
  [memory cap](#render-limits), and what they cost of it differs by SDK:
  see [Attachments, size and
  memory](https://lpdf.io/docs/attachments/#size-and-memory).
- Refused: two files with one name, a file without a name, a `relationship` that is not one of the five, and a `mime` that is not a type and a subtype.
- Refused: attachments in a PDF/A-2 document (`can't be in a PDF/A-2 file`) and in a PDF/X document (`can't be in a PDF/X file`).
- A file pinned to a spot on a page, or tied to one element, is not written.

## Stamping existing PDFs

| Supported | Since | Docs |
|---|---|---|
| `stamp`: PNG images drawn over the pages of a PDF that Lpdf did not make, each in a box on the pages it names | 0.33.0 | [Stamping existing PDFs](https://lpdf.io/docs/stamp/) |

- The image is a PNG, of every color type and bit depth, with the transparency of its alpha channel, of its palette and, since 0.39.0, the transparent color of a gray or RGB PNG. It is fitted in its box without distortion. Other formats are refused, and so is an interlaced PNG.
- The PDF comes back with an incremental update after its original bytes. A file with an owner password keeps its encryption and permissions, a PDF/A file of part 1, 2 or 3 stays PDF/A, and a tagged file stays valid.
- A signed file is refused since 0.39.0: one with a signature field that holds a signature, or a certifying signature. A signature made before the stamp shows as invalid in Acrobat, since the stamp changes a page after signing, so stamp first, then sign. `allowSigned` stamps a signed file anyway: the bytes its signature covers stay as they were, and Acrobat shows the signature as invalid. A signature field with no signature in it doesn't count. See [Stamping existing PDFs, signed PDFs](https://lpdf.io/docs/stamp/#signed-pdfs).
- Refused: an input that is not a PDF, a PDF that needs a password to open, a signed PDF (unless `allowSigned`), a page the PDF doesn't have, a stamp with no `page`, a box with no `x` and `y` and no `anchor`, a `width` or a `height` of 0, and a PNG with transparency on a PDF/A-1 file.
- A stamp covers what is under it and removes nothing: it is not a redaction, and it is not a digital signature.
- A stamped file is no longer linearized.
- A stamp names its pages as a layer's `page` does: a page, a range such
  as `2-4` or `5-last`, a list of them such as `1,3,5-last`, or `first`,
  `last`, `odd`, `even` or `each`. Its box is placed by `x` and `y`, or by
  `anchor` and offsets from that point of the page. In the box, `align` and
  `justify` place the image, and `scale` sizes it: `fit`, the default,
  shrinks a larger image and keeps a smaller one at its natural size, which
  `maxGrow` lets it grow past, and `fill` takes the largest size that fits.
  See [Stamping existing PDFs, options of a
  stamp](https://lpdf.io/docs/stamp/#options-of-a-stamp).
- Without a license key each stamped page gets the attribution line once,
  however many stamps it has, linked to lpdf.io except on a tagged PDF.
  Pages without a stamp get none.

## Merging PDFs for print

| Supported | Since | Docs |
|---|---|---|
| `merge`: existing PDFs, from different sources, merged into one PDF made for printing, each page at the size it shows at | 0.36.0 | [Merging PDFs for print](https://lpdf.io/docs/merge/) |

- Each page is drawn as it looked, on a page of the size a viewer shows: its crop box, turned by its `/Rotate`. Pages of mixed sizes keep their sizes. The merged file's version is the highest among the files'.
- An annotation that prints is drawn from its stored appearance: its Print flag is set and its Hidden flag is not, and a check box or a radio button draws the state it is in. Links and pop-ups draw nothing, and so does an annotation with no stored appearance, which a viewer may draw from its properties alone, and one whose rectangle or appearance box has no area. The merged file holds no annotation.
- Layers cross over, each on or off as it prints in its file.
- Left behind: forms and their fields, links, bookmarks, named destinations, the structure of a tagged file, the document's properties and embedded files. The merged file claims no PDF/A, PDF/UA or PDF/X and is not encrypted or linearized.
- `doubleSided` adds a blank page the size of a document's last page after each document with an odd number of pages, and none after the last.
- Refused, each with an error that names the file: a PDF that needs a password to open, a file that can't be read, a file whose owner password restricts printing or copying (unless `allowRestricted`), a signed file (unless `allowSigned`, which drops its signature), a form field that has a value and no stored appearance, and a form field that has a value in a form that asks a viewer to redraw its fields (`NeedAppearances`), since what the file stored may be out of date. A merge of no files, or of more than 1,000, is refused too, and so is a page whose content streams, when a page has several, are more than 256 MiB once decoded together, and an object nested more than 128 levels deep.
- Read in files from Microsoft Word 2013, Adobe Acrobat Distiller 23, Adobe LiveCycle Designer ES 9.0 and Designer 6.5, Antenna House PDF Output Library 6.6, iText 7, Skia/PDF, macOS Quartz and Lpdf, in PDF 1.3, 1.4, 1.6 and 1.7.
- Without a license key each merged page gets the attribution line, with no link; the blank sides stay empty.
- Since 0.40.0 a file is given as a `PdfSource`, its name and its bytes, the type `split` takes too. It was `MergeSource` before.

## Splitting PDFs for print

| Supported | Since | Docs |
|---|---|---|
| `split`: one existing PDF cut into pieces, a PDF for each page scope given, each made for printing as a merge makes it | 0.40.0 | [Splitting PDFs for print](https://lpdf.io/docs/split/) |
| `splitEvery`: one existing PDF cut into pieces of so many pages each, the last one shorter when they don't divide; `splitEvery(source, 1)` is a file for each page | 0.40.0 | [Splitting PDFs for print, every so many pages](https://lpdf.io/docs/split/#every-so-many-pages) |

- A piece is named by a page scope as a stamp's `page` is: a page, a range such as `2-4` or `2-last`, a list such as `1,3-5`, `first`, `last`, `odd`, `even` or `each`. It holds the pages its scope names, each once, in the file's order. Pieces may share pages and leave pages out. The pieces come back as a list of PDFs, in the order of the scopes.
- The file is read and checked once. Each page of a piece is drawn as a merge draws it, at its size as a viewer shows it, with the annotations that print flattened and the layers it draws carried over; what a merge leaves behind, a piece leaves behind too. A piece holds only what its own pages draw, so one page of a long file comes out small. Its version is the file's.
- Refused, each with an error that names the file, and the piece where it is about one: what a merge refuses in a file (a PDF that needs a password to open, a file that can't be read, an owner password that restricts printing or copying unless `allowRestricted`, a signed file unless `allowSigned`, and the form fields that would print wrong), a page the PDF doesn't have (`contract.pdf: piece 2 (4-9): the PDF has no page 9: it has 5 pages`), a scope that names no page of the file, a scope that is not one, a split with no pieces, `splitEvery` with a count of pages a piece that isn't a whole number of 1 or more, and a split that would make more than 10,000 pieces.
- Its options are `allowSigned` and `allowRestricted`, as a merge's.
- Without a license key each page of each piece gets the attribution line, with no link.

## Data binding

Data is JSON bound to an XML document, as an option of the render call. Docs: [Data binding](https://lpdf.io/docs/data/binding/).

| Supported | Since | Docs |
|---|---|---|
| `data-value` fills in a text or a barcode's data, `data-source` repeats an element for each item of a list, and `data-if` and `data-if-not` show or hide it | 0.24.0 | [Data binding](https://lpdf.io/docs/data/binding/) |
| `data-value`, `data-if` and `data-if-not` in a layer | 0.27.0 | [Layer, data in a layer](https://lpdf.io/docs/doc/layer/#data-in-a-layer) |
| Attributes from data: `data-href`, `data-name`, `data-color`, `data-background` and `data-fill` | 0.30.0 | [Data binding, attributes from data](https://lpdf.io/docs/data/binding/#attributes-from-data) |
| `data-label`, the label of a chart's series or category | 0.39.0 | [Chart, from the data](https://lpdf.io/docs/doc/layout/chart/#from-the-data) |
| `$toc`, the entries of the table of contents | 0.25.0 | [Table of contents](https://lpdf.io/docs/doc/toc/) |
| Markdown from the data | 0.30.0 | [Markdown](https://lpdf.io/docs/doc/markdown/#where-the-markdown-comes-from) |
| Bulk records: a table, list, grid or column laid out a page at a time, for hundreds of thousands of records | 0.33.0 | [Bulk records](https://lpdf.io/docs/data/bulk/) |
| Values under a prefix, beside the data: `invoice:seller.name`, the values `LCrossIndustryInvoice` reads from an invoice | 0.36.0 | [Data binding, values under a prefix](https://lpdf.io/docs/data/binding/#values-under-a-prefix) |

- Data applies when the document rendered is XML.
- Each element takes its own data attributes, which [The attributes](https://lpdf.io/docs/data/binding/#the-attributes) lists: `data-value` where the element shows a value, in a text, a code, a barcode, a chart's value and a Markdown's content, and in a layer's `text-at` and `barcode-at`; `data-source`, `data-if` and `data-if-not` on every element of the layout but a `region` and a `bookmark`, and on none inside a text (`span`, `fn`, `code-span`); and each attribute from data on the elements [Attributes from data](https://lpdf.io/docs/data/binding/#attributes-from-data) lists. A name that starts with `data-` and that the element doesn't take is refused with an error that names it and lists the data attributes the element takes, such as a misspelt `data-vlaue`, or a `data-value` on a `column` or an `img`, which show no value of their own.
- `data-source` on a layer's element is refused.
- A path whose prefix has nothing bound under it leaves its element as the document wrote it, as a render with no data does.
- An attribute from data takes a string, checked as the attribute is, and `data-label` a number too. Refused: a value that is not a string, a color that does not read, and an image the document does not declare. `data-name` picks among the declared images: the data can't bring a new one.
- A bulk container sits directly in the layout and holds plain text. Each rule it sets is refused when broken, with an error that names it: see [Bulk records, the rules](https://lpdf.io/docs/data/bulk/#the-rules). A document with one has no table of contents and no cross-reference, and is not tagged.

## Constants in the SDKs

A document built in code can name the words an attribute takes as constants. Docs: [Installation, constants](https://lpdf.io/docs/install/#constants).

| Supported | Since | Docs |
|---|---|---|
| A constant for every closed enumeration of the schema, in each of the five SDKs: `Orientation.Landscape`, `Paginate.KeepNext`, `PdfALevel.Level2a`, each member the word in the language's case, and `PageSize` for the named sizes | 0.37.0 | [Installation, constants](https://lpdf.io/docs/install/#constants) |
| In TypeScript, an attribute that takes one word of a closed enumeration has its constant's type, so `orientation: 'landscpe'` doesn't compile; `size` takes a named size or a width and a height with their units, `'210mm 297mm'` | 0.37.0 | [Installation, constants](https://lpdf.io/docs/install/#constants) |
| `lpdf codegen`, and the code tabs of the docs, write a constant where the schema has one | 0.37.0 | [Installation, constants](https://lpdf.io/docs/install/#constants) |
| `Anchor`, `Align` and `StampScale` for the options of a stamp | 0.37.0 | [Stamping existing PDFs](https://lpdf.io/docs/stamp/) |

- A word that starts with a digit takes the last word of its constant's name in front: `PdfALevel.Level2a`, `PdfUaPart.Part1`, `PdfXVersion.Version4`, `Pdf417EcLevel.Level0`. The value is the schema's in every SDK.
- Not constants, since an attribute that takes them takes more: a custom page size (`100pt 200pt`), a range of pages (`2-4`), the slots `xs` to `xxl`, and the keywords `fill` of a width and `full` and `fill` of a height, which stay strings.
- In TypeScript `page`, which takes a range beside its named words, and `allow`, which takes several words separated by spaces, are strings.
- In TypeScript a custom `size` compiles when it is two numbers, each with
  `pt`, `mm` or `in`, so `'210mm'` and `'21cm 29.7cm'` don't. The numbers
  are checked when the document is rendered: a page under 3pt wide or high,
  such as `'-5pt 3mm'`, is an error then.
- The SDKs other than JavaScript take a string, so a word that is none of an attribute's values compiles and is refused when the document is rendered, with an error that names the words it takes.

## JavaScript in a browser

| Supported | Since | Docs |
|---|---|---|
| Rendering in a web page, with `initLpdf` from `@lpdfio/lpdf/browser`, the browser entry of the JavaScript SDK | 0.24.0 | [Installation, JavaScript in a browser](https://lpdf.io/docs/install/#javascript-in-a-browser) |

- What `initLpdf` returns has `render`, `stamp`, `merge`, `split`,
  `splitEvery` and `checkLicenseKey`, and the `load` methods: `loadFont`,
  `loadImage`, `loadFile`, `loadProfile` and `loadMarkdownStyles`.
  `initLpdf` takes the engine's options, `timeout` and `maxMemoryMb`, as its
  third argument.
- Renders, stamps, merges and splits run on a Web Worker, one at a time,
  since 0.33.0, so the page stays responsive. The worker starts from a `blob:`
  URL: a page with a Content-Security-Policy allows `blob:` in `worker-src`,
  and `'wasm-unsafe-eval'` in its `script-src`, or its `default-src` where
  it sets no `script-src`, for the engine `initLpdf` compiles.
- It reads no `src`: a font, an image, a file, a press profile and a
  Markdown's styles come from the `load` methods.
- It has none of the builders (`L`, `LChart`, `LMarkdown`), no
  `CanvasTransform`, no `LCrossIndustryInvoice` and no `toXml`: its
  `render` takes the XML of a document, or a `PdfDocument` tree made
  elsewhere.

## Command line and agent skill

| Supported | Since | Docs |
|---|---|---|
| The `lpdf` command of the npm package `@lpdfio/lpdf`, run with `npx @lpdfio/lpdf`, or as `lpdf` after `npm install -g @lpdfio/lpdf`: `convert` renders an XML file, a Markdown file or a folder of XML files to PDF, and `codegen` writes the code of an XML document for `js`, `dotnet`, `php`, `python` or `java` | 0.41.0 | [Installation, command line](https://lpdf.io/docs/install/#command-line) |
| The agent skill `lpdf`, in the Agent Skills format, which teaches an AI coding agent to write a document, render it, look at the PDF and render it from an app: `gh skill install lpdfio/lpdf-skills lpdf` or `npx skills add lpdfio/lpdf-skills --skill lpdf`, and in the VS Code extension for GitHub Copilot | 0.41.0 | [Agent skill](https://lpdf.io/docs/agent-skill/) |

- `convert` takes `--data`, a JSON file the document's `data-*` attributes
  read, `--template`, an XML file a Markdown file is rendered in, the
  license from `--license` or `LPDF_LICENSE_KEY`, and `--skip-encryption`.
  It reads the files a document names with `src`, its fonts, images,
  files, color profiles and Markdown styles, relative to the document, and
  the images of a Markdown file relative to it. A folder's documents that
  fail are skipped, each with its error.
- `convert` gives a document whose `<output>` asks for PDF/A, PDF/UA or
  PDF/X the time it renders as its `createdOn`, to the second in UTC, and
  leaves any other undated, so the same input gives the same bytes.
- `codegen` takes `--target` and `--indent`, and writes to `--output` or
  to the terminal.
- The skill's main in `lpdfio/lpdf-skills` is always the one of the latest
  release.

## Render limits

Each limit past which a render stops, or a document, its data or a file it
reads is refused. The range of an attribute's values, such as `widows`
from 1 to 10, and how much a barcode holds are given in their areas.

| Limit | Default | Set with | Since | Docs |
|---|---|---|---|---|
| Time: a render that runs longer stops with `The render timed out after 5 seconds.`; a stamp, a merge and a split have the same limit, and since 0.40.0 their error names them: `The split timed out after 5 seconds.` | 5 seconds | `timeout` on the engine's options, in seconds, `0` for none | 0.33.0 | [Installation, time limit](https://lpdf.io/docs/install/#time-limit) |
| Memory: a render that allocates more stops with `the render needs more memory than its cap of 1024 MB`; a stamp, a merge and a split have the same cap, and since 0.40.0 their error names them: `contract.pdf: the split needs more memory than its cap of 1024 MB` | 1024 MB | `maxMemoryMb` on the engine's options, from 1 to 4096 | 0.33.0 | [Installation, memory limit](https://lpdf.io/docs/install/#memory-limit) |
| Nesting: 100 levels, `<lpdf>` included, so lists nest 47 deep | 100 | Fixed | 0.33.0 | [XML schema, document structure](https://lpdf.io/docs/xml/schema/#document-structure) |
| The JSON of a document built in code: `the document tree's JSON nests its objects and arrays more than 256 levels deep` | 256 | Fixed | 0.33.0 | [XML schema, document structure](https://lpdf.io/docs/xml/schema/#document-structure) |
| The JSON of the data: its objects and arrays nest 126 levels at most, and 127 in JavaScript. C# stopped at 63 before 0.39.0 | 126 | Fixed | 0.24.0 | [Data binding](https://lpdf.io/docs/data/binding/) |
| Quotes and list items a Markdown nests in one another, and fewer of each in a mix | 31 quotes or 47 list items | Fixed | 0.33.0 | [Markdown, how deep it nests](https://lpdf.io/docs/doc/markdown/#how-deep-it-nests) |
| Emphasis, strong text, strikethrough and links a Markdown nests in one another | 100 | Fixed | 0.33.0 | [Markdown, how deep it nests](https://lpdf.io/docs/doc/markdown/#how-deep-it-nests) |
| The elements of an SVG image, once its `use`, marker and clip path references are followed | 100,000 | Fixed | 0.35.0 | [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg) |
| The path commands of an SVG image | 1,000,000 | Fixed | 0.35.0 | [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg) |
| The nesting of an SVG image, `use` included | 100 | Fixed | 0.35.0 | [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg) |
| The XML nodes of an SVG image, text between the tags counted | 400,000 | Fixed | 0.35.0 | [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg) |
| What the entities of an SVG image expand to | 1,000,000 bytes | Fixed | 0.35.0 | [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg) |
| How deep the entities of an SVG image name one another | 10 levels | Fixed | 0.35.0 | [Image, SVG](https://lpdf.io/docs/doc/layout/img/#svg) |
| Page size: 3pt at least in each size, and 14,400pt (200in) at most for a page that grows | 3pt to 14,400pt | Fixed | 0.36.0 | [Section, a page that grows](https://lpdf.io/docs/doc/section/#a-page-that-grows) |
| Each number that places, sizes or draws something in a layer, as it is written, a length in points: a position, a size, a stroke, a shadow, the `clip`, a number of path data and of a `transform`, but a rotation's angle: `x '2000000' is past the limit of 1,000,000pt a layer takes, either side of zero` | 1,000,000 either side of zero | Fixed | 0.39.0 | [Layer, limits](https://lpdf.io/docs/doc/layer/#limits) |
| The XML of an invoice and of an invoice map: 2,000,000 nodes at most, with no DTD | 2,000,000 | Fixed | 0.36.0 | [Factur-X / ZUGFeRD, what it checks](https://lpdf.io/docs/factur-x-zugferd/#what-it-checks) |
| The categories of a chart, after the data is bound: `a chart holds 10,000 categories at most; the data of 'fixtures' gives 50,000` | 10,000 | Fixed | 0.39.0 | [Chart, limits](https://lpdf.io/docs/doc/layout/chart/#limits) |
| The series of a chart, after the data is bound | 100 | Fixed | 0.39.0 | [Chart, limits](https://lpdf.io/docs/doc/layout/chart/#limits) |
| The values of a chart, the total of a stack, `min` and `max`, either side of zero: `a chart holds values of 1,000,000,000,000,000 at most, either side of zero` | 1,000,000,000,000,000 | Fixed | 0.39.0 | [Chart, limits](https://lpdf.io/docs/doc/layout/chart/#limits) |
| The files of a merge | 1,000 | Fixed | 0.36.0 | [Merging PDFs for print, files that are refused](https://lpdf.io/docs/merge/#files-that-are-refused) |
| The pieces of a split: `split makes 10000 pieces at most, and 12000 were given` | 10,000 | Fixed | 0.40.0 | [Splitting PDFs for print, what is refused](https://lpdf.io/docs/split/#what-is-refused) |
| The content streams of a page to merge or split, when it has several, decoded together | 256 MiB | Fixed | 0.36.0 | [Merging PDFs for print](#merging-pdfs-for-print) |
| The nesting of an object in a file to merge or split | 128 levels | Fixed | 0.36.0 | [Merging PDFs for print](#merging-pdfs-for-print) |

- There is no limit on the size of the XML, or of a document built in code.
- The engine makes no network calls.
