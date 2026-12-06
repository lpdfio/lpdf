# Data binding

How an XML template takes its values from data: `data-value`, `data-source`, `data-if`, the attributes from data, and bulk records.

## Data Binding

Bind JSON data to layout elements using these attributes. Layers take some of them too (see [Data in a layer](layers.md#data-in-a-layer)).

| Attribute | Effect |
|---|---|
| `data-value="dot.path"` | Replace the words of a `text`, `code` or `text-at`, the data of a `barcode` or `barcode-at`, the number of a chart's `value`, or the Markdown of a `markdown-content`, with the value at the path. No other element takes it: on a `column` or an `img` it is an error |
| `data-source="dot.path"` | Repeat an element of the layout once per item in the array at the path; a `region` and a `bookmark` take none |
| `data-if="dot.path"` | Render only when the value at the path is truthy: an element of the layout but a `region` or a `bookmark`, a layer, and a `text-at`, `img-at` or `barcode-at` |
| `data-if-not="dot.path"` | Render only when the value at the path is falsy, on the same elements as `data-if` |
| `data-href="dot.path"` | Set `href` of a `link` from the data |
| `data-name="dot.path"` | Pick the image of an `img` or `img-at` from the data, among the images declared in `assets` |
| `data-color="dot.path"` | Set `color` of a `text`, `text-at`, box (`column`, `row`, `grid`, `list`, `li`, `frame`, `code`, `td`), `divider`, `barcode`, `barcode-at`, or a chart's `series` or `category` |
| `data-background="dot.path"` | Set `background` of a box or a `barcode` / `barcode-at` |
| `data-fill="dot.path"` | Set `fill` of a `shape` |
| `data-label="dot.path"` | Set `label` of a chart's `series` or `category`, from a string or a number |
| `data-hole-text="dot.path"` | Set `hole-text` of a donut chart, from a string |

An element takes only the data attributes this table gives it. Any other name that starts with `data-`, such as a misspelt `data-vlaue`, is an error that names it and lists the data attributes the element takes. The shapes of a layer, a `region`, a `bookmark`, and a `span`, `fn` or `code-span` inside a text take none.

```xml
<!-- scalar binding -->
<text data-value="invoice.number">INV-0000</text>

<!-- loop over an array -->
<column data-source="items" gap="xs">
    <row>
        <text data-value="description">Item name</text>
        <text data-value="amount" width="fill" align="right">$0.00</text>
    </row>
</column>

<!-- conditional rendering -->
<frame data-if="customer.isPremium" background="#ffd700" padding="xs">
    <text align="center">★ Premium Customer</text>
</frame>
<frame data-if-not="customer.isPremium" background="#f0f0f0" padding="xs">
    <text align="center">Standard Customer</text>
</frame>
```

**Attributes from data** (`data-href`, `data-name`, `data-color`, `data-background`, `data-fill`, `data-label`) take the same paths, loop scopes, `/` and `../` as `data-value`. The attribute without `data-` is the fallback: it stays when no data is passed, when the path has no value and when the value is an empty string, so `link` still needs `href` and `img` still needs `name`. A value must be a string (`data-label` takes a number too) and is checked like the attribute is (a colour in any form, hex, `cmyk()`, `rgb()` or `hsl()`, or a `colors` token for `data-color`; also `gradient:name` for `data-background` and `data-fill`); a number, an object, a bad color or an image that is not declared in `assets` is an error that names the attribute and the path. `data-name` picks among images the caller declared and loaded: it can't bring a new one, so declare and load one for each image the data may name. A `span` and a table of contents section take none of them.

```xml
<column data-source="products" gap="s">
    <link href="https://example.com" data-href="url">
        <row gap="s">
            <img name="photo" data-name="image" width="48pt"/>
            <text data-value="name" data-color="statusColor" color="#333333">Product</text>
        </row>
    </link>
    <shape type="rect" width="60pt" height="6pt" fill="#999999" data-fill="statusColor"/>
</column>
```

### Bulk records

For tens of thousands of records and more (ledgers, logs, audit exports, label sheets), put `bulk="true"` on the `table`, `list`, `grid` or `column` whose child has `data-source`. Without it, `data-source` copies the element once per record and the engine holds every copy until the PDF is written: 240,000 table rows run past the default 5 s and 1,024 MB. With it, the child is a template, the records stay as data and are laid out a page at a time: the same rows render in about 3 s within the defaults. Reach for `bulk` before raising the limits.

```xml
<text font-size="l" bold="true">Ledger 2026</text>
<table cols="80pt 5fr 2fr" stripe="#f2f5f9" bulk="true">
    <thead background="#1763cf">
        <td padding="s"><text bold="true" color="#ffffff">Date</text></td>
        <td padding="s"><text bold="true" color="#ffffff">Description</text></td>
        <td padding="s"><text bold="true" color="#ffffff" align="right">Amount</text></td>
    </thead>
    <tr data-source="entries">
        <td padding="s"><text data-value="date">2026-01-04</text></td>
        <td padding="s"><text data-value="description" max-lines="2" ellipsis="true">Office supplies</text></td>
        <td padding="s"><text align="right" data-value="amount">$120.00</text></td>
    </tr>
</table>
<text align="right" bold="true" data-value="total">$0.00</text>
```

A record is a `tr` of a table (a row of cells, each with one text or none), an `li` of a list (texts; a number list numbers on from the items before it), the child of a grid (a text, or a column of texts, such as a label) or a `text` of a column. The header row repeats, stripes run on, `{pages}` prints the total on every page, and without data the template renders once.

The rules, each an error that names it when broken (`<column> at line 12, col 5: a bulk column holds plain words: its repeated text holds a span`):

- **The container** sits directly in a section's `<layout>` (not in a column, row, cell, region or another container), has no `data-source` of its own and exactly one child with it, has no `height`, sets a table's `cols` in `fr`, a length or `%` (no `auto`), and has no `paginate`, nor has anything in it. Its other children (header row, total row, an item before the records) keep the record's rules.
- **A record** holds only text, one level deep: no image, barcode, shape, code, row, list, table or grid, and in a table one text a cell. Plain words: no `span`, link, bookmark, footnote or reference inside. No `widows` or `orphans`, no `rowspan`, no `keep` on a row, no `data-source` inside. `data-if` and `data-if-not` are fine, and so is everything that only paints (padding, borders, backgrounds, stripes, `colspan`, a text's font, size, colour, alignment).
- **A text without `max-lines`** holds one line and ends in "…"; set `max-lines` for more.
- **The document** has no table of contents, no reference to a bookmark, no `pdfua` and no `pdfa` of level a, and a section in columns keeps `column-fill="auto"`, the default.

A record never splits across pages. The pages are those of the same document without `bulk`, except where a page ends inside a list item (between its texts) or inside a text of four lines or more: there the record moves whole to the next page. Table rows and grid rows never split either way.

The builders' `TableAttr`, `ListAttr`, `GridAttr` and `ColumnAttr` have `bulk`, as every attribute of the schema, but a tree built with `L` has no `data-source`, so it fails with `column: a bulk column repeats one text with data-source: it has none`. Bulk is for XML templates rendered with `data`.
