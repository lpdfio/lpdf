---
name: lpdf
description: Write PDF documents with Lpdf, an engine that renders XML documents to PDF from Node.js, .NET, PHP, Python and Java. Use when asked to create, recreate, change or render a PDF with Lpdf (an invoice, a report, a letter, a contract, a receipt, a label), to move a template from HTML, Razor, Twig, Jinja or another PDF library to Lpdf, or to add PDF output to an app that uses Lpdf, and whenever a file holds `<lpdf>` XML or a project depends on `@lpdfio/lpdf`, `Lpdfio.Lpdf`, `lpdfio/lpdf`, `lpdfio-lpdf` or `io.lpdf:lpdf`. Covers writing the XML, rendering it with the `lpdf` command to check it, data binding, tables, charts, Markdown, layers, headers and footers, PDF/A, PDF/UA, PDF/X, Factur-X and ZUGFeRD e-invoices, encryption, code from `lpdf codegen`, and stamping, merging and splitting PDFs.
license: Lpdf License, in LICENSE at https://github.com/lpdfio/lpdf
---

# Lpdf

Lpdf renders PDF documents written in XML. An app renders the XML with the
SDK of its language and fills it from its own data; the `lpdf` command
renders it from the command line. You write the XML. When the app needs code
instead of an XML file, `lpdf codegen` writes the code for the XML, so one
document has one form, and the code of the same XML is always the same.

**Is X supported?** Answer from `FEATURES.md`
(https://github.com/lpdfio/lpdf/blob/main/FEATURES.md), not from memory or
from an example here. It lists what Lpdf supports, area by area: the version
each feature is in since, its limits, what it refuses, and its docs page. What
it doesn't list is not supported, even where it happens to work. Compare the
version with the one the project has. When Lpdf can't do something, say so;
don't switch to another PDF library or to HTML to PDF without asking.

## The command

`lpdf` renders and writes code. With Node.js it needs no install:

```sh
npx @lpdfio/lpdf convert --input invoice.xml --data invoice.json --output invoice.pdf
npx @lpdfio/lpdf codegen --input invoice.xml --target dotnet --output Invoice.cs
```

Where `lpdf --help` answers, `lpdf` is installed (`npm install -g
@lpdfio/lpdf`): run `lpdf convert …` and `lpdf codegen …` instead. Without
Node.js, render with a short script of the app's SDK (*In the app*) that
writes the PDF to a file.

- **convert:** `--input` is an XML file, a Markdown file or a folder,
  `--output` the PDF (a folder for a folder), `--data` a JSON file that the
  XML's `data-*` attributes read. Files the XML names with `src`, such as
  fonts and images, are read relative to the XML file. A document that
  asks for PDF/A, PDF/UA or PDF/X is dated the time it renders.
- **codegen:** `--target` is `js`, `dotnet`, `php`, `python` or `java`.
- **License:** the developer's `LPDF_LICENSE` only, never a key in a command,
  file or code. Without one, a small "Lpdf" line on each page is expected.

## The loop

Each time:

1. Write or change the XML. For a template, write a JSON file of sample data
   beside it, shaped like the app's model.
2. Render it with `convert`. An error names the element, its line and
   column, and what fits:
   `Render error: <text> at line 6, col 11: unknown attribute 'colour' — expected font-size, font, bold, color, …`.
   Fix it and render again: the engine stops at the first error. Never
   guess an attribute or a value; look it up in the references
   (*Where to look*).
3. After each render, look at every page of the PDF, and of the original
   when there is one, and check it against what was asked: text that runs
   over or is cut, a word or a number broken inside it (`Consulta` over
   `tion`: its column is too narrow), labels shortened to `…`, page
   breaks, alignment, spacing, fonts, the lines above, under and between
   blocks, anything missing. A fix moves what comes after it, so look at
   every page again: the first and those you think it didn't touch too. If
   your file tool reads PDFs, read the whole file, giving no page range: a
   range can need poppler. Past the pages it reads at once, split the PDF
   (below) and read each page's file whole. If it reads none, make
   pictures of the pages, whatever makes them, in `lpdf-pages/` in the
   project, made anew for each render so no picture is of an earlier one:
   `rm -rf lpdf-pages && mkdir lpdf-pages`, then with poppler
   `pdftoppm -png -r 80 invoice.pdf lpdf-pages/page`; on macOS,
   `sips -s format png invoice.pdf --out lpdf-pages/page.png` or
   `qlmanage -t -s 1000 -o lpdf-pages invoice.pdf`, both of the first page
   only. Delete the folder when you're done. Where `@lpdfio/lpdf` is
   installed, this splits a PDF into it, a file a page, for those two or a
   long PDF, in the project's folder, where `node_modules` has the package:

   ```sh
   node -e "const {PdfEngine}=require('@lpdfio/lpdf'),fs=require('fs');fs.rmSync('lpdf-pages',{recursive:true,force:true});fs.mkdirSync('lpdf-pages');new PdfEngine().splitEvery({name:'r.pdf',pdf:fs.readFileSync('report.pdf')},1).then(p=>p.forEach((b,i)=>fs.writeFileSync('lpdf-pages/page-'+(i+1)+'.pdf',b)))"
   ```

   If the shell refuses it, put the code in `lpdf-pages.cjs` in the project
   and run it with `node`, then delete it; never install a second copy of
   the package. In another language, the app's SDK splits too (`splitEvery`,
   in [references/existing-pdfs.md](references/existing-pdfs.md)). Only when
   none of these works, say so and ask the developer to look.
4. After the last change, render once more and look at every page: the
   PDF beside the XML is then the one you checked. Tell the developer what
   changed, and each difference from the request or the original that you
   saw and left. They can open the PDF, or watch the XML in the VS Code
   extension's live preview.
5. Wire it into the app (*In the app*).

## The document in a page

```xml
<lpdf version="1">
  <assets>…</assets>          <!-- optional: fonts and images, by name -->
  <tokens>…</tokens>          <!-- optional: named colours and sizes -->
  <document size="A4">        <!-- required: page defaults -->
    <meta title="…" lang="en"/>
    <section>                 <!-- one or more; each starts a new page -->
      <layer>…</layer>        <!-- any number: content at coordinates, under the layout -->
      <layout margin="40pt">  <!-- at most one: the flow -->
        …
      </layout>
      <layer>…</layer>        <!-- any number: over the layout -->
    </section>
  </document>
</lpdf>
```

**The flow.** `<layout>` lays its content out from the top and breaks pages
on its own. Inside it:

- `<column>` puts its children one under the other, `<row>` side by side
  (wrapping when they run out of width), `<grid cols="3">` in equal columns,
  and `<frame>` holds one child, which it centres. These boxes take
  `padding`, `background`, `border`, `radius`, `width` and `height`, all
  but `<frame>` take `gap`, and `<column>` and `<row>` take `align` and
  `justify`. A box narrower than the column it is in sits at its left,
  but a `<frame>` with a `width` sits centred, whatever the column's
  `align`. To put either at the left or the right, such as a logo tile or
  an invoice's totals, wrap it in a `<row>` or a `<row justify="end">`.
- `<table cols="3fr 1fr 100pt">` holds `<thead>` and `<tr>` rows of `<td>`
  cells. A long table splits between rows and repeats its header.
- `<text>` is a paragraph, with `<span>` for runs in it (`bold`, `color`,
  `href`). Then `<img name="logo">`, `<list>` and `<li>`, `<code>`,
  `<barcode>`, `<chart>`, `<field>`, `<divider>`, `<shape>`, `<link>`.
- `<region pin="top">` and `<region pin="bottom">` are the header and the
  footer of every page, where `{page}` and `{pages}` print the page numbers.
- On a child of `<layout>`, not in a box, `paginate="break-before"` starts
  a new page and `paginate="keep-next"` keeps a heading with what follows
  it. `paginate="no"` never splits a box, at any depth.

**Layers** place content at coordinates on the page, under or over the
flow: `<rect>`, `<line>`, `<text-at>`, `<img-at>`, `<barcode-at>`. Use one
only for what sits at a fixed place on the page, such as a band, a
watermark or a letterhead. A layer is drawn on every page of its section
unless its `page` says otherwise: `page="first"` for the first only. Move
everything else through the flow: the order of the elements, `align`,
`justify`, `width`, `gap`, `padding` and regions.

**Sizes.** A length is a number with `pt`, `mm` or `in`: `12pt`, `20mm`,
`0.5in`. `px`, `cm`, `em` and `%` are errors; only `0` takes no unit. A CSS
pixel is 0.75pt: `8px 12px` is `6pt 9pt`, never `8pt 12pt`. Spacing, font
sizes, borders and radii also take the token names `xs`, `s`, `m`, `l`,
`xl` and `xxl`, each on its own scale: `gap="m"` is 8pt, `font-size="m"`
is 11pt, `border="s #ccc"` is 1pt. A text is 11pt Helvetica in `#1a1a1a`
unless a box around it or the document says otherwise.

**Colours** are hex, `rgb()`, `hsl()`, `cmyk()` or a name from
`<tokens><colors>`, with no alpha: fade a box with `opacity`.

**Fonts.** Helvetica, Times and Courier, in four faces each, are built in:
`<font name="body" core="Helvetica"/>`. Any other font is a `.ttf` or `.otf`
file, declared once per face: `<font name="brand" src="fonts/Brand.ttf"/>`,
`<font name="brand-bold" src="fonts/Brand-Bold.ttf"/>`. A text names it with
`font="brand"`; `bold="true"` picks the bold face of a built-in font only.
Asset names are lowercase letters, digits and `-`, starting with a letter.
The built-in fonts draw Western European text only (Windows-1252): Polish,
Czech, Greek or Cyrillic letters come out as `?`, so embed a font for them.
Take a font whose license lets the app ship it, such as one from Google
Fonts (Noto, Inter, Roboto) or DejaVu, and put its files in the project.
Never copy one from the system's fonts folder: its license rarely lets an
app ship it.

**Before you write**, the guesses the engine refuses most:

- `<document>` takes `font` but not `font-size` or `color`. `<layout>`
  takes no attribute but `margin`, one to four lengths as in CSS
  (`18mm 16mm 22mm`; 36pt by default; on `<document>` or `<section>` it is
  an error). Put `font-size` and `color` on a `<column>` or a `<td>`,
  whose texts take them, or on each `<text>`. A `<table>` takes neither:
  put it in a `<column>` that sets them.
- A box's `width` is a length, a slot (`xs` to `xxl`) or `fill`: no `%` and
  no `fr`, which are for a table's `cols`. A `<column>` with no `width` in
  a `<row>` can come out narrower than a `<row>` inside it, which then
  wraps: give it a `width`.
- `align` on a `<text>` is `left`, `center`, `right` or `justify`; on a
  `<row>` or a `<column>` it is `start`, `center`, `end` or `stretch`.
- A `border` goes all round a box: there is no `border-bottom` or
  `border-top`. For lines between a table's rows, `row-border` and
  `head-border` on the `<table>`; for a line under a block, a `<divider>`.
- A `<text>` has no `padding`, `background` or `border`: put it in a
  `<column>` that has them.
- For none, leave the attribute out: `padding="0"` on a `<text>` is still
  an error, and `border="0"` or `border="none"` is one on any box, as a
  `border` is a thickness and a colour (`border="s #ccc"`).
- A run of spaces prints as one: for a wide gap, such as between a label
  and its value, put the words in texts of a `<row>` with a `gap`, or each
  in a column of its own width.
- A `<span>` takes no `data-` attribute. For a value from data inside a
  sentence, write a `<row gap="0">` of texts, the value's with
  `data-value`, and the spaces around it as `&#160;`: a plain space at the
  start or end of a text is dropped.

**Data.** A template reads its values from the data passed to the render:
`data-value="customer.name"` replaces a text's words, `data-source="items"`
repeats an element once per item of a list (paths inside it are the
item's), `data-if` and `data-if-not` keep an element or drop it. The words
written in the XML show when there is no data, so a template renders on its
own. Format numbers and dates in the data: a value is printed as it is.

A whole invoice template:

```xml
<lpdf version="1">
  <assets>
    <font name="body" core="Helvetica"/>
    <font name="bold" core="Helvetica-Bold"/>
  </assets>
  <tokens>
    <colors>
      <color name="primary" value="#1763cf"/>
      <color name="muted" value="#6b7280"/>
    </colors>
  </tokens>
  <document size="A4" font="body">
    <meta title="Invoice" lang="en"/>
    <section>
      <layout margin="48pt">
        <region pin="bottom">
          <row>
            <text font-size="s" color="muted" data-value="seller.name">Seller</text>
            <text width="fill" align="right" font-size="s" color="muted">Page {page} of {pages}</text>
          </row>
        </region>
        <column gap="l">
          <row align="center">
            <text font="bold" font-size="xl" color="primary">Invoice</text>
            <text width="fill" align="right" data-value="number">INV-0001</text>
          </row>
          <row gap="l">
            <column width="fill" gap="xs">
              <text font-size="s" color="muted">Billed to</text>
              <text data-value="customer.name">Customer</text>
              <text data-value="customer.city">City</text>
            </column>
            <column width="fill" gap="xs">
              <text font-size="s" color="muted">Date</text>
              <text data-value="date">2026-01-01</text>
            </column>
          </row>
          <table cols="3fr 1fr 1fr" border="s #e5e7eb" stripe="#f9fafb">
            <thead background="primary">
              <td padding="s"><text font="bold" color="#ffffff">Description</text></td>
              <td padding="s"><text font="bold" color="#ffffff" align="right">Qty</text></td>
              <td padding="s"><text font="bold" color="#ffffff" align="right">Amount</text></td>
            </thead>
            <tr data-source="items">
              <td padding="s"><text data-value="description">Item</text></td>
              <td padding="s"><text align="right" data-value="qty">1</text></td>
              <td padding="s"><text align="right" data-value="amount">0.00</text></td>
            </tr>
          </table>
          <row>
            <text font="bold">Total</text>
            <text font="bold" width="fill" align="right" data-value="total">0.00</text>
          </row>
          <text data-if="note" font-size="s" color="muted" data-value="note">Note</text>
        </column>
      </layout>
    </section>
  </document>
</lpdf>
```

## Recreating a document, moving a template

- **From a PDF or a picture:** read the page size and margins first, then
  the blocks from the top: a `row` for what sits side by side, a `column`
  for what stacks, a `table` for rows and columns of values, regions for
  what repeats on every page. Take the colours into `<tokens>`, and use a
  built-in font unless the developer has the font file or the text has
  letters a built-in font lacks (*Fonts*). Values that change from one
  document to the next become `data-value`s, with sample data.
- **Names and figures** come from the request or the project: never from
  this skill's examples, nor a template's placeholders, its maker's name,
  logo or "made with" line, unless asked.
- **Bands that reach the page edges**, such as a coloured header and a notes
  and total strip: put `margin="0"` on the `<layout>`, give each band its
  `background` and a `padding` as wide as the margin was, and the rest a
  `padding` of its own. A band then grows with what is in it, and the strip
  follows the table, whole with `paginate="no"`. A rect on a `<layer>` keeps
  the size it is given, so the flow's text runs past its edge or leaves a
  gap. Don't pin the strip to the foot with a box of the page's height
  (`height="full"`): a box with a `height` doesn't break, and what doesn't
  fit runs over what follows until the page's foot cuts it off, without an
  error. With no margin, a second page starts at the very edge: where the
  document can run on, keep the top and bottom margins (`margin="36pt 0"`),
  draw the band on a `<layer page="first">`, and give the header's box in
  the flow the band's height less the margin.

  ```xml
  <layout margin="0">
      <column gap="l">
          <row background="primary" padding="36pt" justify="between">
              <text font-size="xxl" color="surface">Invoice</text>
              <text color="surface" data-value="seller.name">Northstar</text>
          </row>
          <column padding="0 36pt" gap="m"><text>Bill to</text></column>
          <row align="stretch" paginate="no">
              <column width="fill" background="accent" padding="24pt 24pt 24pt 36pt"><text>Notes</text></column>
              <column width="230pt" background="primary" padding="24pt 36pt 24pt 24pt"><text align="right" color="surface" data-value="total">$9,342.00</text></column>
          </row>
      </column>
  </layout>
  ```
- **From HTML and CSS** (Razor, Twig, Jinja, Handlebars and the like):

  | Template | Lpdf |
  |---|---|
  | `{{ customer.name }}`, `@Model.Customer.Name` | `data-value="customer.name"` on the `<text>`, `<text data-value="…">` per value |
  | a loop over items | `data-source="items"` on the element that repeats |
  | an `if` | `data-if="path"`, `data-if-not="path"` |
  | `display: flex` in a column, in a row | `<column>`, `<row>` |
  | `flex: 1` | `width="fill"` |
  | `justify-content: space-between` | `justify="between"` |
  | CSS grid of equal columns | `<grid cols="n">` |
  | `<table>` with column widths | `<table cols="2fr 1fr 80pt">` |
  | `<b>`, `<strong>` | `<span bold="true">` in a `<text>` |
  | `<br>`, `<p>` | a new `<text>`: a `<text>` holds no other element than `<span>`, `<code-span>` and `<fn>` |
  | `px` | `pt`, at 0.75pt a pixel: `padding: 8px 12px` is `padding="6pt 9pt"`, a `2px` border `1.5pt` |
  | `@page` header and footer | `<region pin="top">`, `<region pin="bottom">` |
  | `page-break-before` | `paginate="break-before"` |

## In the app

The app keeps the XML file and renders it with its data. Make the engine
once and render with it each time.

```typescript
// Node.js: npm install @lpdfio/lpdf
import { readFileSync } from 'node:fs'
import { L } from '@lpdfio/lpdf'
const engine = L.engine()
const xml = readFileSync('templates/invoice.xml', 'utf8')
const pdf: Uint8Array = await engine.render(xml, { data: invoice })
```

```csharp
// .NET: dotnet add package Lpdfio.Lpdf
using Lpdf;
using Lpdf.Engine;
var engine = L.Engine();
var xml = File.ReadAllText("Templates/invoice.xml");
byte[] pdf = engine.Render(xml, new RenderOptions { Data = invoice });
```

```php
// PHP: composer require lpdfio/lpdf
use Lpdf\L;
use Lpdf\Engine\RenderOptions;
$engine = L::engine();
$xml = file_get_contents('templates/invoice.xml');
$pdf = $engine->render($xml, new RenderOptions(data: $invoice)); // string of bytes
```

```python
# Python: pip install lpdfio-lpdf
from pathlib import Path
from lpdf import L, RenderOptions
engine = L.engine()
xml = Path('templates/invoice.xml').read_text()
pdf: bytes = engine.render(xml, RenderOptions(data=invoice))
```

```java
// Java: io.lpdf:lpdf on Maven Central
import io.lpdf.*;
import java.nio.file.*;
var engine = L.engine();
var xml = Files.readString(Path.of("templates/invoice.xml"));
byte[] pdf = engine.render(xml, new RenderOptions().data(invoice));
```

- **Data paths** are the names the data has as JSON. .NET writes property
  names as they are declared, so a C# `Order` gives `Customer.Name`, not
  `customer.name`. Java takes maps, lists and records.
- **Files.** An SDK reads a `src` relative to the app's working directory,
  not the XML file. .NET reads files only through
  `EngineOptions.SrcFallback`, Java through `EngineOptions.srcFallback`. Or
  load the bytes with `loadFont(name, bytes)` and `loadImage(name, bytes)`
  and leave `src` out. An image that can't be read is an error, but a font
  that can't be read falls back to Helvetica without one: check the fonts
  in the PDF.
- **Run it.** Start the app and get the PDF of each case, such as each
  order and each branch of a `data-if`, by a request or a short script, and
  look at each (*The loop*, step 3). When one step can't be done, such as
  copying a font, run the rest and say what is left.
- **Code instead of XML:** `lpdf codegen --input invoice.xml --target <sdk>`
  writes the document as L builder code. Code takes no data: it fills the
  values from its own variables.
- Details, limits (5 seconds and 1,024 MB a render by default) and the
  license key: [references/sdk.md](references/sdk.md).

## Where to look

| File | What it covers |
|---|---|
| [references/sdk.md](references/sdk.md) | Each SDK's setup and render, time and memory limits, nesting depth, data from the SDKs, the L builder and its constants, the license key |
| [references/document.md](references/document.md) | Value types, assets, tokens (scales, aliases, colours, spot colours, gradients, rulings), `<document>`, `<meta>`, attachments, `<section>`, page numbers, pages that grow, columns, `<layout>`, regions, insets, running headers, page breaks |
| [references/layout.md](references/layout.md) | The attributes every box shares, `<column>`, `<row>`, `<grid>`, `<frame>`, `<shape>`, `<divider>` |
| [references/content.md](references/content.md) | `<text>`, `<span>`, footnotes, `<code>`, `<list>`, `<img>`, `<barcode>`, `<field>` |
| [references/table.md](references/table.md) | `<table>`: columns, header rows, spans, stripes, rows kept together |
| [references/chart.md](references/chart.md) | `<chart>`: bar, line, area, pie, donut, sparkline |
| [references/data.md](references/data.md) | Every `data-*` attribute, paths and loops, bulk records |
| [references/markdown.md](references/markdown.md) | `<markdown>` and its styles, `.md` files |
| [references/navigation.md](references/navigation.md) | `<link>`, `<bookmark>`, cross-references, the table of contents |
| [references/layers.md](references/layers.md) | `<layer>`, positions and anchors, `<rect>`, `<circle>`, `<line>`, `<path>`, `<text-at>`, `<img-at>`, `<barcode-at>` |
| [references/standards.md](references/standards.md) | Encryption, PDF/A, PDF/UA, PDF/X and bleed, fast web view, print and screen content |
| [references/invoices.md](references/invoices.md) | Factur-X and ZUGFeRD e-invoices |
| [references/existing-pdfs.md](references/existing-pdfs.md) | Stamping, merging and splitting existing PDFs |
| [references/patterns.md](references/patterns.md) | Whole documents and parts to start from |

## Examples

Whole documents to read as models, in [examples/](examples/). Each starts
with a comment that says what it shows. The fonts and images they name are
on GitHub, behind the "files" links.

| File | What it shows |
|---|---|
| [admission-letter.xml](examples/admission-letter.xml) | A one-page letter on a university letterhead, with the crest loaded as an image ([files](https://github.com/lpdfio/lpdf/tree/main/examples/0-admission-letter)). [admission-letter-markdown.xml](examples/admission-letter-markdown.xml) is the same letter written as Markdown |
| [resume.xml](examples/resume.xml) | A one-page résumé: colours and sizes named once as tokens, two columns, wrapping tags |
| [invoice.xml](examples/invoice.xml), [invoice.json](examples/invoice.json) | A two-page invoice filled from JSON: a repeating table, totals, a QR code, page numbers, and layers behind the layout |
| [report.xml](examples/report.xml), [report.json](examples/report.json) | A report filled from JSON: tables across pages, charts, images, a header and a footer, and a Tabloid world map drawn in a layer ([files](https://github.com/lpdfio/lpdf/tree/main/examples/3-report)) |
| [installment-contract.xml](examples/installment-contract.xml) | A four-page form: boxed tables, leader lines, a small type scale, and a rotated watermark |
| [brochure.xml](examples/brochure.xml) | A two-page landscape brochure where layers are the design and the layout sits over them: embedded fonts, shapes, a path, PDF/X ([files](https://github.com/lpdfio/lpdf/tree/main/examples/5-brochure)) |
| [book.xml](examples/book.xml) | A pocket book of twelve chapters: a custom page size, a chapter to a page, plates, running heads ([files](https://github.com/lpdfio/lpdf/tree/main/examples/6-book)). Long: read its start and one chapter |

## Rules

The rest of what the engine refuses, beside *Before you write*:

- A section holds any number of `<layer>`s and at most one `<layout>` or
  one `<markdown>`, painted in the order written. A second `<layout>`, a
  `<layout>` with a `<markdown>`, and a `<layout>` or `<layer>` straight in
  `<document>` are errors.
- `<layer>` cannot nest, and holds shapes, `text-at`, `img-at` and
  `barcode-at` only: a `<text>`, `<img>` or `<barcode>` in a layer is an
  error.
- A `<region>` is a direct child of `<layout>`, not of a box in it;
  regions on one edge stack in the order written.
- A layer element takes `anchor`, or both `x` and `y`. `width` and `height`
  replace `w` and `h`, and a circle or ellipse is placed by its box (no
  `cx`, `cy`). A barcode has no `size`.
- `<img-at>` and `<barcode-at>` need `width` or `height`. `max-lines` above
  1 on a `<text-at>` needs a `width`.
- `opacity` is on `<layer>`, on the layout's boxes (`column`, `row`, `grid`,
  `list`, `li`, `frame`, `td`) and on the layout's `<shape>`. On a layer's
  shape or an `-at` element it is an error. `data-source` is not allowed on
  a layer's elements.
- A `<markdown>` holds `<markdown-styles>` and `<markdown-content>` only,
  one of each at most, and the content is required. A rule (`h1`, `p`,
  `code`, `quote`, `li`, `a`, `strong`, `em`, `del`, `table`, `th`, `td`)
  belongs in `<markdown-styles>`, and takes only its own attributes. Raw
  HTML in the Markdown is left out with its words kept, except `<br>` and
  `<img>`, and a `$` is text: there is no math. A `<markdown-styles src>`
  needs the file loaded. A `<markdown>` cannot be in a `type="toc"` section.
- An `<li>` belongs inside a `<list>`, and a `<list>` holds `<li>` items
  only. `format`, `start`, `prefix` and `suffix` need `type="number"`,
  `bullet` needs a bullet list, and `start` is a whole number.
- `<code>` holds text and `<span>` only, and `tab-size` is a whole number
  from 1 to 16.
- `<fn>` works only in a `<text>` of the layout: in a table, a region or a
  `<text-at>` it is an error. `footnote-counter` is `page`, `section` or
  `document`.
- A `<text>` holds words, `<span>`, `<code-span>` and `<fn>`; a `<text-at>`
  words, `<span>` and `<code-span>`; an `<fn>` words and `<span>`; a
  `<span>` or a `<code-span>` words only. Any other element in one, an HTML
  `<b>` or `<br/>` among them, is an error.
- A `<shape>` `rect` or `ellipse` needs `width` and `height`, no `r`; a
  `circle` needs an `r`, no `width` or `height`.
- An alias is a slot's name of your own, never another alias, and it cannot
  be `xs` to `xxl`, `fill` or `full`. Any name passes the schema, so the
  engine catches a mistyped one.
- `gradient:name` is for a `background` or a `fill`, and the name must be in
  `<tokens><gradients>`. A stroke and a text colour take colours only.
- `ruling` on a section names a `<ruling>` of `<tokens><rulings>`. A set of
  `<lines>` takes a step or a count in each direction, not both, and makes
  no cell under 2.5pt; a count is 1 to 100.
- In a colour, `cmyk()` takes 0–100, `rgb()` 0–255, `hsl()` a hue 0–360
  and `%` on the rest, by commas or spaces but not both: out of range is an
  error. A gradient's colours are all CMYK, all RGB, or all tints of one
  spot colour, and only a spot colour takes a tint (`brand 30%`).
- `capture`, `capture-ref`, `capture-mode` and `capture-fallback` are on the
  layout `<text>` only, and never both `capture` and `capture-ref`.
- A table's `cols` are `fr`, `pt`, `mm`, `in`, `%` or `auto`
  (`"2fr 1fr 120pt 20%"`), and `auto` and `fr` cannot share a table.
- `stroke-dash` is dashes and gaps in turn, lengths or numbers in points
  (`"8 4 2 4"`): a negative part or all zeros is an error.
- A `<bookmark>` goes among layout elements, with one after it in its
  container, or first in a section (one there at most), never in a layer.
- A document has one `type="toc"` section at most.
- `ocg` is `print` or `screen`, on every element that draws. A form field
  can't be in `print` content. With `pdfa` or `pdfua` every group shows;
  with `pdfx` the file is the print version.
