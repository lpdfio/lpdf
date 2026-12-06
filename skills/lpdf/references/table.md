# Tables

The `<table>` element: columns, header rows, rows from data, borders, stripes and page breaks.

## `<table>` — tabular data

Column widths are defined in `cols` using `fr`, a length (`pt`, `mm` or `in`), `%` or `auto`. A number with no unit is a share, as `fr`, and an entry that is none of these (`40cm`) is an error that names it. An `auto` column takes the width its cells need on one line, and the `auto` columns share what the fixed and `%` columns leave, in proportion to what they need; when they do not fit, each keeps its longest word, then the longest are cut and a short column keeps its width (`cols="auto 90pt 60pt"`, `cols="auto 40mm"`; `auto` beside `fr` is an error). A table split across pages keeps the widths of its first page.

```xml
<table cols="2fr 1fr 100pt" border="s #ddd" stripe="#f5f7fa">
    <thead background="primary">
        <td padding="s"><text color="#fff" font="heading">Description</text></td>
        <td padding="s"><text color="#fff" font="heading">Qty</text></td>
        <td padding="s"><text color="#fff" font="heading" align="right">Price</text></td>
    </thead>
    <tr>
        <td padding="s"><text>Consulting</text></td>
        <td padding="s"><text>3</text></td>
        <td padding="s"><text align="right">$300</text></td>
    </tr>
</table>
```

`stripe` is the background of every other row below the header. `head-border` is the line under the header row and `row-border` the line under each of the other rows, each as thickness and colour like `border` (`head-border="xs line" row-border="xs line-muted"`; the `line` and `line-muted` colour tokens are for lines); `none` turns `stripe` or a line off. A line stops where a cell spans on into the next row.

The space inside a cell is the `<td>`'s `padding`. A `padding` on the `<table>` is space around the whole table, outside the cells and their borders, as on any box.

`<td>` supports all BoxAttrs (`color`, `opacity` and `shadow` included) plus `align` (`start|center|end`), `valign` (`top|middle|bottom`), `colspan` and `rowspan` (see below).  
`<thead>` is repeated at the top of each new page automatically, and a `capture` in it records once, on the page where the table starts (see [Running headers](document.md#running-headers)). The `background` of the table, a `thead` and a `tr` is a colour or `gradient:name`.

A table breaks only between rows, and never leaves its `thead` alone at the bottom of a page. `keep="with-next"` on a `<tr>` keeps it on the same page as the row after it: use it on a group heading, and on the rows above a total. A run of rows that each say `with-next`, with the row that ends it, moves to the next page together, under the repeated `thead`, when a page break would fall inside it. A run taller than a page breaks between its rows as if it had no `keep`, and `keep` on the last row of a table does nothing.

```xml
<tr keep="with-next" background="#f5f7fa"><td><text bold="true">Design</text></td></tr>
<tr><td><text>Wireframes</text></td><td><text>12</text></td><td><text align="right">$2,400</text></td></tr>
```

`colspan="n"` on a `<td>` makes the cell span `n` columns: as wide as them and the gaps between them, with the cells after it in the row starting at the column after its last. Use it for a heading across the table and for a label before a total. A cell without it takes one column. A row whose cells span more columns than `cols` names is an error, so count the cells without a `colspan` too; a row with fewer leaves its last columns empty. It changes widths only, so row heights, page breaks, `keep` and the repeated `thead` work as before, and a `border` draws no line inside a spanning cell. In the builders it is `TdAttr` `colspan`, a whole number: `colspan: 3`, `Colspan = 3`, `colspan=3`.

```xml
<table cols="3fr 1fr 1fr" border="s #ddd">
    <tr background="#f5f7fa"><td colspan="3"><text bold="true">Design</text></td></tr>
    <tr><td><text>Wireframes</text></td><td><text align="right">12</text></td><td><text align="right">$2,400</text></td></tr>
    <tr><td colspan="2"><text align="right">Total due</text></td><td><text align="right">$2,400</text></td></tr>
</table>
```

`rowspan="n"` on a `<td>` makes the cell span `n` rows: as tall as them and the gaps between them. The rows under it **leave its columns out**: their cells start at the first free columns, so a row under a span has fewer cells than the table has columns, and a row with a cell too many for the free columns is an error, as is a `colspan` that no free columns are wide enough for, a span that runs past the last row of the table, and a `rowspan` on a `<thead>` (one row). A cell can have a `colspan` and a `rowspan` at once. A spanning cell taller than its rows makes the last of them grow, and one shorter is stretched to them. The rows a cell spans stay on one page: they move to the next page together when they don't fit, and a `border` draws no line across the cell. Spans are checked before data binds, so don't put a `rowspan` in a `data-source` row unless the rows under it are written out. In the builders it is `TdAttr` `rowspan`, a whole number like `colspan`.

```xml
<table cols="1fr 2fr 2fr 4fr" border="s #ddd">
    <tr>
        <td rowspan="3"><text bold="true">Q1</text></td>
        <td><text>January</text></td><td><text align="right">$41,200</text></td>
        <td rowspan="2"><text>Slow start after the holidays.</text></td>
    </tr>
    <tr><td><text>February</text></td><td><text align="right">$38,900</text></td></tr>
    <tr><td><text>March</text></td><td><text align="right">$44,100</text></td><td><text>Spring catalogue sent.</text></td></tr>
</table>
```
