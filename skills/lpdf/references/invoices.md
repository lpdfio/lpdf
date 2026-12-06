# Factur-X and ZUGFeRD e-invoices

An invoice PDF that carries its EN 16931 XML: written by hand, or made from the invoice XML the caller already has.

## Factur-X e-invoices

Factur-X, ZUGFeRD in Germany, is a hybrid e-invoice that France and Germany accept: a PDF/A-3 whose pages are the invoice people read, carrying the same invoice as EN 16931 XML (CII) for accounting software. The engine writes it as Factur-X 1.09.2 / ZUGFeRD 2.5.2 describe it. **The file name is the switch**: in a document whose `<output>` has `pdfa="3a"`, `"3b"` or `"3u"`, an attachment named `factur-x.xml`, or `xrechnung.xml` for the XRECHNUNG profile, is the invoice. No other attribute turns it on. The caller's software writes the XML; the engine attaches it as given.

```xml
<lpdf version="1">
  <assets>
    <font name="body" src="fonts/Inter-Regular.ttf"/>
  </assets>
  <document font="body">
    <meta title="Invoice 2026-0412" author="Northwind Paper SAS"/>
    <output pdfa="3b"/>
    <attachments>
      <file name="factur-x.xml" src="data/invoice-2026-0412.xml"/>
    </attachments>
    <section>
      <layout margin="48pt"><text>Invoice 2026-0412</text></layout>
    </section>
  </document>
</lpdf>
```

- **The profile comes from BT-24** of the XML: `ram:ID` of `rsm:ExchangedDocumentContext` / `ram:GuidelineSpecifiedDocumentContextParameter`, matched by namespace (any prefix), spaces around it trimmed. `urn:factur-x.eu:1p0:minimum` is MINIMUM, `urn:factur-x.eu:1p0:basicwl` BASIC WL, `urn:cen.eu:en16931:2017#compliant#urn:factur-x.eu:1p0:basic` BASIC, `urn:cen.eu:en16931:2017` EN 16931, `urn:cen.eu:en16931:2017#conformant#urn:factur-x.eu:1p0:extended` EXTENDED, and a value that ends in `xrechnung_<version>` (such as `…:kosit:xrechnung_3.0`) XRECHNUNG. For an invoice, BASIC or fuller: the spec notes that MINIMUM and BASIC WL are not invoices under German fiscal law, and stop being compliant invoices in France once its B2B reform is fully in place (2028); they suit a PDF whose pages are the invoice, with the XML as a booking aid.
- **What the file gets:** PDF/A-3 with all of [PDF/A](standards.md#pdfa), and in the XMP the Factur-X extension schema and `fx:DocumentType` `INVOICE`, `fx:DocumentFileName` the file's name, `fx:Version` `1.0` (for XRECHNUNG the XRechnung version of BT-24, such as `3.0`), `fx:ConformanceLevel` the profile.
- **Defaults of the invoice file, when the document leaves them out:** `mime` `text/xml`; `relationship` `data` for MINIMUM and BASIC WL (the pages hold more than the XML), `alternative` for the others, which France and Germany both allow. What the document writes is written as given: France also allows `source` or `data` for BASIC to EXTENDED; Germany only `alternative`.
- **The invoice's content is the caller's to check:** the engine reads BT-24 and nothing else, no EN 16931 rules, whose code lists change twice a year. Check the XML with the Factur-X package's XSD and Schematron (FNFE-MPE, FeRD), or the whole PDF with the Mustang CLI: `java -jar Mustang-CLI.jar --action validate --source invoice.pdf`. Lpdf's CI checks an invoice of each profile with the Mustang CLI.
- **Other attachments** are carried as declared. The spec lists PDF, TXT, GIF, TIFF, JPG, CSV, XML, JSON, XLS, XLSX and ODS for them, though its own XRECHNUNG sample attaches PNG files. `factur-xubl.xml` and `factur-xedifact.edi` (the invoice in UBL and EDIFACT) are ordinary attachments.
- **`facturx-strict="true"`** on `<output>`, off by default, refuses what the spec doesn't allow: an invoice `mime` other than `text/xml`, an invoice `relationship` its profile doesn't allow (`data` for MINIMUM and BASIC WL; `alternative`, `source` or `data` for BASIC, EN 16931, EXTENDED; `alternative` for XRECHNUNG), and another file with no `mime` or a type not of a listed format. It does nothing in a document without the invoice file.
- **Errors, each saying what to change:** the invoice file in a document without `pdfa="3a"`, `"3b"` or `"3u"` (rename it if it isn't the invoice); XML that doesn't parse or isn't UTF-8; a BT-24 that is missing or names no profile; `factur-x.xml` beside `xrechnung.xml`; and with `facturx-strict` its three refusals. The [PDF/A](standards.md#pdfa) errors apply too.

```typescript
// Node: the XML is loaded as any attachment is, and the render gives the date
const pdf = await L.engine().loadFile('factur-x.xml', readFileSync('data/invoice-2026-0412.xml'))
    .render(xml, { createdOn: new Date().toISOString() })
L.document({ font: 'body', output: { pdfa: '3b', facturxStrict: true }, attachments: [{ name: 'factur-x.xml' }] }, [...])
```

```csharp
// .NET: Factur-X keeps its capital X, as PDF/A does in PdfA
engine.LoadFile("factur-x.xml", File.ReadAllBytes("data/invoice-2026-0412.xml"));
L.Document(new DocumentAttr(Font: "body", Output: new DocumentOutput(PdfA: "3b", FacturXStrict: true),
    Attachments: [new FileAttr { Name = "factur-x.xml" }]), [...])
```

```php
// PHP
L::document(new DocumentAttr(font: 'body', output: new DocumentOutput(pdfa: '3b', facturxStrict: true),
    attachments: [new FileAttr(name: 'factur-x.xml')]), [...])
```

```python
# Python
L.document(DocumentAttr(font="body", output=DocumentOutput(pdfa="3b", facturx_strict=True),
    attachments=[FileAttr(name="factur-x.xml")]), [...])
```

```java
// Java
engine.loadFile("factur-x.xml", Files.readAllBytes(Path.of("data/invoice-2026-0412.xml")));
L.document(new DocumentAttr().font("body").output(new DocumentOutput().pdfa("3b").facturxStrict(true))
    .attachments(List.of(new FileAttr().name("factur-x.xml"))), List.of(...))
```

- The spec recommends PDF/A-3a, the tagged level, for accessibility: `pdfa="3a"`, with `pdfua="1"` beside it for a file a screen reader can use (see [PDF/A](standards.md#pdfa), level a).
- Not written: the legacy ZUGFeRD 2.0 metadata (`zf:`, `zugferd-invoice.xml`), and document types other than an invoice (`order-x.xml`).

## Factur-X / ZUGFeRD from the invoice XML

`LCrossIndustryInvoice`, beside `L` in each SDK, makes the Factur-X / ZUGFeRD invoice PDF from an invoice's EN 16931 XML (a Cross Industry Invoice) that the caller already has, from the accounting software or an e-invoice library. Lpdf reads the XML and never writes it. `generatePdf` reads the values through an invoice map, binds them into an XML template under the map's prefix (`invoice:seller.name`) beside the caller's `data`, makes the file PDF/A-3 (3b, or the template's 3a or 3u) and attaches the XML as `factur-x.xml`, or `xrechnung.xml` for XRECHNUNG. The template says only how the invoice looks: no `<output>` level is needed, and it declares no invoice file. A template rendered with no invoice, as the VS Code preview renders it, shows its own text for its `invoice:` paths.

```typescript
// Node
import { L, LCrossIndustryInvoice } from '@lpdfio/lpdf'
const pdf = await LCrossIndustryInvoice.generatePdf(L.engine(), template, {
    invoiceXml: readFileSync('in/invoice-2026-0412.xml'),        // required: read, and attached byte for byte
    invoiceMap,                                                 // optional: the default map without it
    format: { date: (value) => new Date(value).toLocaleDateString('de-DE'), code: (value, entryName) => value },
    data: { note: 'Thank you' },                                // bound without a prefix: data-value="note"
    createdOn: new Date().toISOString(),                        // required: PDF/A needs it
})
const invoiceData = LCrossIndustryInvoice.extractInvoiceData(invoiceXml, { invoiceMap, format })   // plain data, no engine
const map = LCrossIndustryInvoice.defaultInvoiceMap()          // the default map as XML text
const pdf2 = await LCrossIndustryInvoice.generatePdf(L.engine(), L.document(...), { invoiceXml, createdOn })   // built in code
```

```csharp
// .NET: GeneratePdfOptions and InvoiceFormat; ExtractInvoiceData returns a JsonObject
var pdf = LCrossIndustryInvoice.GeneratePdf(engine, template, new() { InvoiceXml = File.ReadAllBytes("invoice.xml"), Data = new { note = "Thank you" }, CreatedOn = DateTimeOffset.Now.ToString("o") });
var invoiceData = LCrossIndustryInvoice.ExtractInvoiceData(invoiceXml, new() { Format = new InvoiceFormat { Date = (value, _) => value } });
```

```php
// PHP: GeneratePdfOptions and InvoiceFormat in Lpdf\Engine; extractInvoiceData returns an array
$pdf = LCrossIndustryInvoice::generatePdf(L::engine(), $template, new GeneratePdfOptions(invoiceXml: file_get_contents('invoice.xml'), createdOn: date('c'), data: ['note' => 'Thank you']));
$invoiceData = LCrossIndustryInvoice::extractInvoiceData($invoiceXml, new ExtractInvoiceDataOptions(format: new InvoiceFormat(date: fn (string $value) => $value)));
```

```python
# Python: keyword arguments; extract_invoice_data returns a dict
from lpdf import InvoiceFormat, L, LCrossIndustryInvoice
pdf = LCrossIndustryInvoice.generate_pdf(L.engine(), template, invoice_xml=invoice_xml, data={"note": "Thank you"}, created_on=created_on)
invoice_data = LCrossIndustryInvoice.extract_invoice_data(invoice_xml, format=InvoiceFormat(date=lambda value, _: value))
```

```java
// Java: GeneratePdfOptions and InvoiceFormat; extractInvoiceData returns maps and lists
byte[] pdf = LCrossIndustryInvoice.generatePdf(engine, template, new GeneratePdfOptions().invoiceXml(invoiceXml).data(Map.of("note", "Thank you")).createdOn(Instant.now().toString()));
Map<String, Object> invoiceData = LCrossIndustryInvoice.extractInvoiceData(invoiceXml, new ExtractInvoiceDataOptions().format(new InvoiceFormat().date((value, name) -> value)));
```

Java and .NET read a template's font `src` only through the engine's `srcFallback` / `SrcFallback`, and PDF/A refuses a font that isn't embedded: set it, or load the font.

- **The map** is an XML document, `<cross-industry-invoice-map prefix="invoice">` of `<value>`, `<group>` and `<list>` entries, each with `name` and `path`, and `type` (`date`, `amount`, `code`) and `required` on a value (`required` on a group or list too). A value is a field, a group an object, a list an array of objects, all text; a list holds values only. A value the invoice lacks is absent, a list with no items is empty. A map given takes over whole. The default map has the values EN 16931 numbers but the parties' identifiers BT-29, BT-46, BT-60 and BT-71, what a line may hold several of, and an attached file's content, most common first, under the prefix `invoice`: `number`, `typeCode`, `issued`, `seller.name`, `seller.vatId`, `seller.contacts[]`, `buyer.*`, `lines[]` (`name`, `quantity`, `unit`, `unitPrice`, `vatRate`, `net`, `parentId`, `status`…), `taxes[]`, `totals` (`currency`, `net`, `vat`, `vatInTaxCurrency`, `gross`, `due`…), `paymentTerms[]`, `payment.means[]`, `delivery`, `allowanceCharges[]` and more; the docs page *The default invoice map* lists them all. It leaves out what a line may hold several of (its notes, allowances, classifications…), the parties' identifiers (BT-29, BT-46, BT-60, BT-71) and an attached file's content (BT-125).
- **Paths** are elements with the prefixes `rsm:`, `ram:`, `udt:`, `qdt:` from the entry around, an attribute at the end (`/@unitCode`), and one test in `[ ]` on an attribute or a child's text against fixed text (`[@schemeID='VA']`, `[ram:TypeCode='VAT']`) or another value of the group (`[@currencyID=ram:InvoiceCurrencyCode]`). Nothing else: not XPath. Each path is checked against FeRD's EXTENDED schema before the invoice is read, and a `<value>` whose path may repeat and that no test narrows is an error.
- **`format`** gets each typed value in its normal form (a date `2026-10-31`, an amount and a code as written) and the entry's full name without prefix or item number (`lines.unit`), and returns the text. Lpdf has no words for codes.
- **Refused, each with an error that names it:** the map's form or a path the schema lacks; a template's `invoice:` path the map lacks (`'sellr' is not in the map`) or another prefix; MINIMUM and BASIC WL (their XML is only a booking aid); an invoice that isn't a Cross Industry Invoice, isn't UTF-8 or well-formed, has a DTD or more than 2,000,000 nodes; a required value it lacks; a value that finds several; a PDF/A level other than 3a, 3b or 3u, `encrypt`, `pdfx`, and a document that declares `factur-x.xml` itself. The invoice's content is not validated: use the Mustang CLI or the KoSIT validator.
