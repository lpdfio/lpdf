# SDKs: install, render, data, the L builder, the license key

How each SDK renders a document, the limits a render runs under, how data reaches an XML template, how the L builder mirrors the XML, and the license key.

## SDK Integration

All SDKs follow the same pattern: create an engine, load assets, build a document tree, render to PDF bytes.

### Node.js

```bash
npm install @lpdfio/lpdf
```

```typescript
import { L, NoAttr } from '@lpdfio/lpdf'

const engine = L.engine()

// load a custom font (optional — built-in core fonts require no loading)
await engine.loadFont('body', await readFile('fonts/Inter-Regular.ttf'))

// build and render
const doc = L.document({ size: 'A4' }, [
    L.section(NoAttr, [
        L.layout({ margin: '48pt' }, [
            L.column({ gap: 'm' }, [
                L.text({ fontSize: 'xl' }, ['Hello, Lpdf']),
            ]),
        ]),
    ]),
])

const pdf: Uint8Array = await engine.render(doc)
```

### .NET

```bash
dotnet add package Lpdfio.Lpdf
```

```csharp
using Lpdf;
using static Lpdf.L;

var engine = L.Engine();

// load a custom font (optional)
engine.LoadFont("body", await File.ReadAllBytesAsync("fonts/Inter-Regular.ttf"));

var doc = L.Document(new() { Size = "A4" }, [
    L.Section(NoAttr, [
        L.Layout(new() { Margin = "48pt" }, [
            L.Column(new() { Gap = "m" }, [
                L.Text(new() { FontSize = "xl" }, ["Hello, Lpdf"]),
            ]),
        ]),
    ]),
]);

byte[] pdf = engine.Render(doc);
```

.NET's `Render` runs on the caller's thread and returns the bytes, as PHP's, Python's and Java's do; JS's returns a promise and renders on a worker thread. To render on another thread: `await Task.Run(() => engine.Render(doc))`.

### PHP

```bash
composer require lpdfio/lpdf
```

PHP 8.2+, with the DOM extension (`ext-dom`; on Debian and Ubuntu the `php-xml` package), which reads the `src` of the files a document carries. The package carries the engine twice, and the SDK picks the runner itself (`runner: 'auto'`, the default):

- **The native library** (`ffi`), through PHP's FFI extension, in PHP's own process: Linux with glibc 2.17 or newer, x86_64 and arm64. The official Docker images leave the extension out (`docker-php-ext-install ffi`, with `libffi-dev`), and a web server (PHP-FPM, Apache's module) needs `ffi.enable=true` in php.ini, since its default `preload` allows FFI on the command line only. musl (Alpine) isn't supported.
- **[`wasmtime`](https://wasmtime.dev)** (`wasm`) on `PATH`, which runs the bundled WASI binary in a process of its own for each render, about 20 ms more: everywhere else (macOS, Windows, Alpine) and where FFI isn't allowed.

`$engine->runner()` says which one renders. `new EngineOptions(runner: 'ffi')` renders with the native library only and throws an `EngineException` that names what stands in the way (`The native library can't render here: …`); `runner: 'wasm'` renders with `wasmtime` only, and keeps the engine in WebAssembly's sandbox, the runner for an app that renders templates, fonts or images its users upload. `libPath` loads the native library from another path. Both make the same PDF; the engine's memory is outside PHP's `memory_limit` either way. Through the native library, a fault the engine can't catch, such as running out of memory before its cap stops it, ends PHP's process: where a render could need more memory than the machine has, keep `maxMemoryMb` below it, or render with `wasm`.

Through `wasmtime`, the first render compiles the engine to native code, and the renders after reuse it from a folder of the SDK's: `lpdf-wasmtime-<uid>` in `sys_get_temp_dir()`, made with mode 0700 where it is missing. This way it renders under PHP-FPM too, where PHP runs as `www-data`, whose home wasmtime can't write. `wasmCacheDir` on `EngineOptions` sets another folder. wasmtime runs what the folder holds without checking it, so the SDK uses a folder only where it is a directory, not a link, that PHP's user owns and group and others can't open, which it tells through PHP's POSIX extension (`ext-posix`): most PHP builds have it, Alpine packages it apart (`php83-posix`), Windows has none, and without it the SDK uses no folder. Only that folder is checked, not those above it, so a `wasmCacheDir` goes inside a folder only PHP's user can write. Where the SDK uses no folder, wasmtime keeps its cache in its own default place, in the user's home or, on Windows, profile, and where it can't create that either, the render throws an `EngineException` that says why and what to do: set `wasmCacheDir`, load the POSIX extension where it is missing, or on Windows let PHP's user write its profile.

```php
use Lpdf\Kit\DocumentAttr;
use Lpdf\Kit\LayoutAttr;
use Lpdf\L;
use Lpdf\Layout\ColumnAttr;
use Lpdf\Layout\TextAttr;
use const Lpdf\NoAttr;

$engine = L::engine();
$engine->loadFont('body', file_get_contents('fonts/Inter-Regular.ttf'));

$doc = L::document(new DocumentAttr(size: 'A4'), [
    L::section(NoAttr, [
        L::layout(new LayoutAttr(margin: '48pt'), [
            L::column(new ColumnAttr(gap: 'm'), [
                L::text(new TextAttr(fontSize: 'xl'), ['Hello, Lpdf']),
            ]),
        ]),
    ]),
]);

$pdf = $engine->render($doc); // string of bytes
```

### Python

```bash
pip install lpdfio-lpdf
```

Python 3.11+, on Linux (x86_64, aarch64; glibc and musl), macOS or Windows. `pip install` is the whole setup: the engine runs inside Python on the [`wasmtime`](https://pypi.org/project/wasmtime/) package, which pip installs with the SDK, and there is no program to put on `PATH`. A render releases the GIL, so renders on threads run in parallel (a thread pool, or `asyncio.to_thread` in async code). The first render of a process compiles the engine, a few hundred milliseconds.

```python
from lpdf import L, NoAttr, DocumentAttr, LayoutAttr, ColumnAttr, TextAttr

engine = L.engine()
engine.load_font('body', open('fonts/Inter-Regular.ttf', 'rb').read())

doc = L.document(DocumentAttr(size='A4'), [
    L.section(NoAttr, [
        L.layout(LayoutAttr(margin='48pt'), [
            L.column(ColumnAttr(gap='m'), [
                L.text(TextAttr(font_size='xl'), ['Hello, Lpdf']),
            ]),
        ]),
    ]),
])

pdf: bytes = engine.render(doc)
```

### Java

`io.lpdf:lpdf` on Maven Central (Gradle: `implementation("io.lpdf:lpdf:<version>")`).

Java 17+. No native code: the engine is compiled to JVM classes inside the jar and runs on [Endive](https://github.com/bytecodealliance/endive), a WebAssembly runtime written in Java and the SDK's one dependency. `render` runs on the caller's thread and returns the bytes. An engine is shared by every thread: each render runs in an instance of the engine of its own, so renders on threads run in parallel. A `src` is read only through `EngineOptions.srcFallback`, as in .NET (*L Builder vs. XML*, Assets).

```java
import io.lpdf.*;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import static io.lpdf.L.NoAttr;

var engine = L.engine();
engine.loadFont("body", Files.readAllBytes(Path.of("fonts/Inter-Regular.ttf")));

var doc = L.document(new DocumentAttr().size("A4"), List.of(
    L.section(NoAttr, List.of(
        L.layout(new LayoutAttr().margin("48pt"), List.of(
            L.column(new ColumnAttr().gap("m"), List.of(
                L.text(new TextAttr().fontSize("xl"), List.of("Hello, Lpdf"))
            ))
        ))
    ))
));

byte[] pdf = engine.render(doc);
```

### Time limit

A render stops after 5 seconds with the SDK's render error, whose message names the limit, `The render timed out after 5 seconds.`: `LpdfRenderError` in JS, `EngineException` in .NET, PHP, Python and Java. A stamp, a merge and a split stop at the same limit, and the message names them: `The split timed out after 5 seconds.` A PDF renders in milliseconds, so a render that runs that long is a document far larger than usual or a fault in the engine. `timeout` on the engine sets another limit in seconds, and `0` sets none. A render stopped at its limit leaves the engine as it was: the next render runs as usual.

```typescript
L.engine({ timeout: 60 })                               // Node.js
initLpdf(wasmUrl, licenseKey, { timeout: 60 })          // browser
```

```csharp
L.Engine(new EngineOptions { Timeout = 60 })            // using Lpdf.Engine;
```

```php
L::engine(new EngineOptions(timeout: 60))               // use Lpdf\Engine\EngineOptions;
```

```python
L.engine(EngineOptions(timeout=60))                     # from lpdf import EngineOptions
```

```java
L.engine(new EngineOptions().timeout(60))               // import io.lpdf.EngineOptions;
```

- **JS** renders on one worker kept warm, one render at a time: `worker_threads` in Node, a Web Worker in the browser. At the limit the worker is stopped and the next render starts a new one. A Node script that renders ends by itself. The browser's worker starts from a `blob:` URL and the engine is compiled on the page, so a page with a Content-Security-Policy must allow `blob:` in `worker-src` and `'wasm-unsafe-eval'` in its `script-src` (or `default-src` where it sets no `script-src`). `initLpdf`'s first argument is the URL the site serves `lpdf_bg.wasm` from; left out, it fetches `dist/wasm/lpdf_bg.wasm` beside the package's `dist/browser.js`.
- **.NET, Python and Java** stop the render inside the process; renders on other threads go on. Java interrupts the thread the render runs on. **PHP** stops the `wasmtime` process, and through the native library the engine stops the render itself.

### Memory limit

A render may allocate 1024 MB, thousands of pages of text and tables. One that needs more stops with the SDK's render error, which names the cap: `the render needs more memory than its cap of 1024 MB: raise the cap in the engine's options, or render the document in smaller parts`. What the render allocates counts, the data it binds included, and in .NET, PHP, Python and Java the fonts, images and files sent with the render too; in JS what is loaded on the engine before the render doesn't. There is no limit on the size of the XML or of a tree built with `L`. `maxMemoryMb` on the engine sets another cap, a whole number of megabytes from 1 to 4096 (32-bit WebAssembly addresses no more), and anything else is refused when the engine is made: `RangeError` in JS, `ArgumentOutOfRangeException` in .NET, `InvalidArgumentException` in PHP, `ValueError` in Python, `IllegalArgumentException` in Java (when the option is set). A stamp, a merge and a split have the same cap, and their error names them: `contract.pdf: the split needs more memory than its cap of 1024 MB: raise the cap in the engine's options, or split fewer pages at a time`. A render stopped at its cap leaves the engine as it was. In Java the engine's memory is part of the JVM's heap: a render that fills the heap before it reaches the cap stops with an `EngineException` that says to give the JVM more heap (`-Xmx`) or set a lower cap.

```typescript
L.engine({ maxMemoryMb: 2048 })                         // Node.js
initLpdf(wasmUrl, licenseKey, { maxMemoryMb: 2048 })    // browser
```

```csharp
L.Engine(new EngineOptions { MaxMemoryMb = 2048 })      // using Lpdf.Engine;
```

```php
L::engine(new EngineOptions(maxMemoryMb: 2048))         // use Lpdf\Engine\EngineOptions;
```

```python
L.engine(EngineOptions(max_memory_mb=2048))             # from lpdf import EngineOptions
```

```java
L.engine(new EngineOptions().maxMemoryMb(2048))         // import io.lpdf.EngineOptions;
```

A crash of the engine, a fault in it or memory that runs out before the cap stops the render, fails the render with the same message in every SDK: `The engine crashed during the render. This is a bug in Lpdf, or the render ran out of memory before its cap stopped it: please report it with the document at https://github.com/lpdfio/lpdf/issues.` A stamp, a merge and a split that crash name themselves and ask for their PDFs: `The engine crashed during the split. This is a bug in Lpdf, or the split ran out of memory before its cap stopped it: please report it with the PDF at https://github.com/lpdfio/lpdf/issues.` The engine's own error is the `cause` in JS and Java, the `InnerException` in .NET, the previous exception in PHP and the cause the exception is raised from in Python. The next render runs on a fresh engine.

### Nesting depth

A document nests 100 levels at most: the elements that enclose one another on one path from `<lpdf>`, `<lpdf>` included; siblings don't add up. A list in a list costs two levels, its `<list>` and its `<li>`, so lists nest about 47 deep. A deeper document fails with an error that names the element and its line, `<text> at line 1, col 814 is nested 101 levels deep, past the limit of 100: a document nests 100 levels at most, <lpdf> included`, or in a tree the type of the node, `the node 'text' is nested 101 levels deep, …`. A tree built with `L` counts as its XML does. A `<markdown>` is level 4, as a `<layout>` is, and its quotes and list items count as the elements they are written as: a quote is 3 levels (a table, a row and a cell) and a list item 2, so Markdown holds 31 quotes or 47 list items in one another at most, and fewer of each in a mix ([Markdown](markdown.md#markdown)).

A container narrower than 2.5 mm (about 7.1pt), or with a `height` set lower, holds no other container. It draws its own box with its background and border, its texts, images, shapes and other single elements, and its empty boxes such as a swatch or a rule. It leaves out any `<column>`, `<row>`, `<grid>`, `<frame>`, `<link>` or table part in it that holds something. A line of 6pt text doesn't fit in it anyway. The limit ends grids nested in grid cells, which halve in width at each level.

## Data Binding with SDKs

Render an XML string and pass a JSON-serializable dict/object as the `data` of the render options:

```typescript
// Node
const pdf = await engine.render(xml, { data: { invoice: { number: 'INV-001' }, items: [...] } })
```

```csharp
// .NET
using Lpdf.Engine; // RenderOptions

var data = new { invoice = new { number = "INV-001" }, items = new[] { ... } };
var pdf = engine.Render(xml, new RenderOptions { Data = data });
```

```java
// Java: maps, lists and records; data that is JSON text already goes in dataJson(…) as it is
import io.lpdf.RenderOptions;

byte[] pdf = engine.render(xml, new RenderOptions().data(Map.of("invoice", Map.of("number", "INV-001"), "items", List.of(...))));
```

The `lpdf` command-line tool takes the data as a JSON file, with `--data`:

```bash
lpdf convert --input invoice.xml --data invoice.json --output invoice.pdf
```

A file that is not JSON is an error that names it and the line and column. `--data` goes with one document, never with a folder as `--input`. With a `.md` file it holds an object whose fields go beside those of the front matter and win over them, but never over the text (see [Markdown](markdown.md#markdown)).

A path may start with a prefix, `invoice:seller.name`, which reads data bound under that prefix beside the caller's: `LCrossIndustryInvoice.generatePdf` binds an invoice's values so (see [Factur-X / ZUGFeRD from the invoice XML](invoices.md#factur-x--zugferd-from-the-invoice-xml)). A prefix with nothing bound under it leaves the element as the document wrote it, with its own text.

The `data-` attributes (`data-value`, `data-source`, `data-if`, `data-if-not`, `data-href`, `data-name`, `data-color`, `data-background`, `data-fill` and `data-label`) belong to XML templates. The builder API has no such attributes, and a document built with it takes no data: it is code, so bind the values in code.

## L Builder vs. XML

The L builder API mirrors the XML structure exactly. Every element is a builder (`L.column`, `L.text`, `L.rect`, …) that takes the element's attributes first and its content second, and every attribute is a property of an attribute class (`ColumnAttr`, `TextAttr`, `RectAttr`, …) with the **schema's name**, written in the language's case: `font-size` in XML is `fontSize` in Node.js, PHP and Java, `font_size` in Python and `FontSize` in .NET. There are no aliases and no renamed attributes: if the schema calls it `align`, every SDK calls it `align`. Use whichever form fits the project.

- **Types**: each attribute has the schema's type. A boolean is a boolean and a number a number: `bold: true`, a grid's `cols: 3`, `opacity: 0.5` in Node.js and PHP, `bold=True`, `cols=3` in Python, `Bold = true`, `Cols = 3` in .NET, `bold(true)`, `cols(3)` in Java. A table's `cols`, its column widths, stays a string (`cols: '2fr 1fr'`). `line-height` takes a token name as a string or a factor as a number, `lineHeight: 'm'` or `lineHeight: 1.5` (`str | float` in Python, `string|float` in PHP, a `LineHeight` struct in .NET that converts from either, two setters in Java, `lineHeight("m")` and `lineHeight(1.5)`). Everything else is a string, lengths included (`fontSize: '12pt'`), and a word of a closed enumeration is a string with a constant for it (*Constants*). TypeScript, C# and Java refuse a wrong type when they compile, PHP when the object is made (a scalar of another type only in a file with `declare(strict_types=1)`), and the engine when it renders for Python and plain JavaScript: `cols: '3'` is an error there, `grid: cols must be a whole number from 1 to 12, not "3"`, as is an attribute the element doesn't have. A whole number written as a float, `cols=6 / 2` in Python, counts as the whole number.
- **Required attributes** are required by the attribute class: `href` on `link`, `type` and `name` on `field`, `width` and `height` on `rect`, `name` on a font or image.
- **Attributes by name** in Python and PHP. In Python an attribute class takes its attributes as keyword arguments, `TextAttr(font_size='xl')`, and raises a `TypeError` for positional ones, so an attribute added in a later version never changes what a call sets. So do `SectionAttr`, the `Document…` classes, `RenderOptions` and `EngineOptions`. In PHP it takes named arguments, `new TextAttr(fontSize: 'xl')`. A positional call isn't supported, though PHP doesn't stop it: the parameters follow the schema's order, so an attribute added in a later version can move them. In Java each attribute is a setter of its name that returns the object, `new TextAttr().fontSize("xl")`, so the calls chain, and `NoAttr` (`import static io.lpdf.L.NoAttr`) stands for no attributes.
- **Layers** are builders over attribute classes too, and go in a section's content beside the layout: `L.layer(LayerAttr, content)` holds `L.rect(RectAttr)`, `L.circle`, `L.ellipse`, `L.line`, `L.path`, `L.textAt(TextAtAttr, content)`, `L.imgAt(ImgAtAttr)` and `L.barcodeAt(BarcodeAtAttr)`. Every element but a line and a path is placed by `x` and `y`, its box's top-left corner, and `anchor` places any of them against the page.
- **Margin**: `margin` is an attribute of the layout, `LayoutAttr` (`L.layout({ margin: '48pt' }, …)` in Node.js). The document and section attributes have none.
- **Constants** for the schema's closed enumerations, one for each, named as
  the schema names its type, in every SDK: `Align`, `Anchor`, `BarcodeType`,
  `BoxAlign`, `BoxJustify`, `BuiltinFont`, `CaptureMode`, `CellVAlign`,
  `ChartDirection`, `ChartLegend`, `ChartType`,
  `Cipher`, `ColumnFill`, `DividerDirection`, `FieldType`,
  `FileRelationship`, `FillRule`, `FootnoteCounter`, `GradientType`, `Grow`,
  `LineCap`, `ListBullet`, `ListFormat`, `ListType`, `Ocg`, `Orientation`,
  `PageScope`, `PageSize`, `Paginate`, `Pdf417EcLevel`, `PdfALevel`,
  `PdfUaPart`, `PdfXVersion`, `Permission`, `Pin`, `QrEcLevel`, `RowKeep`,
  `RulingOrigin`, `SectionType`, `ShapeType`, `StampScale`, `TextAlign` and
  `TextRole`. A member is the word in the language's case:
  `Orientation.Landscape` in Node.js and .NET, `Orientation::Landscape` in
  PHP, `Orientation.LANDSCAPE` in Python and Java, and `Paginate.KeepNext`
  is `keep-next`. A word that starts with a digit takes the last word of its
  constant's name in front: `PdfALevel.Level2a` (`LEVEL_2A` in Python and
  Java), `PdfUaPart.Part1`, `PdfXVersion.Version4`, `Pdf417EcLevel.Level0`.
  `PageSize` names `A0`, `A1`, `A2`, `A3`, `A4`, `A5`, `A6`, `B4`, `B5`,
  `Letter`, `Legal` and `Tabloid`, and a custom size, `100pt 200pt`, stays a
  string, as a range of `PageScope` (`2-4`) the slots `xs` to `xxl` and the
  keywords `fill` and `full` of a width and a height do. `ec` of a barcode
  takes `QrEcLevel` for a `qr` and `Pdf417EcLevel` for a `pdf417`; a stamp's
  `anchor`, `align`, `justify` and `scale` take `Anchor`, `Align` and
  `StampScale`. A constant is its word, a string. In TypeScript an attribute
  that takes one word of a constant has the constant's type, so
  `orientation: 'landscpe'` doesn't compile and `'landscape'` and
  `Orientation.Landscape` both do (a `size` is a named size or a width and a
  height with their units, `'210mm 297mm'`, and TypeScript checks only that
  form, so `'210mm'` doesn't compile, while the numbers, 3pt at least, are
  checked when the document renders; `page`, which takes a range, and
  `allow`, which takes several words, are strings; a `string` variable needs
  a cast). In the other SDKs a word that is none of the values is refused
  when the document renders, with an error that names the words it takes, as
  in XML. `lpdf codegen` and the docs' code tabs write the constants.
- **Bookmarks**: `L.bookmark(BookmarkAttr)` takes no content. It goes among the layout elements, or first in a section's content to mark the section's first page. The section attributes have `type` (`SectionType.Toc`) and `tocIndentStep`, but the builders have no `data-source`, so a table of contents they build cannot list its entries: write it in XML and pass that to `render` (see [Table of Contents](navigation.md#table-of-contents)).
- **Assets**: the fonts and images a document uses are declared in `assets` of the document attributes, as a `DocumentAssets` with lists of `FontAttr` and `ImageAttr` carrying the element's `name`, `core`, `ref` and `src`. An `img` must name a declared image, and text sets `font` to a declared font's name. The document's `font` is the default for all of its text, in a document built with `L` as in its XML. A file given as `src` is read by the Node.js, Python and PHP SDKs; .NET reads it through `EngineOptions.SrcFallback`, and Java through `EngineOptions.srcFallback` (`new EngineOptions().srcFallback(src -> Files.readAllBytes(Path.of(src)))`). Bytes loaded with `loadFont` and `loadImage` are used by name.
- **Tokens**: `tokens` of the document attributes takes the colours, scales (a `height` row among them) and gradients of the `<tokens>` element, and `aliases`, a map from a name to a slot (`{ caption: 'xs' }` in Node.js). `gradients` maps a name to a gradient with `type`, `from`, `to`, `angle` (a number) and `stops`, each stop an `offset` and a `color`: `GradientToken` and `GradientStop` objects in Node.js (`{ type: 'linear', from: '#f00', to: 'primary', angle: 90 }`), the `Gradient` and `GradientStop` typed dictionaries in Python, and `Gradient` and `GradientStop` classes in PHP (`'fade' => new Gradient(type: 'linear', from: '#f00', to: 'primary', angle: 90)`) and .NET (`["fade"] = new Gradient { Type = "linear", From = "#f00", To = "primary", Angle = 90 }`), and in Java `Gradient` and `GradientStop` with setters (`Map.of("fade", new Gradient().type("linear").from("#f00").to("primary").angle(90))`). `rulings` maps a name to a ruling with `origin`, `edges`, `ocg` and `lines`, a list of sets of lines: `RulingToken` and `RulingLines` objects in Node.js, whose lines take camel case as an element's attributes do (`{ origin: 'margin', lines: [{ step: '5mm' }, { countX: 12, stepY: '25mm' }] }`), the `Ruling` and `RulingLines` typed dictionaries in Python, whose lines take the schema's names (`{"lines": [{"step-y": "8mm"}]}`), and `Ruling` and `RulingLines` classes in PHP (`'graph' => new Ruling(lines: [new RulingLines(step: '5mm')], origin: 'margin')`, `lines` first) and .NET (`["graph"] = new Ruling { Origin = "margin", Lines = [new RulingLines { Step = "5mm" }] }`), and in Java `Ruling` and `RulingLines` with setters (`Map.of("graph", new Ruling().origin("margin").lines(List.of(new RulingLines().step("5mm"))))`). A section names one with `ruling` in its attributes. The `lineHeight` row takes numbers, all six slots: `{ xs: 1, s: 1.1, m: 1.2, l: 1.4, xl: 1.6, xxl: 2 }`. A name used as `gradient:name` in an attribute must be in it.
- **Bold**: `bold="true"` on `text` and `span` (`bold: true` in code) selects the bold face of a built-in font.
- **Footnotes and shapes**: `L.fn(NoAttr, nodes)` is a footnote, among the strings and spans of a layout text: `L.text(NoAttr, ["Total", L.fn(NoAttr, ["The note."])])` (`L.Fn` in .NET, `L::fn(null, …)` in PHP). `footnoteCounter` on the document and section attributes takes the `FootnoteCounter` constants. `L.shape(ShapeAttr)` is the layout's shape, with the `type`, `width`, `height`, `r`, `radius`, `fill` and `stroke` attributes of the element. A layer's shapes are `L.rect`, `L.circle` and `L.ellipse`.
- **Code**: `L.code(CodeAttr, nodes)` is a code box and `L.codeSpan(CodeSpanAttr, nodes)` a run of code in a text (`L.Code` and `L.CodeSpan` in .NET, `L::code` and `L::codeSpan` in PHP, `L.code` and `L.code_span` in Python, `L.code` and `L.codeSpan` in Java). The strings of a `code` are kept as they are: write `\n` where a line ends and `\t` for a tab, and give a `L.span` for a colored stretch: `L.code({ tabSize: 2 }, ['fn a() {\n\tb(', L.span({ color: '#c0392b' }, ['x']), ');\n}\n'])`. A code built with `L` and the XML written from it render the same PDF.
- **Lists**: `L.list(ListAttr, nodes)` holds `L.li(LiAttr, nodes)` items (`L.List` and `L.Li` in .NET, `L::list` and `L::li` in PHP, `L.list` and `L.li` in Python and Java). An item holds what a layout holds, and a list in an item nests: `L.list({ type: 'number', format: 'lower-alpha', suffix: ')' }, [L.li(NoAttr, [L.text(NoAttr, ['One'])]), L.li(NoAttr, [L.text(NoAttr, ['Two']), L.list({ bullet: 'dash' }, [L.li(NoAttr, [L.text(NoAttr, ['Nested'])])])])])`. A list built with `L` and the XML written from it render the same PDF.
- **Markdown**: `L.markdown(MarkdownAttr, [LMarkdown.styles(MarkdownStylesAttr, rules), LMarkdown.content(NoAttr, [text])])` goes in a section in place of `L.layout`, and a rule is `LMarkdown.h1(MarkdownH1Attr)` to `LMarkdown.td(MarkdownTdAttr)`, `LMarkdown.hr(MarkdownHrAttr)` for a thematic break among them, with `Markdown` and the rule's name in the attribute class (`MarkdownPAttr` for `p`, `MarkdownAAttr` for `a`). In .NET they are `L.Markdown` and `LMarkdown.H1`, in PHP `L::markdown` and `LMarkdown::h1`, in Python `L.markdown` and `LMarkdown.h1`, where the rule for struck-through text is `LMarkdown.del_` since `del` is a keyword, and in Java `L.markdown` and `LMarkdown.h1`, with `LMarkdown.del`, as `del` is no keyword there. The text is a string you pass in: a builder takes no data. `L.markdown({ margin: '54pt', gap: 'm' }, [LMarkdown.styles(NoAttr, [LMarkdown.h1({ color: 'primary' }), LMarkdown.quote({ barColor: 'primary' })]), LMarkdown.content(NoAttr, ['# Release notes\n\nVersion 2 adds *Markdown*.\n\n> A quote\n'])])`. A markdown built with `L` and the XML written from it render the same PDF. `LMarkdown.styles({ src: 'styles.xml' }, [])` names a file of rules, which the engine reads as it reads a font's `src`, or hand it over with `loadMarkdownStyles`.
- **Charts**: `L.chart(ChartAttr, parts)` holds `LChart.series(ChartSeriesAttr)`, then `LChart.category(ChartCategoryAttr, values)`, each with an `LChart.value(NoAttr, [number])` for each series (`L.Chart` and `LChart.Series`, `LChart.Category`, `LChart.Value` in .NET, `L::chart` and `LChart::series` in PHP, `L.chart` and `LChart.series` in Python and Java). A value takes a number as well as a string, and the SDK writes the number in full, with no culture and no exponent: `0.25` stays `0.25` on a machine set to German in .NET, and `1e21` is `1000000000000000000000` in every SDK, a whole float without its `.0`. A string is taken as written, so `'0.250'` keeps its three decimals for a value label. `LChart.value(NoAttr, [])` is no value. A builder takes no data, so code writes the categories from its own list: `L.chart({ type: ChartType.Bar, height: '160pt', prefix: '$' }, months.map(m => LChart.category({ label: m.name }, [LChart.value(NoAttr, [m.revenue])])))`. The kinds are `ChartType.Bar`, `Line`, `Area`, `Pie`, `Donut` and `Sparkline` (`ChartType::Line` in PHP, `ChartType.LINE` in Python and Java), `strokeWidth` sets the width of the lines (`StrokeWidth` in .NET, `stroke_width` in Python), and `hole` and `holeText` a donut's hole and its text (`HoleText` in .NET, `hole_text` in Python). In .NET `LChart.Value(NoAttr, [41200])` takes a `ChartValue`, which converts from an `int`, a `long`, a `double`, a `decimal` and a `string`; in Java `LChart.value(NoAttr, List.of(41200))` takes any `Number` or a `String`, and `LChart.value(NoAttr)` is no value. A chart built with `L` and the XML written from it render the same PDF.
- **Text and spans**: the strings and spans of a text are joined as XML joins a text node and its `<span>` children, with a space only where a string has one. `L.text(NoAttr, ["Total: ", L.span({ bold: true }, ["5"])])` reads "Total: 5", and `["Total:", L.span(…)]` reads "Total:5". A text built with `L` and the XML written from it render the same PDF.

`lpdf codegen --input <file>.xml --target js|dotnet|php|python|java` writes the L builder code of an XML file, and the VS Code extension does the same from the command palette. Whole documents come out with their assets and tokens as document attributes.

## License Key

Production use needs a key, free under the Community license, except personal use; outside production, such as development, testing and evaluation, a key is optional. A library or framework built on Lpdf ships no key: each developer who builds with it sets their own. Set it on the engine after creating it, with `setLicenseKey` (in Node.js, PHP and Java; `set_license_key` in Python, `SetLicenseKey` in .NET). It is not a constructor argument, and the SDKs do not read an environment variable, so read your own and pass it in:

```typescript
const engine = L.engine()
if (process.env.LPDF_LICENSE) engine.setLicenseKey(process.env.LPDF_LICENSE)
```

Without a working key every page carries a small attribution line in its top-right corner: the Lpdf mark and the name "Lpdf", one link to lpdf.io. The `lpdf` command reads the key from the `LPDF_LICENSE` environment variable, which the developer sets. Never write a key into a command, a file or code.

A Community key works until its date, by the machine's clock. A Professional or Enterprise key works on every version of Lpdf released by the end of the paid term it was issued in, whatever the date, so a deployment keeps working after the term; a version released after it needs a renewed license and a new key. `checkLicenseKey()` (`check_license_key` in Python, `CheckLicenseKey` in .NET) says what the engine makes of a key: its `status`, such as `licensed`, `expired` for a Community key past its date, or `released_after_term` for a paid key on a version released after its term, and once the key verifies, its `tier`, `license`, and `expires` for a Community key or `covers` for a paid one, the end of its term. `lpdf license` prints the same.
