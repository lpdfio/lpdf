# Encryption, PDF/A, PDF/UA, PDF/X, fast web view, print and screen content

The `<output>` settings of a document and the standards a file can meet.

## Encryption

The document says that it is encrypted, with which cipher and what a reader may do, in an `<output>` element of its `<document>`, after `<meta>` and before the sections. The passwords come with the render call: they change from one render to the next and never sit in a template. A document without `encrypt` renders unencrypted.

```xml
<document>
  <output encrypt="aes-256" allow="print fill-forms"/>
  <section>
    <layout margin="48pt"><text>Account statement</text></layout>
  </section>
</document>
```

```typescript
// Node
const pdf = await L.engine().render(xml, { userPassword: 'open-sesame', ownerPassword: 'owner-secret' })
```

```csharp
// .NET
using Lpdf.Engine; // RenderOptions

var pdf = L.Engine().Render(xml, new RenderOptions { UserPassword = "open-sesame", OwnerPassword = "owner-secret" });
```

```php
// PHP
use Lpdf\Engine\RenderOptions;

$pdf = L::engine()->render($xml, new RenderOptions(userPassword: 'open-sesame', ownerPassword: 'owner-secret'));
```

```python
# Python
from lpdf import RenderOptions

pdf = L.engine().render(xml, RenderOptions(user_password='open-sesame', owner_password='owner-secret'))
```

```java
// Java
import io.lpdf.RenderOptions;

byte[] pdf = L.engine().render(xml, new RenderOptions().userPassword("open-sesame").ownerPassword("owner-secret"));
```

A document built in code says it in its `output`, a `DocumentOutput` beside `DocumentMeta`, with the constants `Cipher` and `Permission` for the values:

```typescript
// Node
L.document({ output: { encrypt: Cipher.Aes256, allow: [Permission.Print, Permission.FillForms].join(' ') } }, [...])
```

```csharp
// .NET
L.Document(new DocumentAttr(Output: new DocumentOutput(Encrypt: Cipher.Aes256, Allow: $"{Permission.Print} {Permission.FillForms}")), [...])
```

```php
// PHP
L::document(new DocumentAttr(output: new DocumentOutput(encrypt: Cipher::Aes256, allow: Permission::Print . ' ' . Permission::FillForms)), [...])
```

```python
# Python
L.document(DocumentAttr(output=DocumentOutput(encrypt=Cipher.AES_256, allow=f"{Permission.PRINT} {Permission.FILL_FORMS}")), [...])
```

```java
// Java
L.document(new DocumentAttr().output(new DocumentOutput().encrypt(Cipher.AES_256).allow(Permission.PRINT + " " + Permission.FILL_FORMS)), List.of(...))
```

- **`encrypt`** names the cipher: `aes-256`, or `rc4-128`, which PDF 2.0 deprecates; use it only for a reader that cannot open AES-256.
- **`allow`** lists what a reader may do without the owner password, separated by spaces: `all`, or any of `print`, `modify`, `copy`, `annotate`, `fill-forms`, `accessibility`, `assemble` (`Permission.All` and the rest in the SDKs). A permission comes only from naming it: without `allow`, with `allow=""`, or with a `null` allow in a kit tree, nothing is allowed, and `allow="all"` allows everything. So a value lost on the way, such as a `NaN` in JavaScript that `JSON.stringify` writes as `null`, locks the file rather than opening it. `print` allows printing at full quality; printing at low quality only is not offered. It needs `encrypt`. The permissions are advisory: a reader that follows the standard honors them, and a tool that does not can strip them. For privacy use an open password.
- **The owner password is required**, and opens the file with every permission. The user password is optional: left out, or `''`, anyone can open the file and only `allow` applies.
- **An AES-256 render is random**: each render gets a fresh key, so one document rendered twice gives two different files, and a hash of the bytes can't be compared or cached. RC4-128 renders are identical for identical input. With a password the SDK draws 32 bytes from the platform's secure generator for each render and sends them as `entropy`; the engine refuses an AES-256 request without at least 32.
- Passwords are UTF-8, cut at 127 bytes for AES-256 and 32 for RC4-128, with no SASLprep: keep them ASCII if every reader must open the file.
- **A render without the passwords** asks by name to skip the encryption, and gets the PDF unencrypted: `skipEncryption: true` in Node and PHP, `skip_encryption=True` in Python, `SkipEncryption = true` in .NET, `skipEncryption(true)` in Java, on the same options. Without it a document that asks for encryption and has no owner password is an error, so encryption is never skipped by omission.
- **Errors, each saying what to change:** `encrypt` with no owner password; passwords for a document without `encrypt`, so a file never goes out unencrypted while the caller believes it is locked; passwords together with skipping the encryption; `allow` without `encrypt`; a word in `allow` that isn't `all` or a permission, or a cipher in `encrypt` that isn't one.
- The `lpdf` command line takes no passwords, since a password on the command line shows to anyone on the machine: `lpdf convert` and `lpdf benchmark` render a document that asks for encryption only with `--skip-encryption`, unencrypted, and say so without it.
- In VS Code, **Lpdf: Export PDF** asks for the owner password and an optional open password, each typed twice and checked against the document's cipher, when the document asks for encryption, then where to save. The passwords are asked for each time and never stored. The preview, like the playground on lpdf.io, shows such a document unencrypted and says so.

## PDF/A

`pdfa` on the document's `<output>` (the element of the encryption, after `<meta>`) writes the PDF as PDF/A (ISO 19005), the file archives, courts, public bodies and banks ask for: `2b` keeps the look of every page, `2u` also maps all text to Unicode, so it can be searched and copied, and `2a` also tags the file with the structure a screen reader reads. `3a`, `3b` and `3u` are the same levels of part 3, which also carries `<attachments>` of any kind, as a Factur-X e-invoice does (see [Factur-X e-invoices](invoices.md#factur-x-e-invoices)). Parts 2 and 3 allow transparency, so opacity, shadows and gradients stay. A file can be PDF/A and PDF/UA (the tagged PDF of the PDF/UA section) at once: `<output pdfa="2u" pdfua="1"/>`, or `<output pdfa="2a" pdfua="1"/>` at level a.

**Level a** (`2a`, `3a`) tags the file as `pdfua` does, from the same `role`, `alt` and `lang`, but runs none of PDF/UA's checks: without `pdfua`, a level-a document may have no `title` or `lang`, its headings may skip levels, and an `img` or `barcode` without `alt` is decoration. That is valid PDF/A-2a, but a screen reader can't tell what its images show: for a file a screen reader can use, write `pdfua="1"` beside it, which asks for all of that and declares both standards. Level a adds an error of its own: a character of Unicode's private use area (U+E000 to U+F8FF, planes 15 and 16), such as an icon font's symbols, which level a must give replacement text (`ActualText`) the engine doesn't write: use the character Unicode has for it, an `img` with `alt`, or level u. The same text renders at `2b`, `2u` and with `pdfua` alone.

```xml
<lpdf version="1">
  <assets>
    <font name="body" src="fonts/Inter-Regular.ttf"/>
  </assets>
  <document font="body">
    <meta title="Annual report" author="Finance"/>
    <output pdfa="2u"/>
    <section>
      <layout margin="48pt"><text>Annual report</text></layout>
    </section>
  </document>
</lpdf>
```

The engine has no clock, and a PDF/A file carries its date, so the render gives it: an ISO 8601 date or date and time, such as `2026-10-31` or `2026-10-31T09:30:00+01:00`, a fraction of a second dropped. It is written as both the creation and the modification date.

```typescript
// Node
const pdf = await L.engine().render(xml, { createdOn: new Date().toISOString() })
L.document({ font: 'body', output: { pdfa: '2u' } }, [...])
```

```csharp
// .NET: the font's src is read through SrcFallback, or loaded with LoadFont
using Lpdf.Engine; // EngineOptions, RenderOptions

var engine = L.Engine(new EngineOptions { SrcFallback = File.ReadAllBytes });
var pdf = engine.Render(xml, new RenderOptions { CreatedOn = DateTimeOffset.Now.ToString("o") });
L.Document(new DocumentAttr(Font: "body", Output: new DocumentOutput(PdfA: "2u")), [...])
```

```php
// PHP
use Lpdf\Engine\RenderOptions;

$pdf = L::engine()->render($xml, new RenderOptions(createdOn: date('c')));
L::document(new DocumentAttr(font: 'body', output: new DocumentOutput(pdfa: '2u')), [...])
```

```python
# Python
from datetime import datetime, timezone
from lpdf import RenderOptions

pdf = L.engine().render(xml, RenderOptions(created_on=datetime.now(timezone.utc).isoformat()))
L.document(DocumentAttr(font="body", output=DocumentOutput(pdfa="2u")), [...])
```

```java
// Java: the font's src is read through srcFallback, or loaded with loadFont
var engine = L.engine(new EngineOptions().srcFallback(src -> Files.readAllBytes(Path.of(src))));
byte[] pdf = engine.render(xml, new RenderOptions().createdOn(Instant.now().toString()));
L.document(new DocumentAttr().font("body").output(new DocumentOutput().pdfa("2u")), List.of(...))
```

- **What the file gets:** every font embedded and subset with a Unicode map; an XMP packet with the part and level, the `meta` (title, author, subject, keywords, creator), the producer and the dates, the same as the information dictionary; the sRGB output intent, a profile bundled in the engine that gives RGB colors and images their meaning; a file ID, the same for the same document and date; links that print. The same document and date give the same bytes.
- **Errors, each saying what to change:** text in a built-in font, the default Helvetica included, which is not embedded (the error names the text: declare a font in `<assets>` and set `font` on the document or the text); a font declared in `<assets>` whose file was not loaded; a font whose license (OS/2 `fsType`) forbids embedding; a character the font has no glyph for; a CMYK color or gradient, or a spot color whose `value` is `cmyk()`, which the sRGB output intent doesn't cover; a form field in a built-in font, or one whose value or options have a character its font lacks (set a font of `<assets>` on the document, which the fields take), and a push button (`type="button"`); a barcode's digits (`hrt`), drawn in Helvetica, so `hrt="false"`; `encrypt` on the same `output`, as PDF/A forbids encryption; `pdfx` on the same `output` (see *PDF/X*); `<attachments>` with `2a`, `2b` or `2u` (PDF/A-2 may carry only PDF/A files, which the engine can't check: write `3a`, `3b` or `3u`); at level a, a private-use character (see *Level a* above); a render without `createdOn`, or with one that is not a date.
- `lpdf convert` gives a document that asks for PDF/A, PDF/UA or PDF/X the time it renders as `createdOn`, to the second in UTC, with its fonts read from their `src`, relative to the document; a document that asks for none is left undated. In VS Code the preview and **Export PDF** give every render its time as `createdOn`, to the second in UTC, so a PDF/A document previews and exports there, with its fonts read from their `src`, next to the document or in the workspace root. In VS Code, a document without `pdfa` is dated the same way, so two exports of it differ in their date.
- Lpdf's CI checks a document at each of the four levels with veraPDF, the PDF Association's reference validator; run veraPDF on a file to check it against the level it declares.

## PDF/UA

`pdfua="1"` on the document's `<output>` writes the PDF as PDF/UA-1 (ISO 14289-1), a tagged PDF a screen reader can read: what each thing on a page is, in reading order, and the rest marked as decoration to skip. Accessibility law (the European Accessibility Act, ADA Title II) reaches generated statements, invoices and tickets. The tags come from the elements: nothing is tagged by hand. It combines with `pdfa`, and with `pdfx`, whose links are read as text. A document without `pdfua` is not tagged, and `alt` and `role` change nothing in it, unless its `pdfa` is level a (`2a`, `3a`), which tags it the same way without PDF/UA's checks (see *PDF/A*). `lang` goes in every file, tagged or not (see [Document](document.md#document)).

```xml
<lpdf version="1">
  <assets>
    <font name="body" src="fonts/Inter-Regular.ttf"/>
    <image name="logo" src="logo.png"/>
  </assets>
  <document font="body">
    <meta title="Invoice 1234" lang="en-US"/>
    <output pdfua="1"/>
    <section>
      <layout margin="48pt">
        <img name="logo" width="80pt" alt="Acme Corp"/>
        <text role="h1" font-size="24pt">Invoice 1234</text>
        <text>Thank you for your order.</text>
        <barcode type="qr" data="https://pay.example/1234" width="72pt" alt="QR code to pay this invoice"/>
      </layout>
    </section>
  </document>
</lpdf>
```

- **What the document writes:** `lang` on `<meta>`, a language tag (`en`, `en-US`, `de-CH`), and a `title`, both required. `role="h1"` … `"h6"` on a `<text>` makes it a heading (no other look: set size and weight as usual); a text without it is a paragraph. The first heading is `h1`, and going down they skip no level (`h1` → `h3` is an error; going back up is free). `alt` on every `<img>`, `<barcode>` and `<chart>` of the layout: what the image or the chart shows, what the barcode is for (its data is never read out); `alt=""` marks it as decoration.
- **Layers** are decoration by default, with their `text-at`, as headers and footers are: a watermark, a running title, a logo's letters. A `<layer alt="…">` is one figure with that description, read at its place: a layer before the layout before it, one after it after it. An `img-at` or `barcode-at` takes no `alt` of its own.
- **What is tagged:** `text` (paragraph or heading; one element across lines and pages), `table` (the `thead` row's cells are column headers, `TH` with scope, the body rows in a `TBody`, spans kept), `list` (a number is the item's label, a bullet or a checkbox is decoration), `link` and `span href` (a link described by its words), `fn` (a note at the foot of the page, with an ID), a `toc` section (TOC and its entries), `markdown` (headings carry their level, images keep their alt text: `![alt](src)`, or the `alt` of an `<img>`), images, barcodes, charts and layers with `alt` (figures). Decoration: `region` (header, footer, page numbers), layers without `alt`, `divider`, `shape`, backgrounds, borders, `alt=""`, a `thead` repeated on the next page, the attribution line. A header in the first column of each row is not marked as a row header.
- **The render** needs `createdOn`, as PDF/A does (see *PDF/A*), and a document built in code asks for it in its `output` and gives the language in its `meta`: `output: { pdfua: '1' }, meta: { title, lang }` in Node; `DocumentOutput(PdfUa: "1")` and `DocumentMeta(Lang: …)` in .NET; `DocumentOutput(pdfua: '1')`, `DocumentMeta(lang: …)` in PHP; `DocumentOutput(pdfua='1')`, `DocumentMeta(lang=…)` in Python; `new DocumentOutput().pdfua("1")`, `new DocumentMeta().lang(…)` in Java. `alt` and `role` are on `ImgAttr`, `BarcodeAttr`, `ChartAttr`, `LayerAttr` and `TextAttr` (`Alt`, `Role` in .NET).
- **Errors, each saying what to change:** no `title` or `lang` on `<meta>`; an `img`, `barcode` or `chart` without `alt` (the error names it); a first heading that is not `h1`, or one that skips a level going down; text in a built-in font, the default Helvetica included (declare a font in `<assets>`); a font whose file was not loaded, or whose license forbids embedding; a character the font has no glyph for; a barcode's digits (`hrt`), which are Helvetica; a form field, which a PDF/UA file holds as a Form element of its structure, and the engine doesn't write one; with `encrypt`, an `allow` that leaves out `accessibility`; a render without `createdOn`.
- Lpdf's CI checks a document with each thing that is tagged against veraPDF's PDF/UA-1 profile. A validator checks what a machine can; whether an alt text says what matters and the reading order makes sense takes a screen reader (VoiceOver, NVDA).

## PDF/X

`pdfx="4"` on the document's `<output>` writes the PDF as PDF/X-4 (ISO 15930-7), the file a commercial printer asks for, made for the printer's own press. `profile` names the press profile, an ICC file the printer gives out (FOGRA39 or FOGRA51 in Europe, GRACoL or SWOP in the US), declared as `<profile>` in `<assets>`: the engine bundles none. The two need each other. PDF/X-1a (CMYK only, no transparency) is not written. It combines with `pdfua`, not with `pdfa` or `encrypt`.

```xml
<lpdf version="1">
  <assets>
    <font name="body" src="fonts/Inter-Regular.ttf"/>
    <profile name="press" src="profiles/printer-coated.icc"/>
  </assets>
  <document font="body" bleed="3mm" background="cmyk(0, 2, 6, 0)">
    <meta title="Spring brochure"/>
    <output pdfx="4" profile="press"/>
    <section>
      <layer>
        <rect x="-9pt" y="-9pt" width="614pt" height="140pt" fill="cmyk(100, 0, 0, 0)"/>
      </layer>
      <layout margin="48pt"><text font-size="32pt" color="#ffffff">Spring collection</text></layout>
    </section>
  </document>
</lpdf>
```

```typescript
// Node: a profile's src is read from disk, or its bytes loaded with loadProfile under its ref or name
const pdf = await L.engine()
  .loadProfile('press', readFileSync('profiles/printer-coated.icc'))
  .render(xml, { createdOn: new Date().toISOString() })
L.document({ font: 'body', bleed: '3mm', meta: { title: 'Spring brochure' },
  assets: { profiles: [{ name: 'press', src: 'profiles/printer-coated.icc' }] },
  output: { pdfx: '4', profile: 'press' } }, [...])
```

```csharp
// .NET: a profile's src is read through SrcFallback, or loaded with LoadProfile
var engine = L.Engine(new EngineOptions { SrcFallback = File.ReadAllBytes });
var pdf = engine.Render(xml, new RenderOptions { CreatedOn = DateTimeOffset.Now.ToString("o") });
L.Document(new DocumentAttr(Font: "body", Bleed: "3mm", Meta: new DocumentMeta(Title: "Spring brochure"),
    Assets: new DocumentAssets(Profiles: [new ProfileAttr { Name = "press", Src = "profiles/printer-coated.icc" }]),
    Output: new DocumentOutput(PdfX: "4", Profile: "press")), [...])
```

```php
// PHP
$pdf = L::engine()->loadProfile('press', file_get_contents('profiles/printer-coated.icc'))
    ->render($xml, new RenderOptions(createdOn: date('c')));
L::document(new DocumentAttr(font: 'body', bleed: '3mm', meta: new DocumentMeta(title: 'Spring brochure'),
    assets: new DocumentAssets(profiles: [new ProfileAttr(name: 'press', src: 'profiles/printer-coated.icc')]),
    output: new DocumentOutput(pdfx: '4', profile: 'press')), [...])
```

```python
# Python
pdf = L.engine().load_profile("press", Path("profiles/printer-coated.icc").read_bytes()) \
    .render(xml, RenderOptions(created_on=datetime.now(timezone.utc).isoformat()))
L.document(DocumentAttr(font="body", bleed="3mm", meta=DocumentMeta(title="Spring brochure"),
    assets=DocumentAssets(profiles=[ProfileAttr(name="press", src="profiles/printer-coated.icc")]),
    output=DocumentOutput(pdfx="4", profile="press")), [...])
```

```java
// Java: a profile's src is read through srcFallback, or loaded with loadProfile
var engine = L.engine(new EngineOptions().srcFallback(src -> Files.readAllBytes(Path.of(src))));
byte[] pdf = engine.render(xml, new RenderOptions().createdOn(Instant.now().toString()));
L.document(new DocumentAttr().font("body").bleed("3mm").meta(new DocumentMeta().title("Spring brochure"))
    .assets(new DocumentAssets().profiles(List.of(new ProfileAttr().name("press").src("profiles/printer-coated.icc"))))
    .output(new DocumentOutput().pdfx("4").profile("press")), List.of(...))
```

- **Bleed:** `bleed` on `<document>` (a length, such as `3mm`, which most printers ask for), overridden by a `<section bleed>`; `0mm` takes it away. The PDF page grows by it on every side: its `TrimBox` is the page's `size` and its `BleedBox` and `MediaBox` the grown page. The page `background` fills the bleed; the layout keeps to the trimmed page, so a document lays out the same with or without one, and a layer reaches into the bleed with coordinates below zero or past the page (`x="-9pt"` above). `bleed` works without `pdfx`: the boxes and the grown page, nothing else.
- **Colors:** `cmyk()` stays CMYK, as the printer separates it; a spot color stays an ink of its own, a Separation the printer prints from its own plate, with its tints and overprint (see [Spot colors](document.md#spot-colors)); hex, `rgb()`, `hsl()` and images in color, whatever their format, are RGB, tied to the sRGB profile the engine bundles (`DefaultRGB` on every page, and transparency groups blend in sRGB), so the printer's RIP converts them the same way every time. Opacity, shadows and gradients stay: X-4 allows transparency.
- **What the file gets:** `TrimBox` and `BleedBox` on every page; the press profile as its one output intent (`GTS_PDFX`, `Custom`, with the profile's description); RGB tied to sRGB; every font embedded and subset; a PDF 1.6 header; `GTS_PDFXVersion` and `/Trapped /False` in the information dictionary; an XMP packet with the version, the title, the dates and the media management ids; `createdOn` as both dates; a file ID, the same for the same document and date. **No links**: PDF/X allows nothing clickable on the printed page, so `<link>`, a span's `href`, Markdown links, table of contents entries, footnote links and the attribution line print their text and are not clickable; bookmarks stay.
- **Errors, each saying what to change:** `pdfx` without `profile` or `profile` without `pdfx`; a profile that is not declared in `<assets>`, not loaded (the error names `loadProfile('key', bytes)`), not an ICC profile, or not a printer profile (a display profile such as sRGB is named as one); no `title` on `<meta>`; text in a built-in font, the default Helvetica included (the error names the text); a font whose file was not loaded or whose license forbids embedding; a character the font has no glyph for; a barcode's digits (`hrt`); a form field; a CMYK color or gradient, or a spot color whose `value` is `cmyk()`, when the press profile is gray or RGB; `encrypt` (PDF/X forbids encryption), `pdfa` (PDF/A keeps to sRGB, PDF/X to the press profile) or `<attachments>` with `pdfx`; a render without `createdOn`.
- In VS Code the preview and **Export PDF** read a `<profile src>` next to the document or in the workspace root, as they read fonts, and date every render, so a PDF/X document previews and exports there. No free tool validates PDF/X: check a file with Acrobat Pro's Preflight ("Verify compliance with PDF/X-4") or the printer's own preflight; Lpdf's CI checks every part of a PDF/X fixture and opens it with qpdf.

## Fast web view

`linearize="true"` on the document's `<output>` writes the PDF linearized (ISO 32000-1, Annex F), which readers call fast web view: page 1 and everything it draws come first, with hint tables that say where every other page is, so a viewer that fetches the file by byte ranges, as a browser's does, shows page 1 while the rest downloads and fetches any other page on its own. It pays off for large documents read in a browser (statements, catalogues, reports, books) and changes nothing a viewer shows. It combines with every other attribute of `<output>`; without it, or with `false`, the file is written as before.

```xml
<document>
  <meta title="Spring catalogue"/>
  <output linearize="true"/>
  <section><layout margin="48pt"><text>Page 1 shows while the rest downloads.</text></layout></section>
</document>
```

```typescript
// Node: a boolean, as in every SDK
L.document({ output: { linearize: true } }, [...])
```

```csharp
// .NET
L.Document(new DocumentAttr(Output: new DocumentOutput(Linearize: true)), [...])
```

```php
// PHP
L::document(new DocumentAttr(output: new DocumentOutput(linearize: true)), [...])
```

```python
# Python
L.document(DocumentAttr(output=DocumentOutput(linearize=True)), [...])
```

```java
// Java
L.document(new DocumentAttr().output(new DocumentOutput().linearize(true)), List.of(...))
```

- **What the file gets:** a linearization dictionary first, then the first page's cross-reference section, the objects opening needs, a hint stream (page offsets, shared objects, and the outline when the document has bookmarks), page 1 with everything it draws, each other page with what only it draws, in page order, the objects later pages share, and the rest. Each page names only the fonts and images it draws; a file that isn't linearized names all of them on every page, which would put them all before page 1. The same document gives the same bytes.
- **With `encrypt`:** the file is encrypted first and linearized last, so the hints point at the encrypted objects; the passwords come with the render call as for any encrypted document (*Encryption*).
- **Serving it:** a viewer fetches by range only from a server that answers range requests, as static file servers, S3 and CDNs do. Check with a ranged GET, `curl -s -o /dev/null -w '%{http_code}\n' -r 0-1023 <url>`, which prints `206`; a `HEAD` may get `200` even from a server that serves ranges (lpdf.io's does). A server that sends the whole file gains nothing from it.
- **Afterwards:** any change to the file after the render (a stamp, a signature or pages merged in by another tool) ends the linearization: the file still opens, but a viewer loads it whole. Render again, or linearize the changed file again with `qpdf --linearize`.
- Lpdf's CI checks the files with `qpdf --check-linearization`, which reads the hint tables back against the file.

## Print and screen content

`ocg` on an element puts it, and everything in it, in an optional content group, which the viewer shows or hides as it shows or prints the page: `ocg="print"` is printed and not shown on screen, `ocg="screen"` is shown on screen and not printed. For a "Pay online" link on screen, a line to cut along and a return slip on paper, a stamp on the printed copy. Any other value is an error that names it (`invalid ocg value: 'paper' (expected 'print' or 'screen')`), and the document declares nothing.

```xml
<layout margin="40pt">
  <text>Invoice 2026-1105 · EUR 1,240.00</text>
  <text ocg="screen" color="#0047ab">Pay online at example.com/pay, or print this page to pay by transfer.</text>
  <column ocg="print" border="1pt #c00000" padding="12pt" gap="8pt">
    <text>Return slip: send it with your payment</text>
    <row gap="8pt" align="center"><text>Amount paid:</text><frame width="120pt" height="20pt" border="0.5pt #c00000"/></row>
  </column>
</layout>
```

```typescript
// Node: a string, as in every SDK
L.text({ ocg: 'print' }, ['Printed']), L.column({ ocg: 'screen' }, [...])
```

```csharp
// .NET
L.Text(new TextAttr { Ocg = "print" }, ["Printed"]), L.Column(new ColumnAttr { Ocg = "screen" }, [...])
```

```php
// PHP
L::text(new TextAttr(ocg: 'print'), ['Printed']), L::column(new ColumnAttr(ocg: 'screen'), [...])
```

```python
# Python
L.text(TextAttr(ocg="print"), ["Printed"]), L.column(ColumnAttr(ocg="screen"), [...])
```

```java
// Java
L.text(new TextAttr().ocg("print"), List.of("Printed")), L.column(new ColumnAttr().ocg("screen"), List.of(...))
```

- **Where:** on every element that draws: the layout's boxes and leaves (`column` to `field`, `table`, `thead`, `tr`, `td`, `link`, `divider`, `img`, `barcode`, `shape`, `text`, `code`), `layer`, and each element a layer draws (`rect`, `circle`, `ellipse`, `line`, `path`, `text-at`, `img-at`, `barcode-at`). Not on `region`, `markdown`, `section` or the parts of a text (`span`, `code-span`, `fn`): put it on the elements a region holds, or on the text a span is in.
- **Room:** hidden content keeps its room, so nothing moves: screen content leaves a gap on paper and print content one on screen. To show one thing or the other in the same place, put both in a layer as `text-at`s at the same `x` and `y`.
- **Nesting:** an element with a group inside an element with another shows only where both show, which is never (a `screen` note in a `print` slip). Every part of grouped content split across pages, and of content repeated on each page (an element in a region, a table's header row), is in its group.
- **Viewers:** both groups start on, and the viewer turns one off by the page's use (`/AS` events and each group's print and view usage). Acrobat, Chrome and Firefox switch them; Preview and Safari on the Mac show everything, on screen and in print. A layers panel lists them as "Print only" and "Screen only".
- **Links and fields:** a link in print content is drawn and printed and writes no link annotation, so nothing is clickable where nothing shows (Acrobat and Chrome would ignore an annotation's own group). A form field in print content, itself or anywhere below, is an error that says to use a `<frame>` with a border for a box filled in by hand; a field in screen content is fine.
- **PDF/A, PDF/UA:** with `pdfa` or `pdfua` on the output, everything shows: the groups are dropped before the layout, so the file is the document without `ocg`, tagged as usual, and a link in print content is a link. PDF/A-2 and PDF/UA-1 forbid the entry that switches groups. A field in print content is still an error.
- **PDF/X:** with `pdfx`, the file is the print version. PDF/X-4 has no switching between screen and print, and a press prints what is on by default, so the `print` group is on and the `screen` group off in the default configuration, with no usage and no `/AS`, and `/Order` lists both so a layers panel shows them: the press prints the print version, a viewer shows it too, and a reader can turn "Screen only" on by hand. With `pdfua` as well, everything shows.
- **Not hidden from readers:** grouped content stays in the file, where it can be selected, searched and copied. It is presentation, never a way to keep something secret.
- Lpdf's CI renders samples with pdf.js as Firefox shows and prints them, and checks the PDF/A and PDF/UA files with groups with veraPDF.
