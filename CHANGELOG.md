# Changelog

## v0.40.0 — 2026-12-06
### Splitting PDFs
- `split` cuts an existing PDF into pieces, a PDF for each page scope given: `engine.split({ name: 'letters.pdf', pdf }, ['1', '2-4', '5-last'])`. A scope is written as a stamp's `page` is: a page, a range, a list such as `1,3-5`, `first`, `last`, `odd`, `even` or `each`. A piece holds the pages its scope names, each once, in the file's order, and pieces may share pages or leave pages out
- `splitEvery` makes a piece of each so many pages, the last one shorter when they don't divide: `splitEvery(source, 1)` is a file for each page. It is `split_every` in Python, and `Split` and `SplitEvery` in .NET
- Each piece is made as a merge makes its pages and carries only what its pages use, so one page of a long file comes out small
- A split refuses what a merge refuses: a file that needs a password to open, one whose owner restricts printing or copying unless `allowRestricted`, and a signed one unless `allowSigned`, both in `SplitOptions` (`allow_restricted` and `allow_signed` in Python, `AllowRestricted` and `AllowSigned` in .NET)
- Every error names the file, and the piece and its scope when it is about one: `contract.pdf: piece 2 (4-9): the PDF has no page 9: it has 5 pages`. A split makes 10,000 pieces at most, and past that is an error that names the limit
- A split runs under the engine's timeout and memory cap, as a render, a stamp and a merge do

### SDKs
- **Breaking:** `PdfSource` replaces `MergeSource` in every SDK, so `merge` and `split` take their files in one type. Its fields are the same
- **Breaking:** in Python and PHP, an `EngineException` holds the engine's message alone, as in the other SDKs. Every message had `lpdf render error: ` before it
- **Breaking:** PHP: `EngineException::CRASHED` is gone, since the crash message now names the work. `EngineException::crashed()` builds it
- A stamp, a merge or a split past the timeout names its work, `The split timed out after 5 seconds.`, where all three said `The render timed out`. One that crashes the engine names its work too, and asks for the PDFs in the report
- A stamp, a merge or a split past the memory cap names its work and says what to do: `the split needs more memory than its cap of 1024 MB: raise the cap in the engine's options, or split fewer pages at a time`. All three said the render needed more memory

### License
- Lpdf is now under the [Lpdf License of 2026-12-05](https://lpdf.io/license/2026-12-05/). A license covers an organization and every product it builds, in place of each production system

## v0.39.0 — 2026-12-03
### Charts
- A `<chart>` element draws a chart from numbers, written like a table: each `<series>` is a column, each `<category>` a row and each `<value>` a cell. A chart of one series needs no `<series>`. It takes room in the flow as an image does, never splits across pages, and in a tagged document is a figure with its `alt`
- Six kinds, set with `type`: `bar`, vertical or horizontal (`direction`), side by side or `stacked`; `line`; `area`, stacked too; `sparkline`, a small line with no axis for a table cell; `pie`; and `donut`
- The axis of bars and areas starts at zero, and a line's fits its values. It runs in about five round steps, and `min` and `max` widen it. `prefix`, `suffix`, `decimals`, `thousands-mark` and `decimal-mark` write the numbers, and `value-labels` writes each value on the chart
- A missing value, an empty `<value/>` or `null` in the data, breaks a line, counts as zero in a stacked area, and draws no slice in a pie
- A pie's or a donut's legend gives each slice's share as a percent, `Rent 22%`. `hole` sets a donut's hole, from `0.1` to `0.9` of its size, and `hole-text` writes a text in it, such as a total
- The series take a palette of eight colors, or their own `color`. A slice of a pie or a donut, and a bar of a bar chart of one series, take their category's `color`
- `legend` puts the legend at the right, under or above the chart, or drops it. `gap`, `bar-gap`, `category-gap` and `stroke-width` set the spacing and the width of the lines. A category label too wide for its room wraps onto three lines, then ends in an ellipsis, and under a line or an area the labels skip to every 2nd, 3rd or 5th when they don't all fit
- Data binding: `data-source` repeats categories, series and values, the new `data-label` sets a label from the data, `data-color` a color, and `data-hole-text` a donut's text
- A chart holds 10,000 categories and 100 series, counted after the data is bound, and a value is 10^15 at most either side of zero. Past either is an error that names the limit
- An attribute its kind doesn't use is an error that names the attribute and the kind: `prefix is for a bar, a line or an area chart, and this is a donut chart`. So is a value that is not a plain number, a category with the wrong count of values, and a negative value in a stacked chart, a pie or a donut
- Every SDK builds a chart in code with `L.chart`, `LChart.series`, `LChart.category` and `LChart.value`, and has the constants `ChartType`, `ChartDirection` and `ChartLegend`. Generate Code writes them

### Forms
- **Breaking:** a radio button needs a `group` and a `value`, and without either it is an error that names it: `the radio button 'x' has no group: give the buttons of one choice the same group, such as group="plan"`. A radio button with no group was never written to the file, and buttons with no value turned on together
- **Breaking:** `background` and `border` on a radio button are errors, since a radio button draws a circle. `label` is an error on any field but a push button, the only one that shows it
- **Breaking:** `value="Off"` on a checkbox or a radio button is an error: a PDF keeps `Off` for the state that isn't checked
- **Breaking:** under PDF/UA, a form field in a header or a footer is refused, as one in the flow is
- A form field is set in the font of the document or of the box around it, where it was always Helvetica. A text field a user can type in embeds its font whole, so a viewer can draw any character typed into it. The other kinds embed a subset
- A form can be PDF/A: text fields, dropdowns, checkboxes and radio buttons are carried when they are set in an embedded font. A field in a built-in font, a value with a character its font has no glyph for, and a push button are refused under PDF/A
- A text field's value and a dropdown's chosen value are drawn in the field, so Chrome's PDF viewer shows them without a click
- A push button with `action-url` posts the form to that URL as a web form (`application/x-www-form-urlencoded`). The URL was written where a viewer didn't look for it, so the button sent nothing
- A checked checkbox posts its `value`, or `Yes` without one
- `required` or `readonly` on any radio button of a group makes the group required or read-only
- A push button draws its `border`

### Validation
- **Breaking:** a data attribute an element doesn't take is an error that names it and lists those it takes: `unknown attribute 'data-vlaue' — expected data-color, data-value, data-source, data-if, data-if-not`. A misspelt one was read as if it were not written. `data-value` is taken by the elements that show a value: `text`, `code`, `barcode`, a chart's `value`, `markdown-content`, `text-at`, `barcode-at` and `field`
- **Breaking:** the attributes and values that did nothing are gone from the schema, so they are errors as any unknown attribute is: `pin="left"` and `pin="right"` on a region and its `w`, `title` on a section, `font`, `font-size`, `gap` and `debug` on an `<img>`, and `debug` on a `<divider>` and a `<field>`. The SDKs' attribute classes and constants lose them too

### Text and layout
- **Breaking:** an element inside a `<text>` other than `<span>`, `<code-span>` and `<fn>` is an error that names it, where it was dropped with its words: `<text>Hello <b>world</b></text>` printed "Hello". A `<span>` and a `<code-span>` hold words only, and a footnote holds words and spans. A document built in code gets the same errors, and `toXml` refuses what the render refuses
- A no-break space (U+00A0, `&nbsp;`) and a narrow no-break space (U+202F) keep the words on either side on one line, in the XML, in the data and in Markdown, so an amount formatted for French, `1 234,50 €`, no longer splits in a narrow table cell. A font with no glyph for one draws its space
- `align="stretch"` on a row stretches each child to the height of the tallest in its line, so boxes side by side share one bottom edge. It was accepted and placed the children as `start` does
- The error for an image format Lpdf doesn't read names SVG among the formats to use

### Layers
- **Breaking:** a layer's `path` reads its data as SVG writes it: the compact form a design tool exports, `M10 20L30 40`, and `S` and `T` beside `M`, `L`, `H`, `V`, `C`, `Q` and `Z`, absolute and relative. Data it can't read is an error that names where it stops, where it drew nothing or skipped the command. An arc (`A`) and a number with a unit are errors that name them
- **Breaking:** a layer's `transform` is `translate`, `scale`, `rotate` or `matrix` with plain numbers. Any other form, such as a number with a unit or `skewX`, is an error, where it was dropped
- **Breaking:** each number that places, sizes or draws something in a layer is 1,000,000pt at most either side of zero. Past it is an error that names the element and the number, where a number near a float's limit wrote `inf` or `NaN` into the page
- `stroke-dash` takes lengths, `"4pt 2pt"` or `"2mm 1mm"`, beside plain numbers of points, on a layer's shapes and on a `<shape>`. `"4pt 2pt"` drew a solid line. A part that is not a length, a negative part and a pattern of zeros are errors
- A layer's rotation and a gradient's angle give the same PDF in every SDK. At some angles the native engine and the WebAssembly one wrote a different last digit

### Document language
- **Breaking:** a `lang` that is not a language tag, such as `en_US`, is an error in every file, where only a tagged one checked it
- `lang` on `<meta>` is written into every PDF, where it reached a tagged one only (PDF/UA, or PDF/A at level a). A viewer's read-aloud voice and a screen reader take the language from it

### Stamping
- **Breaking:** `stamp` refuses a signed PDF, as `merge` does, since Acrobat shows a signature as invalid once a stamp has changed a page after signing. `StampOptions` with `allowSigned` (`allow_signed` in Python, `AllowSigned` in .NET) stamps it anyway: `engine.stamp(pdf, stamps, { allowSigned: true })`. A signature field with no signature in it stamps as before
- A stamp keeps the transparent color of a gray or RGB PNG, as a render does, where it drew the image opaque in a box of that color

### SDKs
- **Breaking:** in Python and PHP, the second parameter of `L.document` (`L::document`) is `nodes`, as in the other SDKs, where it was `sections`. A call that names it needs the new name
- **Breaking:** in Python, `EngineOptions` refuses a `timeout` that isn't a whole number of seconds from 0 with a `ValueError`. A negative one was taken as no limit, and `1.5` failed at the render
- `L.layout()` (`L::layout()`) takes no arguments in Python and PHP, as `L.section()` does
- PHP: `L::toXml` takes `EngineOptions`, so it writes the XML through the runner the host has set
- JavaScript: `@lpdfio/lpdf/browser` ships its TypeScript declarations, which the package named and didn't have
- JavaScript: `initLpdf()` with no URL loads the engine the package ships, where it failed with a 404, and TypeScript takes the call
- JavaScript: `LicenseCheck` and `LicenseStatus` are exported from the Node entry as well as the browser one
- .NET: the data of a render nests 126 levels deep, as in the other SDKs, where it stopped at 63. Deeper data, or data that holds itself, is an `ArgumentException` that names the limit
- The doc comments of `loadImage` name SVG among the formats it takes

### Documentation
- `FEATURES.md` was read against the engine again. It lists charts, which element takes which data attribute, what a text holds, every render limit, what each SDK needs to run and the stamp's options, and corrects lines that said more than the engine does, such as text in Symbol and ZapfDingbats, which isn't supported. It no longer says a stamp keeps a digital signature valid: stamp first, then sign
- The README names charts, stamping and merging, the browser entry of the JavaScript SDK, and what PHP needs beside PHP 8.2

### VS Code extension
- Hover, autocomplete and validation take the chart and its parts from the schema, and the hover of a chart's `<series>`, `<category>` and `<value>` shows their attributes
- The hover's Data binding line gathers `data-value`, `data-source`, `data-if` and `data-if-not` on every element

## v0.38.0 — 2026-11-25
### Page sizes
- **Breaking:** a named page size is written as its paper is named: `A0` to `A6`, `B4`, `B5`, `Letter`, `Legal` and `Tabloid`, on a document and on a section. A name in lowercase, `size="a4"`, is an error now, which lists the names: `invalid page size: 'a4': expected A0, A1, A2, A3, A4, A5, A6, B4, B5, Letter, Legal, Tabloid or a width and a height, like '210mm 297mm'`. It is the same on the XML path and for a document built in code, and in TypeScript `size: 'a4'` no longer compiles. A width and a height are written as before, and a document with no `size` is A4
- The `PageSize` constants of the SDKs hold the new names, so code that writes `size: PageSize.A4` needs no change

### Documentation
- `FEATURES.md` gives the page sizes as they are written now. It also says what TypeScript checks of a custom `size`: it compiles when it is two numbers, each with `pt`, `mm` or `in`, so `'210mm'` and `'21cm 29.7cm'` don't, and the engine checks the numbers when the document renders, so a page under 3pt wide or high is an error then
- The Lpdf README is titled "Lpdf: PDF as code". It and the README of each SDK open with one line, "Render PDF documents from XML or from code", and name data binding, PDF/A, PDF/UA, PDF/X and Factur-X / ZUGFeRD. The package descriptions on npm, NuGet, Packagist, PyPI and Maven Central say the same

### VS Code extension
- The extension is named "Lpdf: PDF Viewer & Markdown to PDF" on the VS Code Marketplace and Open VSX, and described as "PDF viewer, Markdown to PDF, PDF diff and XML editor with live PDF preview". Its README opens the same way
- The templates write `size="A4"` and `size="Letter"`, and hover, autocomplete and validation take the new names from the schema

## v0.37.0 — 2026-11-21
### Validation
- **Breaking:** a wrong value of an enumerated attribute is an error that names the values it takes, where the engine fell back to a default with no error: `orientation="landscpe"` gave a portrait page and `<text align="cetner">` a left-aligned one. It now stops on `align` of a `text`, a `text-at` and the Markdown rules (`left`, `center`, `right`, `justify`), `orientation` of a document and of a section (`portrait`, `landscape`), `direction` of a divider, `line-cap` of a line and a path, `fill-rule` of a path, and `core` of a font, which takes one of the 14 built-in fonts. It is the same on the XML path and for a document built in code
- **Breaking:** `valign` of a `td` takes `top`, `middle` and `bottom`. `center`, `start`, `end` and `between`, the values of `justify`, were read before and are an error now. An explicit `align="stretch"` on a `td` is an error that names `start`, `center` and `end`: a `td` with no `align` stretches its content as before, and a `column` and a `row` still take `stretch`
- The error for a wrong `valign` on a `td`, a wrong `anchor` and a wrong `pin` of a `region` in a document built in code names the values the schema allows. It named those of another attribute, or none: `invalid anchor value: 'x' — expected top-left, …, or bottom-right`

### Page size and orientation
- **Breaking:** `orientation` on a `<document>` and on a `<section>` gives the page the shape it names, whatever size the page starts from: `portrait` is taller than wide and `landscape` wider than tall. A `portrait` section of a landscape document has upright pages, where it kept them landscape, and `size="297mm 210mm" orientation="landscape"` stays 297 × 210 mm, where it turned upright. A page that already has the shape, and a square page, is left alone. A section that sets its own `size` and no `orientation` takes the size as written
- `size` takes seven more names, on a document and on a section: `a0`, `a1`, `a2`, `a6`, `b4`, `b5` (ISO B) and `tabloid` (11 × 17 in), beside `a3`, `a4`, `a5`, `letter` and `legal`. `tabloid` with `orientation="landscape"` is Ledger. Any other paper size stays a width and a height, and the docs list the `size` to write for the common ones. The error for a wrong `size` names every value

### Constants in the SDKs
- Every SDK has a constant for each closed enumeration of the schema: 27 new ones, such as `PageSize`, `TextAlign`, `BoxAlign`, `PdfALevel` and `BarcodeType`, and `StampScale` for the stamp, beside the 12 it had. They are generated from the schema, so an enumeration the schema gains has one. `size: PageSize.A2` and `align: TextAlign.Center` replace the strings
- A value that starts with a digit takes the last word of its constant's name in front, which no language accepts first: `PdfALevel.Level2a` (`PdfALevel::Level2a` in PHP, `PdfALevel.LEVEL_2A` in Python and Java), `PdfUaPart.Part1` and `PdfXVersion.Version4`
- The stamp's `anchor`, `align`, `justify` and `scale` say which constant their words are
- Generate Code writes `Orientation.Landscape` where an attribute has a constant, with each language's import, and a plain value where it has none, such as `size="100pt 200pt"`
- **Breaking:** in TypeScript an attribute that takes an enumeration has its constant's type, `orientation?: Orientation`, so `orientation: 'landscpe'` no longer compiles and a variable of type `string` needs a cast. `size` takes a named size or a width and a height with their units, `'210mm 297mm'`, so a custom size still compiles
- **Breaking:** in Python, the twelve modules that held one constant each (`lpdf.kit.orientation`, `lpdf.layout.pin`, `lpdf.shared.page_scope` …) are gone, and `lpdf.kit`, `lpdf.layout` and `lpdf.shared` no longer export the constants. `from lpdf import Orientation` is unchanged

### Releases
- Each GitHub release has a PDF of its notes, `lpdf-vX.Y.Z-release-notes.pdf`, beside the engine files. The release's own run makes it from the release's notes with `lpdf convert`, with a line under the title that gives the time it was made

### Documentation
- `FEATURES.md` lists the constants, the seven new paper sizes and the rule of `orientation`
- The two docs pages on Factur-X, "Factur-X e-invoices" and "Factur-X / ZUGFeRD from the invoice XML", are one page, "Factur-X / ZUGFeRD", at `/docs/factur-x-zugferd/`, and `FEATURES.md` links to it. The two old addresses are gone

### VS Code extension
- Hover, autocomplete and validation take the seven new page sizes from the schema

## v0.36.0 — 2026-11-19
### Invoices
- `LCrossIndustryInvoice` makes a Factur-X / ZUGFeRD invoice from its XML, in all five SDKs. `generatePdf` takes a template, or a document built in code, and the invoice's XML, a Cross Industry Invoice, and returns the invoice PDF. The template only says how the invoice looks: the engine reads the values from the XML, binds them, makes the file PDF/A-3 and attaches the XML
- `extractInvoiceData` gives an invoice's values as plain data, for a document built in code, and `defaultInvoiceMap` gives the map that says where each value sits in the XML. The default map has the values EN 16931 numbers, and the parties' identifiers BT-29, BT-46, BT-60 and BT-71, what a line may hold several of, and an attached file's content. A map of your own takes its place, and each of its paths is checked against FeRD's EXTENDED schema before an invoice is read
- It reads the profiles BASIC, EN 16931, EXTENDED and XRECHNUNG. MINIMUM and BASIC WL are refused, since their XML is only a booking aid and the lines their PDF shows are not in it
- `generatePdf` makes the file PDF/A-3b, or keeps a template's 3a or 3u, and attaches the XML as `factur-x.xml`, or `xrechnung.xml` for XRECHNUNG. It refuses another PDF/A level, `encrypt`, `pdfx`, and a document that declares the invoice file itself
- Lpdf never writes the XML and doesn't validate all of it. XML with a DTD, XML of more than 2,000,000 nodes and a root other than `rsm:CrossIndustryInvoice` are refused, a value the map marks `required` that the invoice lacks is an error that names it, and so is a value that finds several in the invoice
- A path in a template may start with a prefix, `invoice:seller.name`, which reads data bound under that prefix beside the data of the render. A prefix with nothing bound under it leaves the element as the document wrote it, as a render with no data does

### Merging PDFs
- `merge` joins existing PDFs, which may come from different tools and be of different PDF versions, into one PDF made for printing. It sits beside `render` and `stamp`, in the five SDKs: `merge(sources, options)` takes a list of `MergeSource`, each a name and the bytes of a PDF, and an optional `MergeOptions`
- Each page is drawn as it looked, on a page of the size a viewer shows (its crop box, turned by its `/Rotate`), so pages of mixed sizes keep their sizes. An annotation that prints is drawn from its stored appearance, and layers cross over, each on or off as it prints in its file. The merged file holds no annotation: forms and their fields, links, bookmarks, named destinations, the structure of a tagged file, the document's properties and embedded files are left behind. It claims no PDF/A, PDF/UA or PDF/X, and is not encrypted. The version is the highest among the files'
- `doubleSided` adds a blank page, the size of a document's last page, after each document with an odd number of pages, so each document starts on a front side. None goes after the last
- Refused, each with an error that names the file: a PDF that needs a password to open, a file that can't be read, a file whose owner restricts printing or copying (unless `allowRestricted`), a signed file (unless `allowSigned`, which drops its signature), a form field that has a value and no stored appearance, and a form field that has a value in a form that sets `NeedAppearances`, which asks a viewer to redraw its fields, so that what the file stored may be out of date. A merge of no files or of more than 1,000 is refused too
- A merge in the native library stops past its request's `timeout`, checked once a page, as a render does there
- A `stamp` in the native library stops past its request's `timeout` too, where the `timeout` was ignored and a large PDF could run past it. The error says so: `the stamp ran past its timeout of N seconds: raise the timeout in the engine's options, or stamp the pages in smaller groups`

### Layout
- **Breaking:** a page size under 3pt in either size, on `<document>` or `<section>`, is an error that names the minimum: `page size '80mm 0' is under 3pt high, the smallest page PDF 1.7 recommends`. A bare `0` in a size is no longer in the schema either. A page 0 high put each element on a page of its own
- `grow` on `<section>` lets its page grow to fit its content instead of starting a new page or squeezing the content: `grow="height"`, `grow="width"` or `grow="width height"`. `size` stays the page's starting size, the smallest it can be. A till receipt on an 80mm roll is `size="80mm 40mm" grow="height"`, one page as long as the order, and a table wider than the page gets a page as wide as its columns need. Without `grow` a section paginates as before
- With `grow="height"` the flow is one page, as tall as the content and the margin, and `break-before`, `break-after` and `keep-next` start no new page. With `grow="width"` the page grows until each `auto` column holds its cells on one line and a box or an image of a fixed width fits. A column of a fixed width keeps it and wraps its cells, and `fr` and `%` columns are measured as `auto` ones for the growth, then take their share, so a long cell can still wrap there
- On a grown page the footer and the footnotes sit right under the content, `height="fill"` is as tall as its content and `full` is the room of the starting size, a layer's `anchor` places against the final page, and the background and the ruling cover the page
- A page grows to 14,400pt (200in) at most in each size, the largest PDF 1.7 recommends: content that needs more is an error that names the section. `grow` with `columns` above 1 or with an inset is an error
- Every SDK takes `grow` on a section and a `Grow` type with its values, and Generate Code writes it in all five languages
- A table whose columns are set in `fr`, lengths and `%`, with no `auto` column, no longer runs past its width by its gaps: `cols="1fr 1fr" gap="20pt"` on A5 ended 20pt past the right margin. The `fr` columns share what the gaps leave, as `auto` columns do. This reaches every page of such a table, the part of a table that continues on later pages, a bulk table and a table in a section that grows in width, so a document with one lays out narrower columns than before
- A table nested in a cell or a box measures its width right when a cell spans a fixed-width column and an `auto` one. The fixed column's share of the cell was lost, so the nested table measured too narrow and a long cell could wrap where it fit

### Third-party licenses
- Every package that ships the engine carries `THIRD_PARTY_LICENSES_ENGINE.txt`: the Rust crates the engine links, each with its license and the license text, and the parts of the Rust toolchain and wasi-libc the builds hold. It is in the JavaScript, .NET, PHP, Python and Java packages and in the VS Code extension, and it is an asset of the GitHub release beside the engine files, listed in `SHA256SUMS`, and linked from the docs site's license page
- The file is made from the engine's dependencies, so it can't fall behind them. The hand-written table of crates in the Java, .NET and VS Code packages, which had, is gone, and their `THIRD_PARTY_LICENSES` points to the file

### Documentation
- `FEATURES.md` lists `merge` in a new area, Merging PDFs for print, and lists `LCrossIndustryInvoice`, values under a prefix, `grow` and the page-size limits, each with its limits, since which version and its docs page

### VS Code extension
- Hover, autocomplete and validation take `grow` and its values from the schema
- The extension carries `THIRD_PARTY_LICENSES_ENGINE.txt`

## v0.35.0 — 2026-11-15
### Images
- **Breaking:** a document with a CMYK JPEG, a JPEG of two components or an interlaced PNG used to render, wrongly, and now stops with an error that says what to save instead: `image 'photo': the JPEG is in CMYK, which Lpdf doesn't read: save it in RGB`. Save the file in RGB, or without interlacing
- SVG images are drawn as vector, wherever an image goes: `<img>`, `<img-at>`, a header, a footer and a Markdown `![](logo.svg)`. Shapes, paths, groups, `use`, markers, clip paths, `<style>`, colors, strokes, dashes and opacity are drawn. The picture is written once however often it is drawn, and `currentColor` is the color of the text where the image sits, so one icon takes the color of each place it is used
- An SVG the engine can't draw is refused with an error that names the image, the tag and its line: text, embedded images, `foreignObject`, references to other files, masks, filters, patterns, gradients and blend modes. A file that expands past 100,000 elements, 1,000,000 path commands or 100 levels of nesting is refused with an error that names the limit
- An SVG sized in `pt`, `pc`, `in`, `mm` or `cm` is drawn at the size it says: `72pt` is 72pt and `210mm` is 595.3pt. A size in `px`, or with none, is a pixel to the point, as for any image
- WebP, GIF, TIFF and BMP images embed beside JPEG and PNG. `loadImage(name, bytes)` takes them as it takes the others, the engine tells the format from the bytes, and no element or attribute changes. The alpha of each goes in as a soft mask
- An animated GIF or WebP, a TIFF of several pages, and a TIFF in CMYK, YCbCr or Lab or compressed as JPEG are refused with an error that names the image and says how to save it. JPEG 2000 is refused by name, beside AVIF and HEIC
- A gray JPEG is written as `DeviceGray`. It was labelled RGB, so its colors came out wrong or it did not show
- A palette PNG with a `tRNS` chunk keeps its transparency, and a gray or RGB PNG with one keeps the color it makes transparent. Both were dropped

### Barcodes
- Seven new values of `type` on `<barcode>` and `<barcode-at>`: `code39`, `ean8`, `upca`, `datamatrix`, `pdf417`, `gs1-128` and `gs1-datamatrix`. They are drawn as vector and never stretched, and `width` and `height` are a maximum, as for QR, Code 128 and EAN-13
- `code39`, `ean8`, `upca` and `gs1-128` take `hrt`, the text under the bars. EAN-8 and UPC-A add the check digit to 7 or 11 digits and check it on 8 or 12, as EAN-13 does
- Code 39 draws the standard's 43 characters. Any other character, a lowercase letter too, gets the placeholder box with the reason. `check="true"` adds the standard's mod 43 check character, which HIBC health care labels ask for
- `gs1-128` and `gs1-datamatrix` read their fields as written, `(01)09501101530003(17)261231(10)AB12`, and put the FNC1 marker first, so scanners read the data as GS1 fields
- `rows` and `columns` set the shape of a PDF417 or a Data Matrix. Unset, with both `width` and `height`, the code takes the shape that comes out largest in them. With one of them, a Data Matrix takes the smallest square that holds the data and a PDF417 the column count closest to three times wider than high. With neither, the document is refused, as a QR code without a size is. Data that needs more than the shape gives gets more rows, or the next Data Matrix size up
- A PDF417 takes `ec` as its own level, `0` to `8`. Unset, the level follows the length of the data. QR keeps `L`, `M`, `Q` and `H`
- An EAN-13 whose first digit is 1 to 9 did not scan, because the engine drew some of its digits in the wrong code. They are drawn as the standard says. With `hrt`, an EAN-13 given as 12 digits now shows all 13, its check digit included
- A Code 128 holding the symbol of value 61, such as a `]`, a check symbol of 61 or the digit pair 61 in a GS1-128, drew that symbol one module too wide and did not scan. It is drawn as the standard says
- Every SDK takes the new types and the attributes `rows`, `columns` and `check`, and Generate Code writes them in all five languages

### Color
- `<spots>` in `<tokens>` declares spot colors, the named inks of a print job, such as a brand color, a varnish or a die line. Each `<spot>` has a `name`, the `ink` as the printer knows it, a `value` in CMYK or RGB that stands in for the ink on a screen or a proof, and `overprint`
- A spot color goes wherever a color goes, by its name, with a tint after a space: `background="brand 30%"`. A tint of any other color, a tint out of range, or one without `%` is an error that says what to change
- The PDF draws each ink in a Separation color space named after it, so the printer gets it on a plate of its own. An ink with `overprint="true"` overprints, and what is drawn after it does not
- A gradient whose colors are all tints of one spot color is a shading in that ink. Mixing a spot color with another color in a gradient is an error that names both
- PDF/A refuses a spot color whose stand-in is `cmyk()`, as it refuses CMYK. PDF/X keeps each ink, and refuses a `cmyk()` stand-in when the press profile is not CMYK
- A document with no spot colors writes the same bytes as before
- Every SDK takes `spots` among its tokens, with a `Spot` class (`SpotToken` in the JavaScript SDK). Generate Code writes them

### Attachments
- The schema's text for `<attachments>` names PDF/A `2a`, `2b` and `2u` as refused, `3a`, `3b` and `3u` as carrying files, and attachments in a PDF/X file as an error. It left out `2a`, `3a` and PDF/X, which the engine refuses and takes

### Documentation
- `FEATURES.md`, beside the README, lists what Lpdf supports area by area: since which version, where each feature stops and its docs page. It also says what combines with what: each pair of `<output>` settings, and what a plain PDF, a PDF/A, a PDF/UA and a PDF/X file may hold. It links the docs on standards, on what combines with what, and on color and print
- The READMEs of Lpdf and of each SDK are shorter. The Lpdf README shows one XML example, which every SDK renders, and one entry per SDK with its package, minimum runtime and install command. The detail is in the docs
- The doc comments of `loadImage` list the image formats it takes

### VS Code extension
- The hover on `type` and `ec` of a barcode shows their first values and `…`, where it showed `type=""` and `ec=""` once the schema held more values than a hover lists. Hover, autocomplete and validation take the new barcode types, their attributes and the PDF417 levels from the schema
- The README keeps a short section per feature

### Java
- The Java package is described as the Java SDK for Lpdf

## v0.34.0 — 2026-11-07
### Lengths
- **Breaking:** a table's `cols` with a width that is none of `fr`, `pt`, `mm`, `in`, `%` or `auto` is an error that names them, such as `cols="40cm 1fr"`. It was dropped, and the table read as one column. A bare number is `fr`, as before
- Every attribute that takes a length reads `mm` and `in` as well as `pt`, as the schema and the docs always said. It was `pt` only for most of them, so `<quote padding="2mm"/>` failed with "invalid space value". The places are `padding`, `gap`, `width`, `height`, `radius` and `font-size` of a column, a row or a text, the rules of a Markdown (`padding`, `font-size`, `bar-width`, `radius`, `gap`, `indent` and `thickness`), the rows of the tokens, the `cols` of a table, and the `width` of `text-at` and `img-at`
- A custom page `size`, a `margin`, a `padding` of one value, and the `border` and `column-rule` shorthands take `mm` and `in` too
- An error about a length names `pt`, `mm` and `in`. A bare number is rejected except `0`, as before

### Markdown
- The rule `hr`, the thematic break (`---`) with its `color` and `thickness`, has a builder in every SDK: `LMarkdown.hr` (`Hr` in .NET) with `MarkdownHrAttr`. It could only be written as XML. Generate Code writes it in all five languages
- `bar-width` of the `quote` rule takes a slot of the space row, `xs` to `xxl`, or an alias the tokens define for one, as the schema and the docs said, and draws a bar of that width. It failed with an error about the quote's table columns, and only a length worked
- An error in a `quote` rule names the rule once, "the quote rule: padding: …", where it said "the quote rule: the quote rule: padding: …"

### PHP
- The PHP SDK renders through the engine as a native library, loaded with PHP's FFI, where it can: on Linux with glibc 2.17 or newer, on x86_64 or arm64, with `ffi.enable=true` under a web server. It needs no `wasmtime` program and starts no process per render. Everywhere else, such as macOS, Windows, Alpine and hosts that refuse FFI, it renders with `wasmtime` as before. `runner` on `EngineOptions` picks how (`'auto'`, the default, `'ffi'` or `'wasm'`), `libPath` loads the library from another path, and `$engine->runner()` says which one renders. `'ffi'` throws an `EngineException` that names what stands in the way
- A render through the native library stops at the timeout with an `EngineException` that names the limit, as with `wasmtime`, and the next render in the process is unaffected
- Under PHP-FPM, the `wasmtime` runner renders out of the box. It failed with "failed to create cache directory" wherever PHP's user can't write its home, as `www-data` can't, because `wasmtime` could not keep its compiled engine. The SDK now keeps it in a folder of its own. On Linux and macOS that needs PHP's POSIX extension (`ext-posix`)

### Memory
- The .NET, PHP (through `wasmtime`), Python and Java SDKs have a smaller memory footprint when they render a large PDF, because the engine writes its output as it encodes the PDF

### VS Code extension
- **Lpdf: Generate Code** offers Java beside TypeScript, C#, Python and PHP, and **Lpdf: Generate Java from XML** is a command of its own. A text or an attribute value over 65,534 bytes is refused with an error that names the element, since a Java string holds no more
- Hover, autocomplete and validation follow the schema, so they accept `mm` and `in` wherever the schema now does

## v0.33.0 — 2026-11-06
### E-invoices and PDF/A
- `pdfa` takes `3b` and `3u`: PDF/A-3, which carries attachments of any kind. It is the base of the hybrid e-invoices that France and Germany accept, a PDF people read carrying the EN 16931 XML that accounting software reads
- In a PDF/A-3 document, an attachment named `factur-x.xml`, or `xrechnung.xml`, is the invoice. The engine reads its profile from the XML and writes the Factur-X metadata, so the file is a Factur-X and ZUGFeRD invoice (Factur-X 1.09.2, ZUGFeRD 2.5.2), in all six profiles: MINIMUM, BASIC WL, BASIC, EN 16931, EXTENDED and XRECHNUNG. Left out, its `mime` is `text/xml` and its `relationship` the one its profile asks for. The XML is attached as given: check its content with the Factur-X schemas or the Mustang CLI
- `facturx-strict="true"` on `<output>` refuses an invoice `mime` or `relationship` its profile doesn't allow, and another attachment of a format the spec doesn't list
- `pdfa` takes `2a` and `3a`: PDF/A with the tagged structure screen readers read, the same tagging `pdfua` writes, and the level the Factur-X spec recommends. PDF/UA's own checks still come only with `pdfua`, and `pdfa="3a" pdfua="1"` meets both
- Errors that say what to change: the invoice in a document that isn't PDF/A-3, XML that doesn't parse or names no profile, `factur-x.xml` beside `xrechnung.xml`, and, at level a, a `lang` that isn't a language tag or a character of Unicode's private use area

### Stamping existing PDFs
- `stamp` on the engine (`Stamp` in .NET) draws PNG images over the pages of a PDF that Lpdf didn't make: a signature on a contract, a company seal, a PAID stamp on an invoice, a QR code on a certificate. A stamp names its pages and a box placed as a layer's element is (`x`, `y`, `anchor`, `width`, `height`). The image is fitted in the box without distortion and drawn upright on the page as a viewer shows it, its crop box and rotation included
- The PDF comes back with an incremental update, so its original bytes stay as they were: an encrypted file keeps its encryption and permissions, a digital signature stays valid for the revision it signed, a PDF/A file stays PDF/A, and a tagged file stays valid
- Errors that say what to change: not a PDF, a PDF that needs a password to open, a page it doesn't have, an image that isn't a PNG or is interlaced, and a transparent PNG on a PDF/A-1 file

### Columns
- `columns` on `<section>`, 1 to 12, sets its flow in columns that fill like small pages, left to right and then on to the next page, a Markdown's included: terms and conditions, a glossary, a price list, a newsletter. `column-gap` sets the space between them, `column-rule` draws a line in it, and `column-fill="balance"` levels the columns of the last page
- `break-before`, `break-after` and `keep-next` act per column. Headers, footers, footnotes and layers keep the page's full width, and the footnotes go under all the columns
- `<region pin="inset">`, with `top`, `height`, `col` and `colspan`, places a block inside the columns, such as a pull quote or a figure, and the text goes around it

### Bulk data
- `bulk="true"` on a table, list, grid or column whose child has `data-source` keeps the records as data and lays them out a page at a time, for ledgers, logs, audit exports and label sheets of hundreds of thousands of records. Without it, every copy of the template stays in memory until the PDF is written
- A bulk container holds plain text, one text to a table cell, and sits directly in the layout. A record never splits across pages. Links, footnotes, bookmarks, `rowspan`, `keep`, a table of contents, bookmark references, PDF/UA and PDF/A level a don't go with it, and each is an error that names it
- Every document holds less memory until its PDF is written, since each page's content is compressed as the page is drawn

### Ruled and squared pages
- `<rulings>` in `<tokens>` defines ruled or squared paper, and `ruling` on `<section>` draws it under everything else on the section's pages: notes, worksheets, planners, or a grid to read places off while editing beside the preview. Each `<lines>` of a ruling is cut by a `step`, such as `5mm`, or by a `count` of equal parts, in x, in y or both, with its own `color` and `thickness`
- `origin="margin"` keeps the lines inside the margin, `edges` turns the lines on the edges on and off, and `ocg` keeps them off paper or off screen. A ruling is written once and shared by every page that draws it, so it adds next to nothing to the file

### Limits
- **Breaking:** a render stops after 5 seconds by default, in every SDK, with "The render timed out after 5 seconds." It had no limit in JavaScript and .NET, and 30 seconds in Python and PHP. Set `timeout` on the engine's options (`Timeout` in .NET), in seconds, 0 for no limit. In PHP, `timeout: 0` means no limit, where every render failed at once
- There is no limit on the size of the input, where XML over 1 MB and document trees over 4 MB were refused. A render's memory is capped instead: 1024 MB by default, from 1 to 4096 with `maxMemoryMb` on the engine's options (`MaxMemoryMb` in .NET, `max_memory_mb` in Python). A render that needs more stops with an error that names the cap, the same in every SDK, where it crashed the engine
- A document nests 100 levels at most, `<lpdf>` included, and a deeper one is an error that names the element and its line, where a deep enough document crashed the engine. In Markdown, quotes and list items count toward it, so a Markdown nests 31 quotes or 47 list items in one another at most, and emphasis and links nest 100 deep
- An engine crash throws the same message in every SDK

### Page numbers
- **Breaking:** `page="odd"` and `page="even"` on a region or a layer follow the number printed on the page, so a book's left and right running heads stay on their sides in a chapter that starts on page 4. In a section that counts on from the one before, or starts above 1, they can change sides: `page-start="1"` on it brings the old sides back. `first`, `last` and ranges such as `2-last` still count the section's own pages

### Layout
- Long columns, lists, tables, grids and rows lay out in time that grows with their length, where each page redid the work for everything left of them: a table of 24,000 rows took 16 seconds and takes about half a second
- Grids, tables, links and boxes of a set height nested in one another lay out in time that grows with their depth, where each level doubled the work: 24 nested grids took 8 seconds, and 22 nested tables 4.7 seconds, where 31 nested tables now take 13 ms
- A child of `full` height inside a link is as tall as the link's other content, where it took a height the link didn't have: it covered the text after the link, ran out of its row or grid, or spread a link and a line of text over three pages
- Spans in centered and right-aligned text are placed one after the other, where a span in another color or font, or with a link, a line, a background or a footnote number, was drawn over the words before it or past the edge. A Markdown table's centered and right-aligned columns did the same

### SDKs
- **Breaking:** in JavaScript, renders run on a worker, a worker thread in Node.js and a Web Worker in the browser, so a render that runs long holds neither the event loop nor the page. In the browser the worker starts from a `blob:` URL, so a page with a Content-Security-Policy must allow `blob:` in `worker-src`. The browser's render errors are `LpdfRenderError`s
- The Java SDK, `io.lpdf:lpdf` on Maven Central, for Java 17 and later. It runs the engine inside the JVM, with nothing native and no temporary files, and has the other SDKs' API in Java's terms: `L.` builders, attribute classes with fluent setters (`new TextAttr().fontSize("xl")`), children as `List.of(…)`, and `PdfEngine` to render, stamp, and load fonts, images and profiles
- The builders have the new attributes: `columns`, `column-gap`, `column-rule`, `column-fill` and `ruling` on sections, `top`, `height`, `col` and `colspan` on inset regions, `bulk`, `facturx-strict` and the new `pdfa` levels, with `rulings` in the tokens and `StampAttr` for stamps

### VS Code extension
- Preview and export render with the new engine, and hover, autocomplete and validation follow the schema, so they cover every attribute above

## v0.32.0 — 2026-11-02
### Page numbers
- **Breaking:** in a document with several sections, page numbers count on from one section to the next, where each section counted from 1. To keep a section counting from 1, set `page-start="1"` on it. `$toc`'s `page` is now the number as the page's footer prints it, a text such as `iv` or `A-1`, where it was the page's place in the file, so a cover section no longer puts the table of contents one page off
- Three attributes on `<section>` start and style a run of pages: `page-start` starts the count again from a number, `page-format` writes it in `decimal`, `lower-alpha`, `upper-alpha`, `lower-roman` or `upper-roman`, and `page-prefix` puts text before it, such as `A-`. A section that sets none carries on the one before, so front matter can count i, ii and the chapters 1, 2 on through every section. `{page}` prints the page's number in its format and prefix, and `{pages}` counts the pages of its run
- A document that sets any of them gets page labels, so a PDF viewer's page box shows the printed numbers and goes to a page by them

### Cross-references
- `bookmark-ref` on a `<span>` names a bookmark's `id`, links to it, and fills in its words: `{bookmark-page}` prints the page the bookmark is on, as that page's footer prints it, and `{bookmark-label}` prints its label. "Set out in clause 4, on page 12" stays right when an edit moves clause 4 to page 13. It works wherever a span does: a `<text>`, a footnote, a header or footer, a `<text-at>` and a `<code>`
- A reference whose number moves its own bookmark, by wrapping a line and pushing the bookmark onto the next page, is laid out again until every reference shows the page its bookmark lands on. A document without references is laid out once, as before
- `ref-only="true"` on a `<bookmark>` leaves it out of the viewer's outline and the table of contents, and keeps it as a target for references and for `href="#id"`: a table or a figure to point at
- A `bookmark-ref` that names no bookmark, any other `{…}` token in its words, or an `href` beside it is an error with the span's line

### PDF/UA
- `pdfua="1"` on `<output>` writes a tagged PDF that meets PDF/UA-1 (ISO 14289-1), which screen readers read, now that accessibility law reaches generated statements, invoices and tickets. The structure comes from the document: headings, paragraphs, lists, tables with their header row, links, footnotes, the table of contents, and images with their alt text, while headers, footers, backgrounds and borders stay out of the reading order. veraPDF's PDF/UA-1 profile passes it, and it combines with `pdfa`
- `lang` on `<meta>` says the document's language, `alt` on `img`, `barcode` and `layer` says what they show (`alt=""` marks decoration), and `role="h1"` to `"h6"` makes a `<text>` a heading. Markdown's headings and images carry theirs
- What PDF/UA requires is an error that says what to change: a `title` and a `lang` on `<meta>`, an `alt` on every image and barcode, headings that start at h1 and skip no level going down, no form fields, text in embedded fonts that have every glyph it uses, `accessibility` among the `allow` of an encrypted file, and a creation date, `createdOn` in the render options

### PDF/X
- `<output pdfx="4" profile="press"/>` writes PDF/X-4, the PDF commercial printers ask for. `profile` names a `<profile>` of `<assets>`, the ICC profile of the printing press, which the printer gives out. The SDK reads its `src`, or takes the bytes from `loadProfile(name, bytes)` on the engine (`LoadProfile` in .NET, `load_profile` in Python)
- The file has a TrimBox and a BleedBox on every page, the press profile as its output intent, RGB colors and images defined in sRGB for the press, and its PDF/X version in its metadata. Links print their content and aren't clickable, since PDF/X allows no link annotations. Bookmarks stay
- `bleed` on `<document>` or `<section>`, such as `3mm`, grows each page past its trim, for content that runs off the edge, with or without PDF/X. The layout keeps to the trimmed page, and the page background fills the bleed
- What PDF/X forbids is an error that says what to change: no `title`, no `createdOn`, text in a built-in font, a font whose license forbids embedding, a character its font has no glyph for, a barcode's printed digits, a form field, a CMYK color for a gray or RGB press, a profile that isn't a printer's, and `pdfx` with `encrypt`, `pdfa` or attachments

### Print and screen content
- `ocg="print"` on an element prints it and hides it on screen, and `ocg="screen"` shows it on screen and leaves it off paper: a "Pay online" link, a line to cut along, a stamp on the printed copy. It goes on every element that draws, and hidden content keeps its place, so nothing moves. A link in print-only content isn't clickable, and a form field in it is an error
- A viewer lists the two in its layers panel, where a reader can switch them by hand. A PDF/X file is the print version, with the screen content off. PDF/A and PDF/UA files show everything, since neither standard lets content switch between screen and print

### Fast web view
- `linearize="true"` on `<output>` writes a linearized file: page 1 and everything it draws come first, with hints that say where every other page is, so a browser shows page 1 while the rest downloads and fetches any other page on its own. It combines with every other setting of `<output>`

### Layout
- Lists and rows nested inside each other split across pages without losing text. Where a page ended at the top of a nested row, the rest of the document could be cut off, with no error. Splitting them is much faster too: 47 levels of nested lists, each starting with a paragraph, took 31 seconds and take 35 ms

### Forms
- Each form field names its widget subtype once, where it named it twice, which qpdf and strict readers report as a damaged dictionary

### SDKs
- **Breaking:** in Python, the attribute classes, the document's and section's attribute classes and `RenderOptions` and `EngineOptions` take keyword arguments only: `ImgAttr(name="logo", height="40pt")`. A positional argument raises a `TypeError`. An attribute added in the middle of an element moved the arguments after it, so `ImgAttr("logo", "40pt")` set `alt` in place of the height, with no error. In PHP, pass the attribute classes named arguments, for the same reason
- The PHP SDK runs on PHP 8.2, where it needed 8.3
- The builders have the new attributes: `pdfua`, `pdfx`, `profile` and `linearize` on `output`, `lang` on `meta`, `bleed` on the document and its sections, `page-start`, `page-format` and `page-prefix` on sections, and `alt`, `role`, `ocg`, `bookmark-ref` and `ref-only` on the elements that take them, with `profiles` on the document's assets and `ProfileAttr`
- `toXml` writes the text of a `code` that holds `<`, `>` or `&` in CDATA sections around its spans, where it escaped each one, so a listing of XML reads as it was written

### VS Code extension
- **Preview PDF** and **Export PDF** load the press profile of a PDF/X document from its `src`, beside the document or at the root of its workspace folder, and the preview follows an edit of it
- The brochure template is a PDF/X-4 document with a 3mm bleed
- Hover, autocomplete and validation follow the schema, so they cover every attribute above

## v0.31.0 — 2026-11-01
### Attributes
- **Breaking:** every attribute is checked against the schema before the document is read, in XML and in a document built in code. A value that isn't of its type is an error that names the element, the attribute and the type: `<grid> at line 3, col 5: cols must be a whole number from 1 to 12, not "x"`. A boolean is `true` or `false`: `bold="1"` and `bold="yes"`, which read as false, are errors, and the VS Code extension flags them as you type. An attribute the element doesn't have, such as `agle` on a gradient, was ignored and is now an error that lists the attributes the element has
- **Breaking:** in the SDKs' builders an attribute takes its own type: `bold: true`, `cols: 3`, `opacity: 0.5`, and `lineHeight` a factor such as `1.5` or a token name such as `'m'`. `bold: 'true'` doesn't compile in TypeScript or C#, and a number written as a string, such as `cols: '3'`, is an error when the document renders. In JavaScript, a `NaN` or an infinity is refused when the document is built

### Encryption
- **Breaking:** a document says that it is encrypted, on a new `<output>` element after `<meta>`: `<output encrypt="aes-256" allow="print fill-forms"/>`, where it was set on the engine. `encrypt` is `aes-256` or `rc4-128`. `allow` lists what a reader may do without the owner password, separated by spaces: `print`, `modify`, `copy`, `annotate`, `fill-forms`, `accessibility`, `assemble`, or `all`. A permission comes only from naming it, so without `allow`, or with `allow=""`, a reader may do nothing without the owner password. `print` allows printing at full quality: printing at low quality only is no longer offered
- **Breaking:** the passwords come with each render, since they change from one render to the next and can't sit in a template: `userPassword` and `ownerPassword` in the render options (`UserPassword` and `OwnerPassword` in .NET, `user_password` and `owner_password` in Python). `setEncryption`, `clearEncryption` and their option types are gone from every SDK. A document that asks for encryption and gets no owner password is an error, and so are passwords for a document that doesn't ask for it, so a file never goes out unencrypted while the caller believes it is locked. `skipEncryption` renders a document that asks for encryption without it, for a preview
- RC4-128 keeps strings intact. A title, or any text the PDF stores as a string, could lose its value or break its object when its encrypted bytes held a parenthesis or a backslash, and `C:\reports` came back with its backslashes doubled

### PDF/A
- `pdfa="2b"` or `pdfa="2u"` on `<output>` writes PDF/A-2b or PDF/A-2u (ISO 19005), the PDF that archives, courts, public bodies and banks ask for, made to look the same decades from now. The file carries XMP metadata, the sRGB output intent, its fonts and a file ID, and the same document gives the same bytes. veraPDF, the reference validator, passes both levels
- A PDF/A render needs a creation date, `createdOn` in the render options, as an ISO 8601 date, or date and time with an optional zone
- What PDF/A forbids is an error that says what to change, since the engine changes nothing in the document by itself: text in a built-in font (embed a font instead), a font whose license forbids embedding, a character its font has no glyph for, a CMYK color, a form field, a barcode's printed digits, and encryption

### Attachments
- `<attachments>`, after `<output>`, embeds files in the PDF, which a reader lists in its attachments panel: `<file name="invoice.xml" src="invoice.xml" mime="text/xml" relationship="data"/>`. An e-invoice carries its XML for software to read, and a report can carry its source or its terms. `relationship` is `source`, `data`, `alternative`, `supplement` or `unspecified`, and `description` is the description a reader shows for it
- The SDK reads a file's `src`, or takes the bytes from `loadFile(name, bytes)` on the engine (`LoadFile` in .NET, `load_file` in Python), under the file's `ref` or its name. An encrypted PDF encrypts its files with the rest. Attachments in a PDF/A document are an error, since PDF/A-2 may carry only files that are PDF/A themselves

### Colors
- **Breaking:** a malformed color is an error that names it. A hex color with a character that isn't a hex digit, such as `#ggg`, was drawn black
- A color can be written as `cmyk(C, M, Y, K)` with values from 0 to 100, `rgb(R, G, B)` from 0 to 255, or `hsl(H, S%, L%)`, wherever a color goes: attributes, tokens, `data-color`, borders and shadows. The values are separated by commas or by spaces. `cmyk()` is written to the PDF as CMYK, so a printer separates its plates without converting from RGB, which shifts colors
- A gradient's colors are all CMYK or all RGB. A value out of its range is an error, and so is an alpha, which points to `opacity`

### Fonts
- An OpenType font with CFF outlines (most `.otf` files) is embedded in the form PDF defines for it, where it was written as a TrueType font, which a reader may draw wrongly. A variable font with CFF2 outlines is embedded as a subset at its default instance, where it was embedded whole and macOS drew each of its glyphs as a dot

### Footnotes
- Content taller than a page that can't split, such as a frame or a grid row, is cut at the bottom of the page. A footnote whose number falls below the cut now has no note, on that page or any other, and its note takes no room, so the page shows more of the content. With `footnote-counter="page"` the numbers shown run 1, 2, … in reading order; with `section` or `document`, the numbers cut off are skipped

### Metadata
- The creation date is written as a date a PDF reader understands, with the precision and time zone it is given in. A date with a fraction, such as `2026-10-31T09:30:00.000Z` from JavaScript's `toISOString()`, or with an offset such as `+01:00`, gave a date readers showed wrongly or not at all. A value that isn't a date is now an error that names it and gives the form, where `31.10.2026` gave a wrong year

### Command line
- The command line takes no passwords, since a password on it shows in `ps` to anyone on the machine. A document that asks for encryption is an error unless `convert` or `benchmark` is given `--skip-encryption`, which renders it unencrypted
- `convert` reads the `src` of attached files relative to the document

### SDKs
- **Breaking:** in .NET, `Render` returns `byte[]` and `L.ToXml` returns `string`, on the caller's thread: drop the `await`. To render on another thread, write `await Task.Run(() => engine.Render(doc))`
- **Breaking:** the Python SDK needs Python 3.11 or later, which its enums need; it said 3.10
- **Breaking:** the PHP SDK needs the `dom` extension, which most PHP builds include and some Linux distributions package apart (`php-xml`)
- The builders have `output` (`encrypt`, `allow` and `pdfa`) and `attachments` on the document's attributes, with the constants `Cipher` and `Permission`, and `FileAttr` for an attached file
- The SDKs read the `src` of a font, an image, Markdown styles and an attached file as the engine reads the XML: entities are decoded, and a comment or a CDATA section is left out, so an element shown as text in a code block is not loaded

### VS Code extension
- **Breaking:** **Lpdf: Export Encrypted PDF...** and the `lpdf.encryptionAlgorithm` setting are gone. **Export PDF** encrypts a document whose `<output>` asks for it, asking for the owner password and an optional open password, each typed twice. The preview renders it unencrypted, and says so once
- **Preview PDF** and **Export PDF** write PDF/A for a document that asks for it, dated with the time of the render, and embed the files of `<attachments>` from their `src`, beside the document or at the root of its workspace folder. The preview follows an edit of an attached file
- **Lpdf: Compare PDF with branch...** shows a PDF beside its version on a branch or a tag, next to **Compare PDF with HEAD** in the Explorer's menu and in the PDF tab's menu
- **Generate Code** writes each attribute as a literal of its type (`cols: 3`, `bold: true`, `True` in Python), and its C# compiles: it imports `NoAttr` with `using static Lpdf.L;` and calls `Render` without `await`
- Hover, autocomplete and validation follow the schema, so they cover `<output>`, `<attachments>`, the new color forms and the boolean values
- Lpdf installs from Open VSX, the extension registry of Cursor, VSCodium and other editors built on VS Code

## v0.30.0 — 2026-10-30
### Markdown
- `<markdown>` takes the place of the `<layout>` in a section and sets Markdown as a styled, paginated PDF: CommonMark with tables, strikethrough and footnotes. It is for a body written in Markdown, such as release notes, an article or documentation, or one that comes from a CMS, a database or a user. The page, a cover, a header and a footer stay in the XML: a `<layer>` draws a header or a footer in the margin the Markdown leaves. The text is inline in `<markdown-content>`, in a CDATA section, or comes from the data with `data-value`
- Each part becomes the element it stands for: a heading is a text kept with the block after it, and a bookmark, so the viewer's outline and a table of contents fill themselves and `[the methods](#3-1-methods)` links to it; a paragraph is a text; emphasis, strong and struck-through words are spans; inline code is a `code-span` and a code block a `<code>`; `---` is a divider; a quote has a bar beside it; lists nest; `- [ ]` and `- [x]` are checkboxes; a table has a header row that repeats on each page and columns as wide as their cells need; `[^1]` is a footnote. Two spaces or a `\` at the end of a line, or a `<br>`, start a new line in the same paragraph, list item, quote or table cell. A `$` is text: there is no math
- `<markdown-styles>` holds rules named after the Markdown they style, `h1` to `h6`, `p`, `code`, `quote`, `li`, `hr`, `a`, `strong`, `em`, `del`, `table`, `th` and `td`, which take the attributes of the element they become: `<h1 color="primary"/>`. `src` reads the rules from a file, and the rules written inline are laid over it one attribute at a time. With no styles, the default look uses token names for its colors, so a token file alone rebrands it. In an embedded font, the `em` and `strong` rules name the italic and bold faces
- An image names an asset by its `name` or by its `src`, so `![](img/photo.png)` keeps the relative path a `.md` file has everywhere else. An image at a URL is left out, since Lpdf does not download
- Raw HTML is left out, with the words in it kept: a block such as `<p>` or `<div>` puts the words around it on lines of their own, and a comment, a `<script>` or a `<style>` leaves nothing. Two tags are read: `<br>` breaks a line, and `<img src width height>` is an image at that size, in pixels with or without `px`, a pixel being 0.75pt. A README with a centered logo and a row of badges renders, without the badges
- A mistake is an error that names the line of the Markdown and says what to write instead: an image that is not an asset, a footnote with no definition or in a table, a rule that does not exist
- A `.md` file is set in a template, a document with a `<markdown>` that reads the file from the data `markdown`. The `key: value` lines of its YAML front matter are data beside it, for a template to show, and its relative images are read relative to the file. With no template of its own, it is set on an A4 page with a 54pt margin and the page number at the foot. The command line and the VS Code extension convert one

### Lists
- `<list>` holds `<li>` items, each marked with a bullet or a number the engine writes. `type="bullet"` draws a shape, the same in every font: a disc, a circle in a list inside it and a square below that, or the one `bullet` names (`disc`, `circle`, `square`, `dash`). `type="number"` writes `decimal`, `lower-alpha`, `upper-alpha`, `lower-roman` or `upper-roman` numbers, from `start`, with a `prefix` and a `suffix` (`.` by default). `indent` is the width of the marker's column, `gap` the space between items
- An item holds what a layout holds, and a list inside an item nests under it. A long item wraps under its own words, not under the marker, and splits across pages like a text, the marker staying with the first part. `data-source` on an `<li>` makes an item for each entry of the data, numbered in order
- `<li checked="true">` and `checked="false"` draw a checkbox in place of the marker: an outline in the `line` color, ticked in the color of the item's words when it is checked

### Code
- `<code>` is a box for code, or any text whose spaces and lines matter. It keeps every space and line as written, wraps a line longer than the box at a space and breaks a word with none at the last character that fits, and splits across pages. A tab fills to the next multiple of `tab-size` columns, 4 by default. It is set in Courier on a light tint with padding, which `font`, `font-size`, `color`, `background`, `padding`, `border` and `radius` change, and a `<span color>` inside it colors a key word. The tags can stand on lines of their own, as `<pre>` does in HTML
- `<code-span>` inside a `<text>` is the same look in a line: `Run <code-span>cargo test</code-span> first`

### Tables
- `auto` in `cols` makes a column as wide as its cells need on one line, so a column of numbers is as narrow as its numbers: `cols="auto 90pt auto"`. The `auto` columns share what the `pt` and `%` columns leave, and when they do not fit the longest names break first. `auto` with `fr` is an error that names the table. A table split across pages keeps the widths of its first page
- `head-border` draws a line under the header row and `row-border` one under each row, as a thickness and a color like `border`: `head-border="xs line" row-border="xs line-muted"`. A line stops where a cell spans into the next row, and a header repeated on the next page has its line too. `none` turns `stripe`, `head-border` or `row-border` off
- Two color tokens for lines: `line`, a mid grey (`#737373`), and `line-muted`, a light one (`#d4d4d4`). A document can give them other values in its tokens

### Text
- A word, or a styled run, wider than a whole line breaks at the last character that fits, so nothing runs past its box or out of a table cell
- A built-in font draws `≥`, `≤`, `≠` and `≈`, which were drawn as `?`
- Text in an embedded font is measured with each character's own width, where layout used one average width for anything outside ASCII. Lines with accented letters, curly quotes, dashes or a non-Latin script wrap where the text ends, and a span after such a character sits where it should
- `align="justify"` justifies text in an embedded font, which came out ragged before. A justified line places its words, so a bold, linked or colored span moves with its neighbours instead of overlapping them
- Text in a built-in font is measured with the fonts' own widths. An apostrophe was measured as wide as a curly quote, and a few letters and most characters above ASCII were approximate, so a line can now hold a word more than before. A character a built-in font draws as `?` is measured as wide as the `?`
- A space at the start of a `<span>` that follows another span or a `<code-span>` is kept: `<span>a</span><span> b</span>` reads `a b`

### Layout
- **Breaking:** a `<divider>` with no `color` or `thickness` is a thin line in the `line` color, 0.5pt in a mid grey, where it was a 1pt black line. Set `color="#000000" thickness="s"` to keep the old line
- A row splits across pages through a line: each child stops at its last line above the page's end and goes on at the top of the next page, at the width it had. A long bullet made of a marker and a text breaks inside its text instead of moving whole and leaving a gap
- Content taller than a page, such as an image, a frame, a grid row or a box that does not split, is cut at the bottom of the page, where it was drawn over the footer and past the page's edge. A column or a grid goes on after it on the next page
- `paginate="keep-next"` lets an element that splits start on the page: a table after its header and a row, a text after a few lines, with the element before it staying on that page. Before, both moved to the next page whenever the second did not fit whole

### Data
- An attribute takes its value from the data with a `data-` form of its name, the same dot-paths, loop scopes, `/` and `../` as `data-value`: `data-href` on a `<link>`, `data-name` on an `<img>` or `<img-at>` (one of the images declared in `assets`), `data-color` on a text, a box, a divider or a barcode, `data-background` on a box or a barcode, and `data-fill` on a `<shape>`. The attribute without `data-` stays when there is no data or the path has no value. A value that is not a string, a color that does not read or an image that is not declared is an error that names the attribute and the path

### Encryption
- **Security:** encryption is AES-256 by default, the cipher PDF 2.0 asks for, with the same user and owner passwords and the same eight permission flags. The SDK sends the engine random bytes from the platform's secure generator, so rendering the same document twice gives two different files. Compare, cache or sign the bytes before the encryption, or with RC4-128
- **Deprecated:** RC4-128, which PDF 2.0 deprecates. It stays available for a reader that cannot open AES-256: `algorithm: 'rc4-128'` in Node.js and PHP, `algorithm='rc4-128'` in Python, `Algorithm = EncryptAlgorithm.Rc4128` in .NET

### Performance
- Performance improvements in layout and parsing: documents render faster, long ones most of all

### Command line
- `lpdf convert --data data.json` renders a document bound to data, as the SDKs do
- `lpdf convert --input notes.md --output notes.pdf` converts a Markdown file, with `--template` for a template of your own and `--data` for fields beside those of its front matter

### SDKs
- The builders have the new elements: `L.list()` and `L.li()`, `L.code()` and `L.codeSpan()`, and `L.markdown()` with `LMarkdown` for its styles, rules and content, in each language's case (`L.code_span()` and `LMarkdown.del_` in Python, `L.CodeSpan()` in .NET). The `data-` attributes and `checked` on an item come with them
- The encryption options take an `algorithm`, `aes-256` or `rc4-128`

### VS Code extension
- **Breaking:** the data of `invoice.xml` is found by name in `invoice.data.json`, no longer in `invoice.json`. Rename the file, or link it with **Lpdf: Link Data File...**
- **Lpdf: Preview PDF** on a `.md` file shows it as a PDF beside it, and **Export PDF** writes one. The preview follows an edit of the Markdown, its styles, its document and its images, and scrolls with the editor both ways, matching them at each heading
- **Lpdf: Link Markdown Styles...** offers three looks, Sans, Serif and Typewriter, and writes the one picked beside the file as `notes.styles.xml`, which the preview uses and the author edits. **Lpdf: Create Lpdf Document** writes a document for the file, A4 with a page number, where the page, a header and a footer are yours, and **Lpdf: Link Markdown File...** makes a `.md` file the body of a document with a `<markdown>`
- **Lpdf: Export Encrypted PDF...** asks for an owner password, an optional open password and the permissions, then writes the PDF encrypted. The passwords are asked for each time and never stored. The setting `lpdf.encryptionAlgorithm` picks `aes-256` (the default) or `rc4-128`
- Hover, autocomplete and validation follow the schema, so they cover the new elements and attributes

## v0.29.0 — 2026-10-23
### Tables
- `colspan="n"` on a `<td>` makes the cell as wide as its `n` columns and the gaps between them, so a subtotal label or a full-width heading can sit in a table without nesting one. The cells after it in the row start at the column after its last. A row whose cells span more columns than the table has is an error; a row with fewer leaves its last columns empty. It changes widths only: row heights and page breaks work as before
- `rowspan="n"` on a `<td>` makes the cell as tall as its `n` rows and the gaps between them, for a row-group label or a note that runs down the side. The rows under it leave its columns out, so their cells start at the first free columns. If the cell's content is taller than the rows are together, the last of them grows by the difference. The rows a cell spans stay on one page: the group moves to the next page whole when it does not fit, and one taller than a page is clipped at the page's end. A row with more cells than free columns, and a span that runs past the last row, are errors. A `<thead>` is one row and takes no `rowspan`
- `keep="with-next"` on a `<tr>` keeps the row on the same page as the row after it, so a line item is not left behind its total. A run of rows that each say `with-next`, and the row that ends it, move to the next page together when a page break would fall inside them. A run taller than a page breaks where its rows fit, as if it had no `keep`. Rows are never split, and a header is never left alone at the bottom of a page, with or without it

### Text
- Footnotes. A `<fn>` inside a `<text>` in the layout shows a small raised number at its place and puts its words at the bottom of the page where that number lands, under a short rule, in the order of the numbers. The engine numbers the notes, and the number stays with the word before it at the end of a line. A page with notes has less room for the text, so the line with the number moves to the next page, with its note, when the note does not fit. A note taller than a whole page is cut at the page. A note holds words and `<span>`s
- `footnote-counter` on the document or a `<section>` says where the numbers start over: `page` for every page, `section` for every section (the default), or `document` so that they run on through the document. A section's own value overrides the document's
- A `<fn>` is only for a `<text>` in the layout. In a `<text-at>`, a table or a `<region>` it is an error that says so

### Layout
- `<shape type="rect">`, `"circle"` or `"ellipse"` in the layout, for a status dot, a color swatch or a progress bar. It takes room in the flow as an `<img>` does, has no children, and is drawn centered in its box, which the parent's `align` places. A `rect` and an `ellipse` need a `width` and a `height`, a `circle` an `r`. `radius` rounds the corners of a `rect`. `fill`, `stroke` and `opacity` work as on a layer's shapes. A shape with no fill and no stroke draws nothing but keeps its box. A stroke is centered on the edge of the box, so half of it lies outside. To put a shape at a place on the page, use a `<rect>`, `<circle>` or `<ellipse>` in a `<layer>`

### Tokens
- A `height` row in the tokens, `xs` to `xxl`, so that `height="m"` works. Boxes, tables, `<img>`, `<shape>` and barcodes take a name from it, as well as a length. It is a row of its own, because the `width` row is a page-wide scale that gives no heights for a card or a row
- Aliases. `<aliases><alias name="caption" value="xs"/></aliases>` in the tokens gives a slot of the scale a name of your own. An attribute that takes a slot takes the name instead, from its own row: `font-size="caption"` is the text size `xs` and `gap="caption"` is the space `xs`. A name is lowercase letters, digits and `-`, starting with a letter, and not `xs` to `xxl`, `fill` or `full`; its value is a slot, not another alias. A border takes one too: `border="hairline primary"`
- **A name that is neither a slot nor an alias is an error from the engine, not from the schema.** The scale attributes accept any name now, so a typo such as `medum` is no longer flagged by validation against the schema; the engine reports it as an unknown name

### SDKs
- The four SDKs carry the new attributes and elements: `colspan` and `rowspan` on a cell, `keep` on a row, `footnote-counter` on a document and a section (with the values `page`, `section` and `document` as constants), a footnote builder and a shape builder (`L.fn()` and `L.shape()` in JavaScript)
- The tokens take `aliases`, a map from a name to a slot, and a `height` row

### VS Code extension
- Hover, autocomplete and validation follow the schema, so they cover the new elements, attributes and token rows

## v0.28.0 — 2026-10-19
### Text
- `max-lines` and `ellipsis` work on a `<text>` in the layout, as they do on `<text-at>`. `max-lines="2"` draws at most two lines of the wrapped text, whole lines only; the lines it drops take no room, and a text that splits across pages keeps the cap across them. With `ellipsis="true"` the last line drawn ends in dots. Without `max-lines` a text wraps as before
- `line-height` works on a `<text>` in the layout: a number, as a factor of the font size, or a name from the new `line-height` row of the tokens. The default is 1.2, which is what flow text always used, so a text without it looks the same. A text splits across pages by its own line height. `<text-at>` takes the token names too
- `color` on a `<column>`, `<row>`, `<grid>`, `<frame>` or `<td>` is the color of the text inside it. A text takes the first `color` it finds walking up its boxes, and the `text` color when none sets one. A text or a span with a color of its own keeps it
- `<layer>` takes `font`, `font-size` and `color`: the defaults of the `<text-at>` in it, which keeps what it sets itself

### Boxes and fills
- `opacity` on a `<column>`, `<row>`, `<grid>`, `<frame>` or `<td>` fades the box and everything in it as one, so children that overlap don't show through each other. Boxes nest: a box at 0.5 inside one at 0.5 draws at 25%. At 0 it draws nothing. A box that splits across pages is faded on each page
- `shadow="2pt 3pt #000000 0.15"` draws a drop shadow under a box, or under a layer's `<rect>`, `<circle>` or `<ellipse>`: the offset across and down, a color, and an optional opacity from 0 to 1. It is a hard shadow, with no blur, in the shape of the element, rounded corners included. A box with no background is see-through, so its shadow shows only outside it. The shadow takes no room in the layout
- Gradients. A `<gradients>` block in the tokens defines linear and radial gradients by name: two colors with `from` and `to`, or any number of `<stop offset="…" color="…"/>`, and an `angle` for a linear one (0° runs top to bottom, 90° left to right). A gradient is a fill: `background="gradient:name"` on a box, a table, a `<thead>`, a `<tr>`, a section or the document, and `fill="gradient:name"` on a layer's `<rect>`, `<circle>`, `<ellipse>` and `<path>`. It spans the element it fills, and a box that splits across pages has it on each page. A gradient as a text `color`, a `stroke` or a border is an error that says so

### Images
- **An `<img>` with `padding`, `background`, `border` or `radius` is drawn as a box around its picture.** They were accepted and ignored until now, so an image that set one looks different. `width` and `height` size the picture, and the box is larger by the padding. The border is drawn on the edge of the box and takes no room. `radius` rounds the box and clips the picture to rounded corners, which follow the inside of the box. With no box, `radius` alone clips the picture. With none of the four, an image is drawn as before
- `width="fill"` on an `<img>` makes it as wide as the room it has, in a column, a row (shared with other `fill` children) or a table cell, and its height follows its proportions. A `height` limits it. It stayed at its natural size until now

### Page headers and regions
- Running headers. A `<text capture="chapter">` in the flow remembers its text, and a `<text capture-ref="chapter"/>` in a `<region>` shows the value for the page it is on: the new value on the page where the heading appears, the latest earlier value on a page with none, and `capture-fallback` before any. `capture-mode="first"` or `"last"` (the default) picks between several on one page, so a dictionary's header can read "Abacus – Adrift". A header always keeps room for its lines, one or `max-lines`. A table header that repeats on each page it continues on captures once, on the page it starts
- A `<region>` is drawn at the edge its `pin` names, wherever it is written. **A `<region pin="bottom">` written before the flow was drawn at the top**; it is drawn at the bottom now, so a document that wrote its footer first gets its footer where it asked. Regions on one edge stack in the order written

### Code generation
- The code generated from an XML document, in the VS Code command and in the code tabs of lpdf.io, keeps the space beside a span: `['See the ', L.span(…), ' for details.']`. It trimmed the strings, so the code read "See thedocumentationfor details." and no longer rendered the PDF of its XML

### SDKs
- The attribute classes of all four SDKs carry the new attributes: `max-lines`, `ellipsis` and `line-height` on text, `color`, `opacity` and `shadow` on boxes, `font`, `font-size` and `color` on layers, `capture`, `capture-ref`, `capture-mode` and `capture-fallback` on text. `background` and `fill` take `gradient:name`
- The tokens take `gradients`, a map from a gradient's name to its `type`, `from`, `to` and `angle`, with its `stops` as a list of `{ offset, color }`, and a `line-height` row

### VS Code extension
- Hover, autocomplete and validation follow the schema, so they cover the new attributes and token rows
- The preview no longer asks where to save a PDF when another file is selected after a document with form fields, such as one with `<field>` elements

## v0.27.0 — 2026-10-18
### Layers
- **Breaking:** `<canvas>` is removed, and layers go directly in the section. Layers before the section's `<layout>` paint under it, and layers after it paint over it, so one section can draw both under and over its flow. A document that uses `<canvas>`, or `"type": "canvas"` in a JSON tree, fails with an error that says its layers go directly in the section
- **Breaking:** a section takes at most one `<layout>`. A second one was joined to the first, and now fails with an error
- **Breaking:** text and images in a layer are `<text-at>` and `<img-at>`, and `<text>` or `<img>` in a layer fails with an error that names the new element. They are the layout's own text and images, placed at `x` and `y`: a `<text-at>` draws its spans and fills in `{page}` and `{pages}`, which count within the section
- **Breaking:** `w` and `h` are now `width` and `height` on `<rect>`, `<text-at>` and `<img-at>`. Circles and ellipses lose `cx` and `cy`: `x` and `y` place their box, as for a `<rect>`, and `anchor` attaches the box's matching point. Each old attribute fails with an error that names its replacement
- **Breaking:** `opacity` is set on `<layer>` only. On a shape or text in a layer it is an error: to fade one element, put it in a layer of its own. A shape's own opacity was ignored until now
- Text in a layer has the same defaults as the layout's: the document's font or Helvetica, 11pt and the `text` colour (`#1a1a1a` unless the document redefines it). It was Helvetica, 12pt and black whatever the document set, so layer text without a font, size or colour of its own now looks different
- `<text-at>` is one line by default. With `width`, a longer line is cut off at the width, or ends in an ellipsis with `ellipsis="true"`, and `max-lines` wraps the text within the width, drawing whole lines only. `line-height` sets the distance between lines, 1.2 times the font size by default
- `<barcode-at>` places a barcode in a layer
- `data-if` and `data-if-not` work on `<layer>`, `<text-at>`, `<img-at>` and `<barcode-at>`, and `data-value` fills in a `<text-at>` or a `<barcode-at>`
- A layer with an `opacity` below 1 is faded as one: shapes that overlap inside it no longer show through each other
- A layer at `opacity="0"` draws nothing. It was drawn at full strength

### Layout
- **Breaking:** `margin` moves from `<document>` and `<section>` to `<layout>`, since only the flow uses it: layers measure from the page edges. It now defaults to 36pt, where it was 0, so a layout without a margin gets one: set `margin="0"` on it to keep the old pages. `margin` on a document or a section fails with an error that says it goes on `<layout>`
- **Breaking:** barcodes lose `size`, in the flow and in layers: a QR code takes `width` or `height`. A barcode's printed digits (`hrt`) now sit inside its height, where they added 12pt below it: add 12pt to `height` to keep the bars as tall. `size` fails with an error that names its replacement
- Images and barcodes keep their proportions, in the flow and in layers. Given `width` or `height`, the other follows: an image's own proportions, a square for a QR code, the standard symbol's for an EAN-13, and the bars at a default bar width for a Code 128. Given both, they are a maximum: the image or barcode takes the largest size that fits, and its box becomes that size, so `anchor` in a layer and the parent's `align` in the flow place the image itself. One that was stretched to both now comes out smaller in one direction, which can move what follows it. For slots of the same size, such as a row of logos, put each in a `<frame>` of that size

### SDKs
- **Breaking:** `L.canvas` is removed, and `L.section` takes layers and one `L.layout`. A layer's text, images and barcodes are `textAt`, `imgAt` and `barcodeAt` (`TextAt`, `ImgAt` and `BarcodeAt` in .NET, `text_at`, `img_at` and `barcode_at` in Python), with `TextAtAttr`, `ImgAtAttr` and `BarcodeAtAttr`
- **Breaking:** `margin` leaves `DocumentAttr` and `SectionAttr`, and `L.layout` takes it in a `LayoutAttr`
- **Breaking:** the attribute classes follow the schema: `width` and `height` in place of `w` and `h`, no `cx` or `cy` on circles and ellipses, no `size` on barcodes, and `opacity` on layers only
- **Breaking:** the strings and spans of a text are read as XML reads them, so a space falls between two of them only where a string has one: `["Total: ", L.span(…)]` reads "Total: 5", and `["Total:", L.span(…)]` now reads "Total:5". A text and the XML written from it render the same PDF
- A document built with the `L` builder uses the document's `font`, as its XML does. It was always Helvetica

### VS Code extension
- Hover, autocomplete and validation cover layers in the section, `text-at`, `img-at` and `barcode-at`, and `margin` on the layout, and the document templates use them

## v0.26.0 — 2026-10-16
### Layout
- **Breaking:** `<stack>` is now `<column>`, and `<cluster>` is now `<row>`, so each name says which way it lays out. Both work exactly as before, with the same attributes. A document that uses an old name fails with an error that names the new one, such as `<stack> at line 4, col 9: renamed to <column>`, and so does `"type": "stack"` in a JSON tree
- **Breaking:** `<flank>` and `<split>` are removed, with their `end` and `equal` attributes, since a row now does what each did. `<flank>` becomes a `<row>` whose last child has `width="fill"` (its first child, for `end="true"`). `<split>` becomes `<row justify="between">`, and `<split equal="true">` a `<row>` with `width="fill"` on both children. A converted document renders the same PDF, except where a split's second child was wider than the space left: a row moves it to the next line, so give it `width="fill"`. A document that still uses either element fails with an error that says what to write instead
- `width="fill"` on a child of a row takes the width its line leaves after the other children, shared equally when several on the line use it. A fill child never moves to the next line. In a column it takes the full width
- `justify="between"` on a row puts each line's first child at the left edge, its last at the right, and the others evenly between

### SDKs
- **Breaking:** the `L` builder's `stack` and `cluster` are now `column` and `row`, with `ColumnAttr` and `RowAttr` in place of `StackAttr` and `ClusterAttr`. `flank` and `split` are removed, with `FlankAttr` and `SplitAttr`: use `row` with `width` set to `fill` or `justify` set to `between`, as under Layout

### VS Code extension
- Autocomplete and validation cover `column`, `row`, `width="fill"` and `justify="between"`, and the document templates use them

## v0.25.0 — 2026-10-11
### Documents
- Bookmarks: `<bookmark>` adds an entry to the PDF's outline, the viewer's bookmark panel, nested by `level` (1 to 6). It marks the element that follows it, and directly inside a section it marks the section's first page
- Links within the document: `href="#id"` on `<link>` and `<span>` jumps to the bookmark with that id
- A table of contents: `<section type="toc">` is laid out after the other sections, with the data `$toc`, one entry per bookmark with its label, level and page number. Entries are indented by level with `toc-indent-step` (12pt by default), and `href="#"` inside an entry links to its bookmark

### Layout
- `widows` and `orphans` on `<text>`: the fewest lines, 1 to 10, that a paragraph split across pages may leave at the top of the next page or at the bottom of the first
- Both default to 2, so some documents break pages differently than in v0.24.0: a split paragraph keeps at least two lines on each page where it can. `widows="1"` and `orphans="1"` turn this off

### SDKs
- The `L` builder has a `bookmark` element, the section attributes `type` and `tocIndentStep` with a `SectionType` constant, and `widows` and `orphans` on text

### VS Code extension
- Autocomplete and validation cover bookmarks, the table of contents section, and `widows` and `orphans`

## v0.24.0 — 2026-10-05
The first public release of Lpdf.

Lpdf turns an XML document, or the same structure built in code, into a PDF. The engine is written in Rust and runs inside your own process: it makes no network calls, and the same input gives the same PDF in every SDK.

Lpdf is at 0.x, so the XML format and the APIs can still change between minor versions. When they do, breaking changes come first in these notes.

### Documents
- An XML format with a published schema (`lpdf.xsd`), for validation and editor autocomplete
- Sections, each with its own page size (A3, A4, A5, Letter, Legal or custom), orientation, margins and background
- Automatic pagination
- Headers and footers at the top or bottom of the page: on every page, the first, the last, odd or even pages, or a page range, with `{page}` and `{pages}` for page numbers
- Document metadata: title, author, subject, keywords and creator

### Layout
- Layout elements: `stack` (vertical), `flank` (one side fills, the other fits), `split` (proportional columns), `cluster` (wrapping row), `grid` (up to 12 columns) and `frame` (a centred box)
- Padding, gaps, backgrounds, borders and rounded corners on every layout element
- Text aligned left, centre, right or justified, with inline runs that set their own font, colour, underline, strikethrough or link
- Tables with `fr`, `pt` and `%` columns, striped rows, and a header row that repeats on every page
- Images: JPEG and PNG, including transparency
- Dividers, and links around any content
- Barcodes: QR, Code 128 and EAN-13
- Fillable form fields: text, checkbox, dropdown, radio button and button

### Canvas
- Drawing at exact positions, above or below the layout: rectangles, circles, ellipses, lines, paths, text and images
- Positions by coordinates, or by one of nine anchor points plus an offset
- Layers per page or page range, with opacity and transforms

### Styling
- Design tokens: define spacing, borders, radii, widths, text sizes and colours once, then use their names everywhere
- The 14 standard PDF fonts built in, plus custom TrueType and OpenType fonts, embedded with only the glyphs the document uses

### Data
- Bind JSON data to a document: `data-value` fills in text, `data-source` repeats an element for each item in a list, and `data-if` / `data-if-not` show or hide it

### Security
- Password protection and permissions (printing, copying, editing, form filling and more), set on the engine in every SDK, with RC4-128 encryption

Versions before v0.24.0 were pre-release builds used to set up publishing, and have no release notes.
