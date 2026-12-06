# Common patterns

Whole documents and parts of them to start from.

## Invoice layout (layout-only)

```xml
<lpdf version="1">
  <assets>
    <font name="body"    core="Helvetica"/>
    <font name="heading" core="Helvetica-Bold"/>
  </assets>
  <document size="A4" font="body">
    <section>
      <layout margin="48pt">
        <column gap="l">
          <row align="center">
            <text font="heading" font-size="xl">Invoice</text>
            <text width="fill" align="right" data-value="invoice.number">INV-001</text>
          </row>
          <divider/>
          <table cols="3fr 1fr 100pt" border="s #ddd" stripe="#f8f9fa">
            <thead background="#1763cf">
              <td padding="s"><text color="#fff" font="heading">Description</text></td>
              <td padding="s"><text color="#fff" font="heading">Qty</text></td>
              <td padding="s"><text color="#fff" font="heading" align="right">Total</text></td>
            </thead>
            <tr data-source="items">
              <td padding="s"><text data-value="description">Item</text></td>
              <td padding="s"><text data-value="qty">1</text></td>
              <td padding="s"><text data-value="total" align="right">$0.00</text></td>
            </tr>
          </table>
          <row>
            <text font="heading">Total</text>
            <text font="heading" width="fill" align="right" data-value="total">$0.00</text>
          </row>
        </column>
      </layout>
    </section>
  </document>
</lpdf>
```

## Layers under and over the layout

```xml
<document size="A4">
  <section>
    <layer page="each">
      <rect anchor="top-left" width="595.28pt" height="6pt" fill="#1763cf"/>
    </layer>
    <layout margin="40pt">
      <column gap="m">
        <text font-size="xl">Content here</text>
      </column>
    </layout>
    <layer page="each">
      <text-at anchor="bottom-right" x="-40pt" y="-20pt" font-size="9pt" color="#777777">Page {page} of {pages}</text-at>
    </layer>
  </section>
</document>
```

## Multi-section document

```xml
<document size="A4">
  <section>
    <bookmark label="Cover"/>
    <layout margin="40pt">
      <frame height="full">
        <column gap="l" align="center">
          <text font-size="xxl" font="heading" align="center">Annual Report 2026</text>
        </column>
      </frame>
    </layout>
  </section>

  <section>
    <layout margin="40pt">
      <column gap="m">
        <bookmark label="Financial Summary"/>
        <text font-size="xl" font="heading">Financial Summary</text>
        …
      </column>
    </layout>
  </section>
</document>
```
