# Links, bookmarks, cross-references and the table of contents

Clickable links, the PDF outline, references that print the page of a bookmark, and a table of contents built from the bookmarks.

## `<link>` — clickable wrapper

Wraps any layout content in a clickable hyperlink area. `href` is a URL, or `#id` to jump to the bookmark with that id in the same PDF.

```xml
<link href="https://lpdf.io" gap="s">
    <text color="primary">Visit lpdf.io</text>
</link>

<link href="#terms">
    <text color="primary">Read the terms</text>
</link>
```

A link to an id that no bookmark has is left out of the PDF: its content is drawn, but it is not clickable. `data-href` sets `href` from the data (`href` stays as the fallback); `data-value` does not change it.

## `<bookmark>` — outline entry and link target

Adds an entry to the PDF's outline (the viewer's bookmarks panel) and gives links and cross-references a place to jump to. It draws nothing.

| Attribute | Default | Meaning |
|---|---|---|
| `label` | — | **Required.** The entry's text, in the outline and in a table of contents |
| `level` | `1` | Depth in the outline, `1` to `6`. An entry nests under the closest entry before it with a lower level |
| `id` | from `label` | The name `href="#id"` jumps to and `bookmark-ref="id"` names |
| `ref-only` | `false` | `true` leaves it out of the outline and the table of contents; links and cross-references still reach it |

A bookmark marks the element that follows it, in the same container: put it just before a heading, and it moves to the next page with the heading. A bookmark with no element after it is an error.

```xml
<column gap="m">
    <bookmark label="Methods"/>
    <text font-size="xl">Methods</text>
    <bookmark label="Data collection" level="2"/>
    <text font-size="l">Data collection</text>
</column>
```

**Ids.** Without an `id`, a bookmark takes one made from its label: lowercase, with every run of characters other than letters and digits turned into one hyphen ("Data collection" → `data-collection`, "§ 3.1 — Methods" → `3-1-methods`). When that id is taken, by an `id` set anywhere in the document or by an earlier bookmark, `-2`, `-3`… is added. Set `id` on a bookmark a link points at, so the link survives a change of label. Two bookmarks with the same `id`, or an empty `id`, are an error.

**Cross-references.** `<span bookmark-ref="id">` links to the bookmark with that id, and its words say where the bookmark is: `{bookmark-page}` prints the page it is on, as the footer of that page prints it (counted through the document, in its section's `page-format` and `page-prefix`: `iv`, `A-3`), and `{bookmark-label}` its `label`. Never type a page number into the text: an edit above the target moves it.

```xml
<text>The notice period is set in <span bookmark-ref="notice">{bookmark-label}, on page {bookmark-page}</span>.</text>
<bookmark id="notice" label="clause 4"/>
<text paginate="break-before">4. Notice. Either party may end these terms with thirty days' notice.</text>
```

- It works wherever a span does: a `<text>`, an `<fn>`, a region's text, a `<text-at>` and a `<code>`, where its words keep their spaces as the code's do.
- Errors, each with the span's line: an id no bookmark has (the check runs after data binding, so a bookmark a `data-if` drops is gone), any other `{…}` in the span's words (`{page}` included), and `href` beside `bookmark-ref`.
- The engine lays the document out again until each reference shows the page its bookmark lands on. A reference keeps room for the widest words it has shown, so the layout settles; a number that got narrower can leave a small gap after it. A document without references is laid out once.
- **`ref-only="true"`** on the bookmark of a table or a figure keeps it out of the outline and the table of contents and keeps it a target: `<bookmark id="prices" label="Table 3" ref-only="true"/>`, and `{bookmark-label}` prints "Table 3".
- In the builders: `L.span({ bookmarkRef: 'notice' }, ['{bookmark-label}, on page {bookmark-page}'])`, `SpanAttr { BookmarkRef = "notice" }` in .NET, `new SpanAttr(bookmarkRef: 'notice')` in PHP, `SpanAttr(bookmark_ref="notice")` in Python, `new SpanAttr().bookmarkRef("notice")` in Java; on a bookmark `refOnly`, `RefOnly`, `refOnly:`, `ref_only`, `refOnly(…)`.

## Table of Contents

A section with `type="toc"` is the document's table of contents. It keeps its place in the document, but the engine lays it out last, once it knows the page of every bookmark in the other sections. Its content is bound to the data `$toc`, one item per bookmark in document order: repeat an element over it with `data-source="$toc"`.

```xml
<section type="toc">
    <bookmark label="Contents" id="contents"/>
    <layout>
        <column gap="m">
            <text font-size="xl">Contents</text>
            <column data-source="$toc">
                <link href="#">
                    <row justify="between">
                        <text data-value="label">Entry</text>
                        <text data-value="page">0</text>
                    </row>
                </link>
            </column>
        </column>
    </layout>
</section>
```

| `$toc` field | Example | Meaning |
|---|---|---|
| `index` | `1` | Place in the list, from 1 |
| `level` | `2` | The bookmark's `level` |
| `label` | `Background` | The bookmark's `label` |
| `page` | `2` | The number the bookmark's page prints, as a text, in its section's format and prefix: `iv`, `A-1` (see [Page numbers](document.md#page-numbers) under [Section](document.md#section)) |
| `anchor` | `#background` | `#` and the bookmark's id |
| `indent` | `12pt` | `toc-indent-step` for each level below the first |

- **Indent**: each element repeated over `$toc` gets left padding of `toc-indent-step` (a length or a space token, 12pt by default) for each level below the first. `toc-indent-step="0pt"` leaves every entry at the left edge.
- **Links**: inside an element repeated over `$toc`, `href="#"` on a `link` or `span` jumps to that entry's bookmark. Elsewhere a link to `#` goes nowhere and is left out of the PDF.
- **Page numbers** count the table of contents' own pages. When it runs onto another page, the engine lays it out again with the new numbers.
- The bookmarks in the table of contents section itself are not in `$toc`, but they are in the outline, so a bookmark on its heading lets readers and links reach it.
- A bookmark with `ref-only="true"` is not in `$toc`, as it is not in the outline.
- The section is bound with the data passed to `render` too; a `$toc` key in that data is replaced by the list.
- One table of contents per document at most, anywhere in the document.
