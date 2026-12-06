# Existing PDFs: stamping, merging, splitting

What the SDKs do with PDFs that Lpdf did not make.

## Stamping existing PDFs

`stamp` on the engine, beside `render`, draws PNG images over the pages of a PDF Lpdf did not make: a signature on a contract, a company seal, an APPROVED or PAID stamp, a QR code on a certificate. It takes the PDF's bytes, a list of `StampAttr` and an optional `StampOptions`, and returns the PDF with them. Nothing is laid out: no XML, no document, and the pages stay as they are. One call takes any number of stamps.

```typescript
// Node: a promise, on the render worker, as render
import { L, type StampAttr } from '@lpdfio/lpdf'
const signed = await L.engine().stamp(contract, [
  { image: signature, page: 'last', x: '72pt', y: '640pt', width: '144pt', height: '36pt', justify: 'end' },
  { image: seal, page: 'each', anchor: 'top-right', x: '-36pt', y: '36pt', width: '72pt', height: '72pt', maxGrow: 1.5 },
])
```

```csharp
// .NET: StampAttr and StampOptions are in Lpdf.Engine, beside RenderOptions
byte[] signed = L.Engine().Stamp(contract, [
    new StampAttr { Image = signature, Page = "last", X = "72pt", Y = "640pt", Width = "144pt", Height = "36pt", Justify = "end" },
    new StampAttr { Image = seal, Page = "each", Anchor = "top-right", X = "-36pt", Y = "36pt", Width = "72pt", Height = "72pt", MaxGrow = 1.5 },
]);
```

```php
// PHP: use Lpdf\Engine\StampAttr (and StampOptions); image, page, width and height come first, so pass the rest by name
$signed = L::engine()->stamp($contract, [
    new StampAttr(image: $signature, page: 'last', x: '72pt', y: '640pt', width: '144pt', height: '36pt', justify: 'end'),
    new StampAttr(image: $seal, page: 'each', anchor: 'top-right', x: '-36pt', y: '36pt', width: '72pt', height: '72pt', maxGrow: 1.5),
]);
```

```python
# Python: from lpdf import StampAttr, StampOptions
signed = L.engine().stamp(contract, [
    StampAttr(image=signature, page="last", x="72pt", y="640pt", width="144pt", height="36pt", justify="end"),
    StampAttr(image=seal, page="each", anchor="top-right", x="-36pt", y="36pt", width="72pt", height="72pt", max_grow=1.5),
])
```

```java
// Java: import io.lpdf.StampAttr; import io.lpdf.StampOptions;
byte[] signed = L.engine().stamp(contract, List.of(
    new StampAttr().image(signature).page("last").x("72pt").y("640pt").width("144pt").height("36pt").justify("end"),
    new StampAttr().image(seal).page("each").anchor("top-right").x("-36pt").y("36pt").width("72pt").height("72pt").maxGrow(1.5)
));
```

- **Options:** `image`, the PNG's bytes (required); `page`, a page scope as a layer's: `3`, `1-2`, `last`, `each`, `odd`, `even`, `1,3,5-last` (required; a page the PDF doesn't have is an error); `x`, `y` and `anchor`, placed as a layer element is: the box's top-left corner from the page's, or with one of the nine anchors, signed offsets from that point (`x` and `y` are required without `anchor`); `width` and `height`, the box (required); `align` and `justify`, `start`, `center` (default) or `end`, where the image sits across and down the box; `scale`, `fit` (default) or `fill`; `maxGrow`, a number from 1 (default 1). Lengths in `pt`, `mm` or `in`.
- **The page** is the page as a viewer shows it: its crop box, turned by its `/Rotate`. On a rotated page the box turns with it and the image stands upright to the reader.
- **Sizing:** the image keeps its proportions, never distorted or cut. Its natural size comes from the resolution the PNG records (`pHYs`: 600 px at 300 dpi is 2 in), or a pixel to a point when it records none, as a browser canvas and so a signature pad does. `fit` shrinks an image larger than the box and keeps a smaller one at its natural size, so it doesn't blur; `maxGrow` lets it grow to that many times its natural size, never past the box. `fill` takes the largest size that fits. Sharpness comes from the pixels sent: export a signature pad at 2× or 3×.
- **Images:** PNG only, every color type and bit depth (1-bit scans included), with transparency kept (an alpha channel, the transparent entries of a palette, the transparent color of a gray or RGB PNG); an interlaced PNG is an error, and so is a JPEG or any other format (convert it to PNG). The same bytes given to several stamps are embedded once (in Node, .NET, Python and Java, the same object; in PHP, equal strings).
- **The output** is the input, byte for byte, with an incremental update after it. An owner password stays, with its permissions; a PDF that needs a password to open is an error.
- **Signed PDFs** are an error unless `allowSigned` is set (`the PDF is signed, and Acrobat shows a signature as invalid once a stamp has changed a page after signing: set the allow-signed option to stamp it anyway`): a signature field that holds a signature, or a certifying signature. The stamp would keep the bytes the signature covers, but Acrobat shows the signature as invalid, since the stamp changes a page after signing, so stamp first, then sign. An empty signature field is no signature. `allowSigned` is the one field of `StampOptions`, the third argument, off by default: `stamp(pdf, stamps, { allowSigned: true })` in Node, `new StampOptions { AllowSigned = true }` in .NET, `new StampOptions(allowSigned: true)` in PHP, `StampOptions(allow_signed=True)` in Python, `new StampOptions().allowSigned(true)` in Java. With it the file is stamped, and Acrobat shows its signature as invalid.
- **PDF/A** files of parts 1 to 3 stay PDF/A: images in sRGB at 8 bits, and the color space PDF/A asks of a page with transparency. A PNG with transparency on a PDF/A-1 file is an error: flatten it onto white. Images are drawn as artifacts, so a tagged (PDF/UA) file stays valid.
- **Without a license key** each stamped page gets the attribution line a render draws, the Lpdf mark and name, once, in its top-right corner, over the stamps and the page's content. It links to lpdf.io, except on a tagged file.
- **Not a redaction, not a signature:** a stamp covers, it does not remove, so text under it can still be selected and found. It draws a mark; it does not sign the file's bytes.
- **Errors** are the SDK's render error (`LpdfRenderError` in Node, `EngineException` elsewhere), naming the stamp: `stamp 2: the PDF has no page 3: it has 2 pages`, `stamp 1: has no position: give it x and y, or an anchor`. A Node or Python `image` that is not bytes is a `TypeError`, and in Java a stamp without its image, page, width or height is an `IllegalArgumentException`.

## Merging PDFs for print

`merge` on the engine, beside `render` and `stamp`, takes existing PDFs and returns one PDF made for printing: several contracts from different tools, sent to the printer as one file. It takes a list of `PdfSource`, each the file's `name` and its `pdf` bytes, and an optional `MergeOptions`. Nothing is laid out: each page is drawn as it looked, and what is not on the printed page is left behind.

```typescript
// Node: a promise, on the render worker, as render
import { L } from '@lpdfio/lpdf'
const merged = await L.engine().merge([
  { name: 'contract-a.pdf', pdf: a },
  { name: 'contract-b.pdf', pdf: b },
], { doubleSided: true })
```

```csharp
// .NET: PdfSource and MergeOptions are in Lpdf.Engine, beside StampAttr
byte[] merged = L.Engine().Merge(
    [new PdfSource { Name = "contract-a.pdf", Pdf = a }, new PdfSource { Name = "contract-b.pdf", Pdf = b }],
    new MergeOptions { DoubleSided = true });
```

```php
// PHP: use Lpdf\Engine\PdfSource; use Lpdf\Engine\MergeOptions;
$merged = L::engine()->merge(
    [new PdfSource(name: 'contract-a.pdf', pdf: $a), new PdfSource(name: 'contract-b.pdf', pdf: $b)],
    new MergeOptions(doubleSided: true),
);
```

```python
# Python: from lpdf import PdfSource, MergeOptions
merged = L.engine().merge(
    [PdfSource(name="contract-a.pdf", pdf=a), PdfSource(name="contract-b.pdf", pdf=b)],
    MergeOptions(double_sided=True),
)
```

```java
// Java: import io.lpdf.PdfSource; import io.lpdf.MergeOptions;
byte[] merged = L.engine().merge(
    List.of(new PdfSource().name("contract-a.pdf").pdf(a), new PdfSource().name("contract-b.pdf").pdf(b)),
    new MergeOptions().doubleSided(true));
```

- **Options:** `allowSigned`, `allowRestricted` and `doubleSided`, each `false` by default (`allow_signed` in Python, `AllowSigned` in .NET, `allowSigned(…)` in Java). The options argument is optional.
- **Pages:** each source page is drawn on a page of the size it has as a viewer shows it: its crop box, turned by its `/Rotate`. Pages of mixed sizes keep their sizes; the paper is left to whoever prints. The merged file's version is the highest among the files'.
- **Annotations:** one that prints is drawn from its stored appearance: its Print flag is set and its Hidden flag is not, and a check box or a radio button draws the state it is in. Links and pop-ups draw nothing, and so does an annotation with no stored appearance, which a viewer may draw from its properties alone. The output holds no annotation, so a link does not work in it.
- **Forms:** a field is drawn from the appearance its file stores, filled or empty. The form itself is gone. A field that has a value and no stored appearance would print blank, so it is an error: `contract-b.pdf: page 2: the form field 'name' has a value but no stored appearance, so it would print blank: open the file in a PDF viewer and save it, which stores the appearance`. So is a field that has a value in a form that asks a viewer to redraw its fields (`/NeedAppearances`), since what the file stored may be out of date: `contract-b.pdf: page 2: the form field 'name' has a value, and the form asks a viewer to redraw its fields (NeedAppearances), so the stored appearance may be out of date and would print wrong: open the file in a PDF viewer and print it to a new PDF, which draws each field as the viewer shows it`.
- **Layers** cross over, each on or off in the merged file as it prints in its file, so a layer a file hides for print is not shown or printed in the merged file.
- **Left behind:** bookmarks, links and named destinations, form fields, the structure of a tagged file, the document's properties and embedded files. The output claims no PDF/A, PDF/UA or PDF/X and is not encrypted, tagged or linearized.
- **`doubleSided`:** one blank page, the size of the document's last page, after each document with an odd number of pages, so the next starts on a front side. None after the last document. The blank page stays empty, with no attribution line.
- **Refused,** each an error that names the file (`PdfSource.name`): a PDF that needs a password to open (`contract-b.pdf: the PDF needs a password to open, and a merge can't open it: remove the password first`); a file whose owner password restricts printing or copying, unless `allowRestricted` (`…the owner restricts printing or copying: set the allow-restricted option to merge it anyway`); a signed file, unless `allowSigned`, which drops its signature (`…the file is signed, and a merge can't keep a signature…`); a form field as above; a file that is not a PDF or can't be read (`notes.txt: the file is not a PDF: it doesn't start with %PDF-`). An empty signature field is no signature. A merge of no files, or of more than 1,000, is an error too, and so is a page whose content is more than 256 MiB once decoded.
- **Which files:** read in files from Microsoft Word 2013, Adobe Acrobat Distiller 23, Adobe LiveCycle Designer ES 9.0 and Designer 6.5, Antenna House PDF Output Library 6.6, iText 7, Skia/PDF (Chrome's print to PDF), macOS Quartz and Lpdf, in PDF 1.3, 1.4, 1.6 and 1.7. Other producers and PDF 2.0 are not promised.
- **Without a license key** each merged page gets the attribution line, once, in its top-right corner, with no link.
- **Errors** are the SDK's render error (`LpdfRenderError` in Node, `EngineException` elsewhere). A source that is not a name and bytes is a `TypeError` in Node and Python, an `InvalidArgumentException` in PHP, an `ArgumentException` in .NET and an `IllegalArgumentException` in Java. It runs under the engine's `timeout` and `maxMemoryMb`, and blocks as `render` does.

## Splitting PDFs for print

`split` on the engine, beside `merge`, takes one existing PDF and returns a PDF for each piece of it: a print run of letters cut into a file for each customer, or the signature page of a contract sent apart. It takes a `PdfSource`, the file's `name` and its `pdf` bytes, as a merge's files are, a page scope for each piece, and an optional `SplitOptions`. `splitEvery` (`split_every` in Python, `SplitEvery` in .NET) takes a number of pages in place of the scopes: a piece for each so many pages, the last one shorter, so `splitEvery(source, 1)` is a file for each page. Both return the pieces in order, as a list.

```typescript
// Node: a promise of a Uint8Array for each piece, on the render worker, as render
import { L } from '@lpdfio/lpdf'
const engine = L.engine()
const [terms, signaturePage] = await engine.split({ name: 'contract.pdf', pdf: contract }, ['1-4', 'last'])
const letters = await engine.splitEvery({ name: 'letters.pdf', pdf: run }, 2, { allowRestricted: true })
```

```csharp
// .NET: PdfSource and SplitOptions are in Lpdf.Engine; each returns an IReadOnlyList<byte[]>
var engine = L.Engine();
var pieces = engine.Split(new PdfSource { Name = "contract.pdf", Pdf = contract }, ["1-4", "last"]);
var letters = engine.SplitEvery(new PdfSource { Name = "letters.pdf", Pdf = run }, 2, new SplitOptions { AllowRestricted = true });
```

```php
// PHP: use Lpdf\Engine\PdfSource; use Lpdf\Engine\SplitOptions; each returns a list of strings
$engine = L::engine();
[$terms, $signaturePage] = $engine->split(new PdfSource(name: 'contract.pdf', pdf: $contract), ['1-4', 'last']);
$letters = $engine->splitEvery(new PdfSource(name: 'letters.pdf', pdf: $run), 2, new SplitOptions(allowRestricted: true));
```

```python
# Python: from lpdf import PdfSource, SplitOptions; each returns a list of bytes
engine = L.engine()
terms, signature_page = engine.split(PdfSource(name="contract.pdf", pdf=contract), ["1-4", "last"])
letters = engine.split_every(PdfSource(name="letters.pdf", pdf=run), 2, SplitOptions(allow_restricted=True))
```

```java
// Java: import io.lpdf.PdfSource; import io.lpdf.SplitOptions; each returns a List<byte[]>
var engine = L.engine();
List<byte[]> pieces = engine.split(new PdfSource().name("contract.pdf").pdf(contract), List.of("1-4", "last"));
List<byte[]> letters = engine.splitEvery(new PdfSource().name("letters.pdf").pdf(run), 2, new SplitOptions().allowRestricted(true));
```

- **Scopes** are written as a stamp's `page` is: `3`, `2-4`, `5-last`, `1,3,5-last`, `first`, `last`, `odd`, `even`, and `each`, which is every page in one piece. A piece holds its scope's pages in the file's order, each once (`3,1,3` gives pages 1 and 3), and pieces may share pages.
- **Options:** `allowSigned` and `allowRestricted`, each `false` by default, as a merge's (`allow_signed` in Python, `AllowSigned` in .NET, `allowSigned(…)` in Java). There is no `doubleSided`. The options argument is optional.
- **A piece** is made as a merge makes its pages: each page drawn as it looked at the size a viewer shows it, annotations that print drawn from their stored appearances, form fields as the file stores them, layers carried over, and the file's version. It holds only the fonts, images and other resources its own pages use, so one page of a long file comes out small. What a merge leaves behind, a split leaves behind too.
- **Refused,** each an error that names the file (`PdfSource.name`), and the piece and its scope when it is about one: a page the file doesn't have (`contract.pdf: piece 2 (4-9): the PDF has no page 9: it has 5 pages`); a scope that names no page (`…piece 2 (even): the scope names no page of the PDF, which has 1 page`) or can't be read (`…piece 2 (two): invalid page scope 'two': 'two' is not a number`), read before the file is; no pieces, or more than 10,000 (`…split makes 10000 pieces at most, and 12000 were given`); a count of pages that is not whole and 1 or more (`…a piece holds a whole number of pages, 1 or more, not 0`); and what a merge refuses, with "split" in the message: a file that needs a password, one whose owner restricts printing or copying unless `allowRestricted`, a signed one unless `allowSigned`, a form field that would print blank, named by its page in the file (`…piece 2 (1-2): page 2: the form field 'name' has a value but no stored appearance…`), or one with a value in a form that asks a viewer to redraw its fields (`NeedAppearances`), and a file that is not a PDF.
- **Without a license key** each page of each piece gets the attribution line, once, in its top-right corner, with no link.
- **Errors** are the SDK's render error, as for a merge. A source that is not a name and bytes is the same argument error as in a merge (`the source: …` in Node and Python), pieces that are not a list a `TypeError` in Node and Python (one string too, in Python), and a null piece an `ArgumentException` in .NET and a `NullPointerException` in Java. It runs under the engine's `timeout` and `maxMemoryMb`, and blocks as `render` does.
