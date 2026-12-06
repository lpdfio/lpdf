# Charts

The `<chart>` element: bar, line, area, pie, donut and sparkline charts drawn from numbers.

## `<chart>` — bar, line, area, pie, donut and sparkline charts drawn from numbers

A chart is written like a table: `<series>` are its columns, each `<category>` a row and each `<value>` a cell, a value for each series in the series' order. A chart with one series needs no `<series>`.

```xml
<column gap="s" paginate="no">
  <text font-size="l" bold="true">Revenue and costs</text>
  <chart type="bar" height="180pt" prefix="$" alt="Revenue and costs per quarter">
    <series label="Revenue" color="#1763cf"/>
    <series label="Costs" color="#adb5bd"/>
    <category label="Q1"><value>120000</value><value>95000</value></category>
    <category label="Q2"><value>131000</value><value>97000</value></category>
  </chart>
</column>
<chart type="bar" direction="horizontal" height="140pt" suffix="%" decimals="2" value-labels="true">
  <category data-source="fixtures" label="xs" data-label="name" color="#737373" data-color="color">
    <value data-value="change">0</value>
  </category>
</chart>
<chart type="line" height="160pt" alt="Visits per week, this year against last">
  <series label="This year" color="primary"/>
  <series label="Last year" color="text-muted"/>
  <category label="W1"><value>1210</value><value>1005</value></category>
  <category label="W2"><value>1340</value><value/></category>
  <category label="W3"><value>1285</value><value>1100</value></category>
</chart>
<chart type="area" stacked="true" height="160pt" suffix=" GB">
  <series label="Images"/>
  <series label="Documents"/>
  <category label="Jan"><value>120</value><value>40</value></category>
  <category label="Feb"><value>132</value><value>44</value></category>
</chart>
<chart type="donut" height="160pt" hole-text="$11,100" data-hole-text="total">
  <category data-source="expenses" label="Rent" data-label="name" color="#737373" data-color="color">
    <value data-value="amount">2400</value>
  </category>
</chart>
<chart type="pie" width="160pt" height="160pt" decimals="1" legend="bottom">
  <category label="Rent"><value>2400</value></category>
  <category label="Salaries"><value>8100</value></category>
</chart>
<td>
  <chart type="sparkline" height="14pt" color="text-muted">
    <category data-source="weeks"><value data-value="sales">0</value></category>
  </chart>
</td>
```

- **Kinds** (`type`, required): `bar`; `line`, a line through each series' values, a point at the middle of each category; `area`, a line filled down to zero (faded, so the gridlines show through), or with `stacked="true"` each series filled down to the one under it; `pie`, a slice for each category, clockwise from the top, as wide as its share of the whole, with no axis; `donut`, a pie with a hole; `sparkline`, one small line through its whole box with no axis, labels or legend, for a table cell, the first value at the left edge and the last at the right.
- **Attributes** of `<chart>`: `type`, `height` (required, a length or a `height` token), `width` (default `fill`), `direction` (bars only: `vertical` default, or `horizontal`, the categories down the left side), `stacked` (bars and areas only: the bars of a category on each other, or each area on the one under it; no negative value then), `prefix` and `suffix` (around every number), `decimals` (0–6, the value labels, and the shares in the legend of a pie or a donut, which are whole numbers without it; default the decimals each value was written with), `min` and `max` (only widen the axis: `max="100"` for percentages), `thousands-mark` (one character or empty, default `,`) and `decimal-mark` (one character, default `.`; the two the same is an error), `gap` (default `s`), `bar-gap` and `category-gap`, `legend` (`bottom` `top` `right` `none`; default `bottom` with two series, `none` with one, `right` for a pie or a donut), `hole` (a donut's hole as a share of its size, `0.1` to `0.9`, `0.6` default: `0.8` a thin ring; donuts only) and `hole-text` (a text in the middle of the hole as it should read, such as a total or a share, which the engine never adds up; `data-hole-text` reads it from the data; donuts only), `value-labels` (each value at the end of its bar or over its point, or under it at a low point, where its line doesn't run; a stack's total at the end or over the top of the stack), `stroke-width` (the width of every line of a line, an area or a sparkline, a length: `1.5pt` default, `1pt` for a sparkline; `0` draws no line, so an area is its fill alone), `font`, `font-size`, `color` (the text and the zero line; a sparkline's line, which without it is the palette's first color, whatever the text color around it) and `alt`. `<series>` takes `label` and `color` (its bars', line's or area's), `<category>` `label` and `color` (its bar's, in a bar chart of one series, or its slice's in a pie or a donut), and `<value>` a plain number (`41200`, `-3.5`, `0.25`), or nothing for no value (no bar, a gap in a line). A pie, a donut and a sparkline have one series and take no `<series>`.
- **Which kind takes which**: each kind takes the attributes it uses, and an attribute on a kind that doesn't use it is an error that names it and the kind (`direction is for a bar chart, and this is a line chart`), since it would change nothing there. `direction`, `bar-gap` and `category-gap`: bar. `stacked`: bar and area. `prefix`, `suffix`, `thousands-mark` and `value-labels`: bar, line and area (a pie or a donut writes only shares, with `decimal-mark` alone). `decimals`, `decimal-mark`, `legend`, `gap`, `font` and `font-size`: every kind but a sparkline, which has no text. `min` and `max`: every kind but a pie and a donut. `stroke-width`: line, area and sparkline. `hole`, `hole-text` and `data-hole-text`: donut. `type`, `height`, `width`, `color`, `alt`, `data-source`, `data-if` and `data-if-not`: every kind. On a `<category>`, `label` and `data-label` go on every kind but a sparkline, and `color` and `data-color` on a pie, a donut and a bar chart of one series: in a bar chart of two series or more a category's color is an error, from the data too (`data-color="tint" on category 'North' is for a pie or a donut chart, or a bar chart of one series, and this is a bar chart of 2 series`).
- **Data**: `data-source` repeats a `category`, a `series` and a `value`, `data-label` sets `label` from a string or a number, `data-color` sets `color`, `data-hole-text` on a donut sets `hole-text` from a string, `data-value` fills a value (a number of the data, or a string that is a plain number; `null` and a missing key are no value), and `data-if`/`data-if-not` work as on any element, read once before a `data-source` list. Without data the chart renders as written.
- **Fixed rules**, with no attribute: the value axis of bars and areas starts at zero; a line's runs from a round step under its lowest value to one over its highest (96 to 106 for values from 98 to 104), not past zero where the values don't cross it, and `min="0"` brings it down to zero; a sparkline spans its values, `min` and `max` widening it (the same `min` and `max` on each sparkline of a table puts them on one scale). The axis runs in about five round steps (1, 2 or 5 times a power of ten) with a light gridline at each, written in full (`$100,000`, never `$100k`: for a short axis, values in thousands and `suffix="k"`); a negative value takes the axis below zero with a zero line; a category label wraps at spaces onto three lines, then ends in an ellipsis; a line or an area writes every label where they all fit on one line, and else every 2nd, 3rd or 5th from the first, each point keeping its place; a missing value breaks a line, an area and a sparkline, and a value with no value next to it is a dot, while in a stacked area it counts as zero; a horizontal chart's labels take a column a third of its width at most, and none are written where a category is thinner than a line; a legend at the bottom or the top takes half the chart's height at most, one at the right its height, and the entries that don't fit give way to an ellipsis; the series, or the categories of a pie or a donut, take a fixed palette of eight, starting over past the eighth; a pie or a donut is the largest circle its plot holds, centered in it, with its slices clockwise from the top, a zero or a missing value drawing none, and a legend at the right of each slice's color, label and share as a percent (`Rent 22%`, written with `decimal-mark`), the label shortening and the share staying; a donut's `hole-text` wraps at spaces onto three lines at most and ends in an ellipsis where it is still too wide, and none is written where the hole is too small for a line; a value label rounds half up (`72.25` to one decimal is `72.3`).
- **The box**: a chart is a leaf, with no `padding`, `background` or `border` (a `column` around it gives them) and no title (a `<text>` above it, with `paginate="no"` on a `column` holding both). It never splits across pages and moves whole to the next one. It can't be in a layer.
- **Errors**, each naming what is wrong: a value that is not a plain number (`'41,200' is not a plain number`), a category with the wrong count of values (`category 'Q1' has 1 value, and the chart has 2 series`), a negative value in a stacked chart, a value, a stack's total, `min` or `max` past 1,000,000,000,000,000 either side of zero (`a chart holds values of 1,000,000,000,000,000 at most, either side of zero`), a `LChart.value` of more than one number, the two marks the same on a bar, a line or an area chart, a `<series>`, `<category>` or `<value>` outside its chart or category, an attribute on a kind that doesn't use it (*Which kind takes which*), a category's `color` in a bar chart of two series or more, a `<series>` in a pie, a donut or a sparkline (`a sparkline has one series, and takes no <series>`), a negative value in a pie or a donut, values that add up to zero in them, a `hole` outside `0.1` to `0.9`, a negative `stroke-width`, and more than 10,000 categories or 100 series after the data is bound (`a chart holds 10,000 categories at most; the data of 'fixtures' gives 50,000`).
- **PDF/UA**: a chart is a figure with its `alt`, which a PDF/UA document needs (see [PDF/UA](standards.md#pdfua)).
