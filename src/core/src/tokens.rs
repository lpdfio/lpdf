use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub space: [f32; 6],
    pub border: [f32; 6],
    pub radius: [f32; 6],
    pub width: [f32; 6],
    pub height: [f32; 6],
    pub grid_col: [f32; 6],
    pub text_size: [f32; 6],
    /// Factors of the font size, not pt.
    pub line_height: [f32; 6],
    /// Names for the slots of the scale, each with the index of its slot: `caption` for `xs` is `("caption", 0)`.
    /// An alias is shared by every row, so it names the same slot wherever a scale value is accepted.
    pub aliases: HashMap<String, usize>,
    pub colors: HashMap<String, String>,
    /// The spot colors, by the name a color attribute gives.
    pub spots: HashMap<String, Spot>,
    pub gradients: HashMap<String, Gradient>,
    /// The rulings a section names with `ruling`, checked, by name.
    pub rulings: HashMap<String, crate::ruling::Ruling>,
}

/// Names an alias cannot take, because an attribute that takes a scale value has them as a keyword of its own:
/// `width="fill"`, and `height="full"` or `"fill"`, which the height row shares the attribute with.
const RESERVED_ALIASES: [&str; 2] = ["fill", "full"];

/// What a fill starts with when it names a gradient of the tokens: `gradient:brand-fade`.
pub const GRADIENT_PREFIX: &str = "gradient:";

/// A spot color of the tokens: an ink of its own, printed from a plate of its own, such as a brand color, a varnish
/// or a die-cut line.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// The name of the ink as the printer knows it, which names its plate: the colorant of the Separation space.
    pub ink: String,
    /// The color that stands in for the ink on a screen or a proof, normalised (`normalize_color`).
    pub value: String,
    /// Whether the ink prints on top of the inks under it instead of leaving them out where it sits.
    pub overprint: bool,
}

/// What the PDF writer paints with beyond the colors a node carries: the gradients a fill names and the spot colors
/// a color names, both of the tokens.
#[derive(Debug, Clone, Copy)]
pub struct Paints<'a> {
    pub gradients: &'a HashMap<String, Gradient>,
    pub spots:     &'a HashMap<String, Spot>,
}

/// The ink names a spot color can't take: PDF keeps `All` and `None` for every plate and no plate, and the process
/// plates are the ones `cmyk()` prints with (ISO 32000-1, 8.6.6.4).
const RESERVED_INKS: [&str; 6] = ["All", "None", "Cyan", "Magenta", "Yellow", "Black"];

/// A spot color resolved where it is used, as the PDF writer reads it: `spot(brand, 30)` is the spot color `brand` at
/// 30% of its ink, and `spot(brand, 30, overprint)` the same for one whose ink overprints. A document can't write it,
/// as `resolve_color` reads `spot(` as an unknown color function.
const SPOT_FUNCTION: &str = "spot(";

/// A spot color as painted: the name of its spot color, its tint in percent, and whether it overprints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpotPaint<'a> {
    pub name: &'a str,
    /// From 0 to 100.
    pub tint: f32,
    pub overprint: bool,
}

/// The spot color a resolved color paints with, or `None` for a color of the process inks (hex or CMYK).
pub fn spot_paint(color: &str) -> Option<SpotPaint<'_>> {
    let args = color.strip_prefix(SPOT_FUNCTION)?.strip_suffix(')')?;
    let mut parts = args.split(", ");
    let name = parts.next()?;
    let tint = parts.next()?.parse::<f32>().ok()?;
    let overprint = parts.next() == Some("overprint");
    Some(SpotPaint { name, tint, overprint })
}

/// The color a spot color is resolved to, as `spot_paint` reads it.
fn spot_color(name: &str, tint: f64, overprint: bool) -> String {
    match overprint {
        true  => format!("{SPOT_FUNCTION}{name}, {tint}, overprint)"),
        false => format!("{SPOT_FUNCTION}{name}, {tint})"),
    }
}

/// A tint written after a spot color's name, such as `30%`, in percent: a number from 0 to 100 with a `%`.
fn parse_tint(text: &str) -> Result<f64, String> {
    let number = text
        .strip_suffix('%')
        .ok_or_else(|| format!("the tint '{text}' needs a %, as in 30%"))?;
    color_channel(number, "the tint", 100.0).map_err(|_| format!("the tint '{text}' is not a percentage from 0% to 100%"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientKind {
    Linear,
    Radial,
}

/// One color of a gradient, at a position from 0 (where it starts) to 1 (where it ends).
#[derive(Debug, Clone, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    /// A normalised color: hex, or `cmyk(…)` when every stop of the gradient is.
    pub color: String,
}

/// A gradient of the tokens, resolved: its colors are all hex or all CMYK, and the stops are in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    pub kind: GradientKind,
    /// In degrees: 0 runs top to bottom and 90 left to right. A radial gradient has no direction.
    pub angle: f32,
    /// At least two, by increasing offset, the first at 0 and the last at 1.
    pub stops: Vec<GradientStop>,
}

/// A gradient as the document writes it, before its type, angle and colors are checked.
pub struct GradientSpec<'a> {
    pub kind: &'a str,
    pub angle: Option<&'a str>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
    /// `(offset, color)` pairs. When there are any, `from` and `to` are not used.
    pub stops: Vec<(&'a str, &'a str)>,
}

/// The name of a gradient or an alias, the way the schema's `TokenName` type spells it: the `Fill` type spells a
/// gradient's after `gradient:`.
pub(crate) fn is_token_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Parse a stop offset like "60%" into a position from 0 to 1.
fn parse_stop_offset(val: &str) -> Option<f32> {
    let percent: f32 = val.trim().strip_suffix('%')?.trim().parse().ok()?;
    (0.0..=100.0).contains(&percent).then_some(percent / 100.0)
}

/// A font definition resolved from `<assets><fonts>`.
#[derive(Debug, Clone, PartialEq)]
pub enum FontDef {
    /// One of the 14 PDF core (built-in Type 1) fonts. No bytes needed.
    Core(String),
    /// A registry key registered via `loadFont(key, bytes)`. Bytes must be
    /// supplied in the WASI envelope's `fonts` field at render time.
    Ref(String),
}

/// Whether `c` is a no-break space: U+00A0, or the narrow U+202F that French writes in a number (`1 234,50 €`). A
/// text keeps one where its other white space collapses, no line breaks at one, and a font with no glyph for one
/// draws its space instead.
pub(crate) fn is_no_break_space(c: char) -> bool {
    matches!(c, '\u{A0}' | '\u{202F}')
}

/// Whether `c` is white space that collapses in a text and that a line may break at: any but a no-break space.
pub(crate) fn is_breaking_space(c: char) -> bool {
    c.is_whitespace() && !is_no_break_space(c)
}

/// The words of `text` between its runs of breaking white space, as `str::split_whitespace` would cut them but with
/// each no-break space kept in its word.
pub(crate) fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_breaking_space).filter(|word| !word.is_empty())
}

/// `text` with its runs of breaking white space as one space and none at its ends: how a text reads its words.
pub(crate) fn collapse_spaces(text: &str) -> String {
    words_of(text).collect::<Vec<_>>().join(" ")
}

/// Per-glyph advance widths for a custom font, in 1/1000 em units.
/// Read from the font's own bytes when it is loaded, or supplied by the adapter, so the
/// layout engine and the renderer measure custom-font text with the same advances.
#[derive(Debug, Clone, Default)]
pub struct FontWidths {
    /// Advance width for a character the table does not list: the font's glyph 0
    /// (.notdef), which is what the encoder writes for it.
    pub default: u16,
    /// Advances for code points 32 (space) through 126 (~), normalised to 1000 UPM.
    /// Empty, or exactly 95 elements with index = codepoint - 32. Only tables supplied
    /// as JSON use it; a table read from a font lists every character in `advances`.
    pub ascii: Vec<u16>,
    /// Advance of every character the font maps, normalised to 1000 UPM. Shared, so a
    /// table is cloned into each layout call without copying the map.
    pub advances: Rc<HashMap<char, u16>>,
    /// `advance` of each code point below `LATIN_END`, indexed by it, so that the text of most
    /// Latin-script languages is measured without hashing. Empty in a default table.
    latin: Rc<[u16]>,
}

/// The end of the code points `FontWidths` keeps in a table: Basic Latin through Latin Extended-B.
const LATIN_END: u32 = 0x250;

impl FontWidths {
    pub fn new(default: u16, ascii: Vec<u16>, advances: HashMap<char, u16>) -> Self {
        let mut widths = FontWidths { default, ascii, advances: advances.into(), latin: Rc::from([]) };
        widths.latin = (0..LATIN_END).filter_map(char::from_u32).map(|c| widths.lookup(c)).collect();
        widths
    }

    /// Advance of `c` in 1/1000 em: its own, else the space's for a no-break space, else the `ascii` entry, else
    /// `default`.
    pub fn advance(&self, c: char) -> u16 {
        match self.latin.get(c as usize) {
            Some(&advance) => advance,
            None => self.lookup(c),
        }
    }

    /// `advance` without the table. A no-break space the font has no glyph for is drawn as its space, so it has the
    /// space's advance.
    fn lookup(&self, c: char) -> u16 {
        if let Some(&advance) = self.advances.get(&c) {
            return advance;
        }
        if is_no_break_space(c) {
            return self.lookup(' ');
        }
        let cp = c as u32;
        if (32..=126).contains(&cp) {
            if let Some(&advance) = self.ascii.get((cp - 32) as usize) {
                return advance;
            }
        }
        self.default
    }

    /// Width of `text` at `size` pt.
    pub fn text_width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.advance(c) as f32 * size / 1000.0).sum()
    }
}

pub const SCALE_NAMES: [&str; 6] = ["xs", "s", "m", "l", "xl", "xxl"];

pub fn scale_idx(name: &str) -> Option<usize> {
    SCALE_NAMES.iter().position(|&n| n == name)
}

/// The units a length is written in, as an error names them.
pub const LENGTH_UNITS: &str = "pt, mm or in";

/// A length such as "12pt", "2.5mm" or "1in" cut into its number and the conversion of that number to points (a PDF's
/// unit, 1/72 of an inch), or `None` when it ends in none of the three units.
pub fn split_unit(length: &str) -> Option<(&str, fn(f32) -> f32)> {
    const UNITS: [(&str, fn(f32) -> f32); 3] = [("pt", |n| n), ("mm", |n| n * 72.0 / 25.4), ("in", |n| n * 72.0)];
    UNITS.into_iter().find_map(|(unit, to_points)| length.strip_suffix(unit).map(|number| (number, to_points)))
}

/// Parse a length in `pt`, `mm` or `in` like "12pt", "0.5pt", "2.5mm" or "1in", or a bare "0", into points. Any other
/// bare number is not a length here.
pub fn parse_length(val: &str) -> Option<f32> {
    let s = val.trim();
    if s == "0" { return Some(0.0); }
    let (number, to_points) = split_unit(s)?;
    parse_number(number).map(to_points).filter(|points| points.is_finite())
}

/// A number in a length or a share, as a finite `f32`. Rust's parse also reads "inf", "infinity" and "NaN" in any case,
/// and a number too big for an `f32` as infinity: none of them is a length.
pub fn parse_number(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().filter(|number| number.is_finite())
}

/// Parse a factor above 0, like "1.5", the way the schema's FactorValue does: a bare number, no unit.
pub fn parse_factor(val: &str) -> Option<f32> {
    val.trim().parse::<f32>().ok().filter(|f| f.is_finite() && *f > 0.0)
}

/// Parse an opacity, the way the schema's OpacityValue does: a number from 0 (invisible) to 1 (opaque).
pub fn parse_opacity(val: &str) -> Result<f32, String> {
    val.trim()
        .parse::<f32>()
        .ok()
        .filter(|f| (0.0..=1.0).contains(f))
        .ok_or_else(|| format!("invalid opacity '{val}': expected a number from 0 to 1"))
}

pub fn normalize_hex(s: &str) -> Result<String, String> {
    let h = match s.strip_prefix('#') {
        Some(h) => h,
        None => return Err(format!("color must start with '#': {s}")),
    };
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("invalid hex color: {s}"));
    }
    match h.len() {
        3 => {
            let chars: Vec<char> = h.chars().collect();
            Ok(format!(
                "#{0}{0}{1}{1}{2}{2}",
                chars[0].to_lowercase(),
                chars[1].to_lowercase(),
                chars[2].to_lowercase()
            ))
        }
        6 => Ok(format!("#{}", h.to_lowercase())),
        _ => Err(format!("invalid hex color: {s}")),
    }
}

/// What a color can be written as, for the error that says a value is none of them.
const COLOR_FORMS: &str = "#rgb, #rrggbb, cmyk(C, M, Y, K), rgb(R, G, B) or hsl(H, S%, L%)";

/// Why a color with an alpha is refused: a color is always solid.
const NO_ALPHA: &str = "a color has no alpha: fade a box or a layer with opacity";

/// Whether a normalised color is CMYK, which the PDF writer paints in DeviceCMYK. Any other is `#rrggbb`.
pub fn is_cmyk(color: &str) -> bool {
    color.starts_with("cmyk(")
}

/// Read a color written as hex, `cmyk(…)`, `rgb(…)` or `hsl(…)`, in the form the PDF writer takes: `#rrggbb`, or
/// `cmyk(C, M, Y, K)` with the values from 0 to 100 separated by commas.
///
/// The values of a function are separated by commas or by spaces, as in CSS, but not by both. A color is read
/// strictly, so that a typo is an error rather than a wrong color in the PDF: a malformed color, a value out of its
/// range (a hue too, which doesn't wrap), a percentage in `rgb()` and a missing `%` in `hsl()`. A color has no
/// alpha: `opacity` fades a box or a layer.
pub fn normalize_color(s: &str) -> Result<String, String> {
    if s.starts_with('#') {
        return normalize_hex(s);
    }
    let fail = |reason: String| format!("invalid color '{s}': {reason}");
    let (name, args) = s
        .strip_suffix(')')
        .and_then(|call| call.split_once('('))
        .ok_or_else(|| fail(format!("expected {COLOR_FORMS}")))?;
    if matches!(name, "rgba" | "hsla") || args.contains('/') {
        return Err(fail(NO_ALPHA.into()));
    }
    let values = color_values(args).map_err(fail)?;
    match name {
        "cmyk" => cmyk_color(&values),
        "rgb"  => rgb_color(&values),
        "hsl"  => hsl_color(&values),
        _      => Err(format!("unknown function '{name}()': expected cmyk(), rgb() or hsl()")),
    }
    .map_err(fail)
}

/// The values between the parentheses of a color function: separated by commas, or by spaces, but not a mix.
fn color_values(args: &str) -> Result<Vec<&str>, String> {
    let values: Vec<&str> = if args.contains(',') {
        args.split(',').map(str::trim).collect()
    } else {
        args.split_whitespace().collect()
    };
    if values.iter().any(|value| value.contains(char::is_whitespace)) {
        return Err("it mixes commas and spaces: separate the values with one or the other".into());
    }
    if values.iter().any(|value| value.is_empty()) {
        return Err("a comma has no value on one side of it".into());
    }
    Ok(values)
}

/// A value of a color function, `channel` in the error: a number from 0 to `max`, written as digits with an
/// optional decimal part after a dot, as the schema's pattern has it.
fn color_channel(text: &str, channel: &str, max: f64) -> Result<f64, String> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let is_digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    (is_digits(whole) && is_digits(fraction))
        .then(|| text.parse::<f64>().ok())
        .flatten()
        .filter(|value| *value <= max)
        .ok_or_else(|| format!("{channel} '{text}' is not a number from 0 to {max}"))
}

/// `#rrggbb` of three channels from 0 to 255, each rounded to the nearest whole number.
fn hex_of(red: f64, green: f64, blue: f64) -> String {
    format!("#{:02x}{:02x}{:02x}", red.round() as u8, green.round() as u8, blue.round() as u8)
}

fn cmyk_color(values: &[&str]) -> Result<String, String> {
    let [c, m, y, k] = values else {
        return Err(format!("expected 4 values, as in cmyk(0, 0, 0, 100), but found {}", values.len()));
    };
    let c = color_channel(c, "cyan", 100.0)?;
    let m = color_channel(m, "magenta", 100.0)?;
    let y = color_channel(y, "yellow", 100.0)?;
    let k = color_channel(k, "black", 100.0)?;
    Ok(format!("cmyk({c}, {m}, {y}, {k})"))
}

fn rgb_color(values: &[&str]) -> Result<String, String> {
    let [r, g, b] = values else {
        return Err(match values.len() {
            4 => NO_ALPHA.into(),
            n => format!("expected 3 values, as in rgb(23, 99, 207), but found {n}"),
        });
    };
    if values.iter().any(|value| value.ends_with('%')) {
        return Err("rgb() takes numbers from 0 to 255, not percentages".into());
    }
    Ok(hex_of(color_channel(r, "red", 255.0)?, color_channel(g, "green", 255.0)?, color_channel(b, "blue", 255.0)?))
}

fn hsl_color(values: &[&str]) -> Result<String, String> {
    let [h, s, l] = values else {
        return Err(match values.len() {
            4 => NO_ALPHA.into(),
            n => format!("expected 3 values, as in hsl(215, 80%, 45%), but found {n}"),
        });
    };
    let hue = color_channel(h, "hue", 360.0)?;
    // Without the %, a fraction such as 0.8 would read as 0.8% and give a near-gray, so the % is required.
    let percent = |text: &str, channel: &str| match text.strip_suffix('%') {
        Some(number) => color_channel(number, channel, 100.0)
            .map(|value| value / 100.0)
            .map_err(|_| format!("{channel} '{text}' is not a percentage from 0% to 100%")),
        None => Err(format!("{channel} '{text}' needs a %, as in hsl(215, 80%, 45%)")),
    };
    let saturation = percent(s, "saturation")?;
    let lightness = percent(l, "lightness")?;

    // The conversion of CSS Color 4.
    let a = saturation * lightness.min(1.0 - lightness);
    let channel = |n: f64| {
        let k = (n + hue / 30.0) % 12.0;
        (lightness - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0
    };
    Ok(hex_of(channel(0.0), channel(8.0), channel(4.0)))
}

impl Tokens {
    /// The slot a scale value names: one of the six (`xs`), or an alias of the document (`caption`).
    fn slot(&self, val: &str) -> Option<usize> {
        scale_idx(val).or_else(|| self.aliases.get(val).copied())
    }

    /// Name a slot of the scale, as the document's `<alias name value/>` does. The value must be one of the six
    /// slots: an alias names a slot, not another alias, so it never has to be followed.
    pub fn add_alias(&mut self, name: &str, value: &str) -> Result<(), String> {
        let fail = |reason: String| format!("alias '{name}': {reason}");
        if !is_token_name(name) {
            return Err(fail("the name must be lowercase letters, digits and hyphens, starting with a letter".into()));
        }
        if scale_idx(name).is_some() {
            return Err(fail("xs, s, m, l, xl and xxl are the slots themselves, and cannot name another".into()));
        }
        if RESERVED_ALIASES.contains(&name) {
            return Err(fail(format!("'{name}' is a keyword of the attributes that take a scale value")));
        }
        let slot = scale_idx(value)
            .ok_or_else(|| fail(format!("invalid value '{value}': expected a slot from xs to xxl")))?;
        if self.aliases.contains_key(name) {
            return Err(fail("it is defined twice".into()));
        }
        self.aliases.insert(name.to_string(), slot);
        Ok(())
    }

    /// What names a slot, for the error that says a value is none of them: the six, and the document's aliases.
    pub(crate) fn slot_names(&self) -> String {
        if self.aliases.is_empty() {
            return "a slot from xs to xxl".to_string();
        }
        let mut aliases: Vec<&str> = self.aliases.keys().map(String::as_str).collect();
        aliases.sort_unstable();
        format!("a slot from xs to xxl, an alias ({})", aliases.join(", "))
    }

    /// A slot of the scale, an alias of one, or a length in pt, mm or in: the `name` row's value for it.
    fn resolve_scale(&self, val: &str, scale: &[f32; 6], name: &str) -> Result<f32, String> {
        if let Some(i) = self.slot(val) {
            return Ok(scale[i]);
        }
        if let Some(v) = parse_length(val) {
            return Ok(v);
        }
        Err(format!("invalid {name} value: '{val}': expected {} or a length in {LENGTH_UNITS}", self.slot_names()))
    }

    pub fn resolve_space(&self, val: &str) -> Result<f32, String> {
        self.resolve_scale(val, &self.space, "space")
    }

    pub fn resolve_border_thickness(&self, val: &str) -> Result<f32, String> {
        self.resolve_scale(val, &self.border, "border")
    }

    pub fn resolve_radius(&self, val: &str) -> Result<f32, String> {
        self.resolve_scale(val, &self.radius, "radius")
    }

    /// Width token OR explicit length
    pub fn resolve_width(&self, val: &str) -> Result<f32, String> {
        self.resolve_scale(val, &self.width, "width")
    }

    /// Height token OR explicit length. `full` and `fill` are not read here: the boxes that have them read them first.
    pub fn resolve_height(&self, val: &str) -> Result<f32, String> {
        self.resolve_scale(val, &self.height, "height")
    }

    /// Grid column min-width: scale token or length
    pub fn resolve_grid_col(&self, val: &str) -> Result<f32, String> {
        self.resolve_scale(val, &self.grid_col, "grid")
    }

    /// Text size: scale token, length, or plain number (in pt)
    pub fn resolve_text_size(&self, val: &str) -> Result<f32, String> {
        if let Some(i) = self.slot(val) {
            return Ok(self.text_size[i]);
        }
        if let Some(v) = parse_length(val) {
            return Ok(v);
        }
        parse_number(val).ok_or_else(|| {
            format!("invalid text size: '{val}': expected {} or a length in {LENGTH_UNITS}", self.slot_names())
        })
    }

    /// Line height: a token of the line-height row, or a factor of the font size above 0.
    pub fn resolve_line_height(&self, val: &str) -> Result<f32, String> {
        if let Some(i) = self.slot(val) {
            return Ok(self.line_height[i]);
        }
        parse_factor(val).ok_or_else(|| {
            format!("invalid line-height '{val}': expected {} or a factor above 0, like 1.5", self.slot_names())
        })
    }

    /// A color as written (`normalize_color`), a name from the `colors` row, or a spot color, alone or with a tint
    /// after a space (`brand 30%`), which `spot_paint` reads.
    pub fn resolve_color(&self, val: &str) -> Result<String, String> {
        if val.starts_with('#') || val.contains('(') {
            return normalize_color(val);
        }
        if val.starts_with(GRADIENT_PREFIX) {
            return Err(format!(
                "'{val}' is a gradient, which can fill a background or a shape but not color a text, a stroke or a border"
            ));
        }
        let (name, tint) = match val.split_once(' ') {
            Some((name, tint)) => (name, Some(tint)),
            None               => (val, None),
        };
        if let Some(spot) = self.spots.get(name) {
            let tint = match tint {
                Some(tint) => parse_tint(tint).map_err(|e| format!("'{val}': {e}"))?,
                None       => 100.0,
            };
            return Ok(spot_color(name, tint, spot.overprint));
        }
        if tint.is_some() {
            return Err(match self.colors.contains_key(name) {
                true => format!(
                    "'{val}': only a spot color takes a tint, and '{name}' is a color of the colors row: write the \
                    lighter color itself, such as a hex one"
                ),
                false => format!("'{val}': unknown spot color '{name}': a tint takes a spot color of the spots row"),
            });
        }
        self.colors
            .get(val)
            .cloned()
            .ok_or_else(|| format!("unknown color token: '{val}'"))
    }

    /// Declare a spot color, as the document's `<spot name ink value overprint/>` does. `declared` are the names of
    /// the `colors` row the document writes, which a spot color can't take; one of the defaults it may.
    pub fn add_spot(&mut self, name: &str, ink: &str, value: &str, overprint: Option<&str>, declared: &[&str]) -> Result<(), String> {
        let fail = |reason: String| format!("spot color '{name}': {reason}");
        if !is_token_name(name) {
            return Err(fail("the name must be lowercase letters, digits and hyphens, starting with a letter".into()));
        }
        if declared.contains(&name) {
            return Err(fail("the colors row has a color of the same name: give one of them another name".into()));
        }
        if self.spots.contains_key(name) {
            return Err(fail("the spots row has it twice: give each spot color a name of its own".into()));
        }
        if ink.trim().is_empty() {
            return Err(fail("the ink has no name: give the name of the ink as the printer knows it".into()));
        }
        if RESERVED_INKS.contains(&ink) {
            return Err(fail(format!(
                "the ink can't be named '{ink}': PDF keeps All and None for every plate and no plate, and Cyan, \
                Magenta, Yellow and Black are the process inks cmyk() prints with"
            )));
        }
        if let Some((other, _)) = self.spots.iter().find(|(_, spot)| spot.ink == ink) {
            return Err(fail(format!(
                "the spot color '{other}' has the ink '{ink}' too: an ink is printed from one plate, so declare it once"
            )));
        }
        if !(value.starts_with('#') || value.contains('(')) {
            return Err(fail(format!(
                "the value '{value}' is not a color as written: give the color that stands in for the ink as hex, \
                cmyk(), rgb() or hsl()"
            )));
        }
        let value = normalize_color(value).map_err(fail)?;
        let overprint = match overprint {
            None | Some("false") => false,
            Some("true")         => true,
            Some(other)          => return Err(fail(format!("invalid overprint '{other}': expected true or false"))),
        };
        self.spots.insert(name.to_string(), Spot { ink: ink.to_string(), value, overprint });
        Ok(())
    }

    /// A background or the fill of a shape: a color, or `gradient:name` for a gradient of the tokens, which is
    /// returned as written once it is known to exist.
    pub fn resolve_fill(&self, val: &str) -> Result<String, String> {
        match val.strip_prefix(GRADIENT_PREFIX) {
            Some(name) if self.gradients.contains_key(name) => Ok(val.to_string()),
            Some(name) => Err(format!("unknown gradient token: '{name}'")),
            None => self.resolve_color(val),
        }
    }

    /// Check a gradient the document defines and look up its colors.
    ///
    /// The colors come from the `colors` row, so call this once the row is complete.
    pub fn resolve_gradient(&self, name: &str, spec: &GradientSpec) -> Result<Gradient, String> {
        let fail = |reason: String| format!("gradient '{name}': {reason}");
        if !is_token_name(name) {
            return Err(fail("the name must be lowercase letters, digits and hyphens, starting with a letter".into()));
        }
        let kind = match spec.kind {
            "linear" => GradientKind::Linear,
            "radial" => GradientKind::Radial,
            other    => return Err(fail(format!("invalid type '{other}': expected linear or radial"))),
        };
        let angle = match spec.angle {
            None => 0.0,
            Some(val) => val
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|angle| angle.is_finite())
                .ok_or_else(|| fail(format!("invalid angle '{val}': expected degrees, like 90")))?,
        };

        let written: Vec<(&str, &str)> = if spec.stops.is_empty() {
            match (spec.from, spec.to) {
                (Some(from), Some(to)) => vec![("0%", from), ("100%", to)],
                _ => return Err(fail("give from and to, or at least two stops".into())),
            }
        } else {
            spec.stops.clone()
        };
        if written.len() < 2 {
            return Err(fail("a gradient needs at least two stops".into()));
        }

        let mut stops: Vec<GradientStop> = Vec::with_capacity(written.len() + 2);
        for (offset, color) in written {
            let offset = parse_stop_offset(offset)
                .ok_or_else(|| fail(format!("invalid stop offset '{offset}': expected a percentage from 0% to 100%")))?;
            let color = self.resolve_color(color).map_err(fail)?;
            if let Some(previous) = stops.last()
                && offset <= previous.offset
            {
                return Err(fail(format!(
                    "the stop offsets must increase, but {}% comes after {}%",
                    offset * 100.0,
                    previous.offset * 100.0
                )));
            }
            stops.push(GradientStop { offset, color });
        }
        // A PDF shading has one color space, and lpdf doesn't convert between the two models. A spot color's space
        // is its ink's, so its gradient runs between tints of that ink.
        if let Some(spot) = stops.iter().find_map(|stop| spot_paint(&stop.color)) {
            let other = stops.iter().find(|stop| spot_paint(&stop.color).is_none_or(|paint| paint.name != spot.name));
            if let Some(other) = other {
                let other = match spot_paint(&other.color) {
                    Some(paint) => format!("the spot color '{}'", paint.name),
                    None        => format!("the color {}", other.color),
                };
                return Err(fail(format!(
                    "its stops mix the spot color '{}' with {other}: a gradient of a spot color runs between tints of \
                    that one spot color, such as {} 100% and {} 20%",
                    spot.name, spot.name, spot.name
                )));
            }
        }
        if stops.iter().any(|stop| is_cmyk(&stop.color)) && !stops.iter().all(|stop| is_cmyk(&stop.color)) {
            return Err(fail("its stops mix CMYK and RGB colors: a gradient is all one or the other".into()));
        }

        // A gradient keeps its first color up to the first stop and its last color after the last, so the
        // writer can take the stops as covering 0 to 1.
        if let Some(first) = stops.first().filter(|stop| stop.offset > 0.0) {
            stops.insert(0, GradientStop { offset: 0.0, color: first.color.clone() });
        }
        if let Some(last) = stops.last().filter(|stop| stop.offset < 1.0) {
            stops.push(GradientStop { offset: 1.0, color: last.color.clone() });
        }
        Ok(Gradient { kind, angle, stops })
    }

    /// Parse "thickness color" border shorthand
    pub fn resolve_border(&self, val: &str) -> Result<(f32, String), String> {
        let space = val.find(' ').ok_or_else(|| {
            format!("border requires 'thickness color': '{val}'")
        })?;
        let thickness_str = &val[..space];
        let color_str = val[space + 1..].trim();
        let thickness = self.resolve_border_thickness(thickness_str)?;
        let color = self.resolve_color(color_str)?;
        Ok((thickness, color))
    }

    /// CSS shorthand spacing: 1–4 values, each a space token or length
    pub fn resolve_spacing(&self, val: &str) -> Result<[f32; 4], String> {
        let parts: Vec<&str> = val.split_whitespace().collect();
        match parts.len() {
            1 => {
                let v = self.resolve_space(parts[0])?;
                Ok([v, v, v, v])
            }
            2 => {
                let tb = self.resolve_space(parts[0])?;
                let rl = self.resolve_space(parts[1])?;
                Ok([tb, rl, tb, rl])
            }
            3 => {
                let t = self.resolve_space(parts[0])?;
                let rl = self.resolve_space(parts[1])?;
                let b = self.resolve_space(parts[2])?;
                Ok([t, rl, b, rl])
            }
            4 => Ok([
                self.resolve_space(parts[0])?,
                self.resolve_space(parts[1])?,
                self.resolve_space(parts[2])?,
                self.resolve_space(parts[3])?,
            ]),
            _ => Err(format!("invalid spacing shorthand: '{val}'")),
        }
    }
}

impl Default for Tokens {
    fn default() -> Self {
        let mut colors = HashMap::new();
        for (name, val) in [
            ("primary", "#1763cf"),
            ("secondary", "#6a40bf"),
            ("accent", "#f2800d"),
            ("success", "#248f4b"),
            ("warning", "#e09006"),
            ("danger", "#d92626"),
            ("info", "#1d8fc9"),
            ("surface", "#ffffff"),
            ("surface-alt", "#f5f5f5"),
            ("text", "#1a1a1a"),
            ("text-muted", "#737373"),
            ("line", "#737373"),
            ("line-muted", "#d4d4d4"),
        ] {
            colors.insert(name.to_string(), val.to_string());
        }
        Tokens {
            space: [2.0, 4.0, 8.0, 14.0, 20.0, 32.0],
            border: [0.5, 1.0, 1.5, 2.0, 3.0, 4.0],
            radius: [2.0, 4.0, 6.0, 10.0, 16.0, 24.0],
            width: [120.0, 200.0, 280.0, 360.0, 440.0, 515.0],
            height: [16.0, 24.0, 32.0, 48.0, 64.0, 96.0],
            grid_col: [60.0, 100.0, 140.0, 180.0, 220.0, 280.0],
            text_size: [7.0, 9.0, 11.0, 14.0, 20.0, 28.0],
            line_height: [1.0, 1.1, 1.2, 1.4, 1.6, 2.0],
            aliases: HashMap::new(),
            colors,
            spots: HashMap::new(),
            gradients: HashMap::new(),
            rulings: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_space_token() {
        let t = Tokens::default();
        assert_eq!(t.resolve_space("m").unwrap(), 8.0);
        assert_eq!(t.resolve_space("xs").unwrap(), 2.0);
        assert_eq!(t.resolve_space("xxl").unwrap(), 32.0);
    }

    #[test]
    fn resolve_space_pt() {
        let t = Tokens::default();
        assert_eq!(t.resolve_space("12pt").unwrap(), 12.0);
        assert_eq!(t.resolve_space("0.5pt").unwrap(), 0.5);
    }

    #[test]
    fn resolve_line_height_token_and_factor() {
        let t = Tokens::default();
        assert_eq!(t.resolve_line_height("xs").unwrap(), 1.0);
        assert_eq!(t.resolve_line_height("m").unwrap(), 1.2);
        assert_eq!(t.resolve_line_height("xxl").unwrap(), 2.0);
        assert_eq!(t.resolve_line_height("1.5").unwrap(), 1.5);
        assert_eq!(t.resolve_line_height("2").unwrap(), 2.0);
    }

    #[test]
    fn resolve_line_height_follows_a_redefined_row() {
        let t = Tokens { line_height: [1.0, 1.25, 1.5, 1.75, 2.0, 2.5], ..Tokens::default() };
        assert_eq!(t.resolve_line_height("m").unwrap(), 1.5);
        assert_eq!(t.resolve_line_height("1.5").unwrap(), 1.5, "a number is not looked up");
    }

    #[test]
    fn resolve_line_height_rejects_what_is_not_a_factor_above_zero() {
        let t = Tokens::default();
        for bad in ["0", "-1", "1.5pt", "tall", "", "inf", "NaN", "1,5"] {
            let err = t.resolve_line_height(bad).unwrap_err();
            assert!(err.starts_with(&format!("invalid line-height '{bad}'")), "{bad}: {err}");
        }
    }

    #[test]
    fn resolve_height_token_and_pt() {
        let t = Tokens::default();
        assert_eq!(t.resolve_height("xs").unwrap(), 16.0);
        assert_eq!(t.resolve_height("m").unwrap(), 32.0);
        assert_eq!(t.resolve_height("xxl").unwrap(), 96.0);
        assert_eq!(t.resolve_height("28pt").unwrap(), 28.0);
    }

    #[test]
    fn resolve_height_follows_a_redefined_row_and_is_not_the_width_row() {
        let t = Tokens { height: [10.0, 20.0, 30.0, 40.0, 50.0, 60.0], ..Tokens::default() };
        assert_eq!(t.resolve_height("l").unwrap(), 40.0);
        assert_eq!(t.resolve_width("l").unwrap(), 360.0, "the width row is a row of its own");
    }

    #[test]
    fn resolve_height_rejects_what_is_neither_a_slot_nor_a_length() {
        let t = Tokens::default();
        assert_eq!(
            t.resolve_height("medum").unwrap_err(),
            "invalid height value: 'medum': expected a slot from xs to xxl or a length in pt, mm or in"
        );
    }

    // ── Lengths ───────────────────────────────────────────────────────────────

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn a_length_is_read_in_pt_mm_and_in() {
        assert_eq!(parse_length("12pt"), Some(12.0));
        assert_eq!(parse_length("1in"), Some(72.0));
        assert_eq!(parse_length("0.5in"), Some(36.0));
        assert!(close(parse_length("25.4mm").unwrap(), 72.0));
        assert!(close(parse_length("10mm").unwrap(), 28.3465));
        assert_eq!(parse_length(" 2 mm "), parse_length("2mm"), "the number may be set off from its unit");
    }

    #[test]
    fn a_bare_zero_is_a_length_and_no_other_bare_number_is() {
        assert_eq!(parse_length("0"), Some(0.0));
        assert_eq!(parse_length("10"), None);
        assert_eq!(parse_length("0.5"), None);
    }

    #[test]
    fn a_length_in_another_unit_or_with_no_number_is_not_one() {
        for length in ["2cm", "12px", "1em", "50%", "mm", "pt", "in", "", "1 2mm"] {
            assert_eq!(parse_length(length), None, "{length}");
        }
    }

    #[test]
    fn every_scale_takes_a_length_in_each_unit() {
        let t = Tokens::default();
        for (value, points) in [("1in", 72.0), ("25.4mm", 72.0), ("36pt", 36.0)] {
            for read in [
                Tokens::resolve_space, Tokens::resolve_border_thickness, Tokens::resolve_radius, Tokens::resolve_width,
                Tokens::resolve_height, Tokens::resolve_grid_col, Tokens::resolve_text_size,
            ] {
                assert!(close(read(&t, value).unwrap(), points), "{value}");
            }
        }
    }

    #[test]
    fn a_spacing_and_a_border_take_lengths_in_mm_and_in() {
        let t = Tokens::default();
        let [top, right, bottom, left] = t.resolve_spacing("1in 25.4mm 36pt 0").unwrap();
        assert_eq!((top, bottom, left), (72.0, 36.0, 0.0));
        assert!(close(right, 72.0));
        assert_eq!(t.resolve_spacing("0.5in").unwrap(), [36.0; 4]);
        let (thickness, color) = t.resolve_border("0.5in #ccc").unwrap();
        assert_eq!((thickness, color.as_str()), (36.0, "#cccccc"));
    }

    #[test]
    fn a_length_in_another_unit_is_an_error_that_names_the_three() {
        let t = Tokens::default();
        assert_eq!(
            t.resolve_space("2cm").unwrap_err(),
            "invalid space value: '2cm': expected a slot from xs to xxl or a length in pt, mm or in"
        );
        assert!(t.resolve_text_size("2cm").unwrap_err().ends_with("or a length in pt, mm or in"));
    }

    // ── Aliases ───────────────────────────────────────────────────────────────

    fn with_aliases(aliases: &[(&str, &str)]) -> Tokens {
        let mut tokens = Tokens::default();
        for (name, value) in aliases {
            tokens.add_alias(name, value).unwrap();
        }
        tokens
    }

    #[test]
    fn an_alias_resolves_to_its_slot_in_every_scale() {
        let t = with_aliases(&[("caption", "xs"), ("body", "m")]);
        assert_eq!(t.resolve_space("caption").unwrap(), 2.0);
        assert_eq!(t.resolve_border_thickness("body").unwrap(), 1.5);
        assert_eq!(t.resolve_radius("body").unwrap(), 6.0);
        assert_eq!(t.resolve_width("caption").unwrap(), 120.0);
        assert_eq!(t.resolve_height("body").unwrap(), 32.0);
        assert_eq!(t.resolve_grid_col("body").unwrap(), 140.0);
        assert_eq!(t.resolve_text_size("caption").unwrap(), 7.0);
        assert_eq!(t.resolve_line_height("body").unwrap(), 1.2);
    }

    #[test]
    fn an_alias_is_shared_by_every_row() {
        let t = with_aliases(&[("caption", "xs")]);
        assert_eq!(t.resolve_text_size("caption").unwrap(), t.text_size[0]);
        assert_eq!(t.resolve_space("caption").unwrap(), t.space[0], "a gap takes the name of a text size");
    }

    #[test]
    fn an_alias_follows_a_redefined_row() {
        let t = Tokens { text_size: [8.0, 10.0, 12.0, 16.0, 22.0, 32.0], ..with_aliases(&[("body", "m")]) };
        assert_eq!(t.resolve_text_size("body").unwrap(), 12.0);
    }

    #[test]
    fn an_alias_is_found_in_a_spacing_and_a_border_shorthand() {
        let t = with_aliases(&[("tight", "xs"), ("roomy", "l")]);
        assert_eq!(t.resolve_spacing("tight roomy").unwrap(), [2.0, 14.0, 2.0, 14.0]);
        assert_eq!(t.resolve_border("roomy #ccc").unwrap(), (2.0, "#cccccc".to_string()));
    }

    #[test]
    fn a_name_that_is_neither_a_slot_nor_an_alias_says_what_is_expected() {
        let t = Tokens::default();
        let err = t.resolve_text_size("medum").unwrap_err();
        assert_eq!(err, "invalid text size: 'medum': expected a slot from xs to xxl or a length in pt, mm or in");
        let err = t.resolve_space("medum").unwrap_err();
        assert_eq!(err, "invalid space value: 'medum': expected a slot from xs to xxl or a length in pt, mm or in");

        let t = with_aliases(&[("caption", "xs"), ("body", "m")]);
        let err = t.resolve_space("medum").unwrap_err();
        assert_eq!(
            err,
            "invalid space value: 'medum': expected a slot from xs to xxl, an alias (body, caption) or a length in pt, mm or in"
        );
        let err = t.resolve_line_height("medum").unwrap_err();
        assert!(err.starts_with("invalid line-height 'medum': expected a slot from xs to xxl, an alias (body, caption)"), "{err}");
    }

    #[test]
    fn pt_values_and_factors_still_resolve_beside_aliases() {
        let t = with_aliases(&[("body", "m")]);
        assert_eq!(t.resolve_space("12pt").unwrap(), 12.0);
        assert_eq!(t.resolve_line_height("1.5").unwrap(), 1.5);
    }

    #[test]
    fn an_alias_takes_a_name_like_a_gradient_does() {
        let mut t = Tokens::default();
        for bad in ["", "Caption", "1st", "-caption", "cap tion", "cap_tion", "12pt"] {
            let err = t.add_alias(bad, "xs").unwrap_err();
            assert!(err.contains("lowercase letters, digits and hyphens"), "{bad}: {err}");
        }
        assert!(t.add_alias("sub-title-2", "l").is_ok());
    }

    #[test]
    fn an_alias_cannot_take_the_name_of_a_slot_or_a_keyword() {
        let mut t = Tokens::default();
        for slot in SCALE_NAMES {
            let err = t.add_alias(slot, "m").unwrap_err();
            assert!(err.contains("are the slots themselves"), "{slot}: {err}");
        }
        for keyword in ["fill", "full"] {
            let err = t.add_alias(keyword, "m").unwrap_err();
            assert!(err.contains("is a keyword"), "{keyword}: {err}");
        }
        assert!(t.aliases.is_empty());
    }

    #[test]
    fn an_alias_names_one_of_the_six_slots() {
        let mut t = Tokens::default();
        for bad in ["huge", "12pt", "caption", "", "M"] {
            let err = t.add_alias("body", bad).unwrap_err();
            assert_eq!(err, format!("alias 'body': invalid value '{bad}': expected a slot from xs to xxl"));
        }
        assert!(t.aliases.is_empty(), "an alias that failed is not kept");
    }

    #[test]
    fn an_alias_defined_twice_is_an_error() {
        let mut t = with_aliases(&[("body", "m")]);
        assert_eq!(t.add_alias("body", "l").unwrap_err(), "alias 'body': it is defined twice");
        assert_eq!(t.resolve_space("body").unwrap(), 8.0, "the first definition stands");
    }

    #[test]
    fn parse_opacity_takes_a_number_from_0_to_1() {
        for (val, want) in [("0", 0.0), ("1", 1.0), ("0.5", 0.5), (".25", 0.25), (" 0.5 ", 0.5)] {
            assert_eq!(parse_opacity(val).unwrap(), want, "{val}");
        }
        for bad in ["1.01", "-0.1", "half", "", "NaN", "inf", "50%"] {
            let err = parse_opacity(bad).unwrap_err();
            assert!(err.starts_with(&format!("invalid opacity '{bad}'")), "{bad}: {err}");
        }
    }

    #[test]
    fn the_default_line_height_row_has_the_default_factor_at_m() {
        assert_eq!(Tokens::default().line_height[scale_idx("m").unwrap()], crate::parse::DEFAULT_LINE_HEIGHT);
    }

    #[test]
    fn normalize_hex_short() {
        assert_eq!(normalize_hex("#fff").unwrap(), "#ffffff");
        assert_eq!(normalize_hex("#CCC").unwrap(), "#cccccc");
    }

    #[test]
    fn resolve_border_shorthand() {
        let t = Tokens::default();
        let (thickness, color) = t.resolve_border("s #ccc").unwrap();
        assert_eq!(thickness, 1.0);
        assert_eq!(color, "#cccccc");
    }

    #[test]
    fn resolve_color_named() {
        let t = Tokens::default();
        assert_eq!(t.resolve_color("primary").unwrap(), "#1763cf");
        assert_eq!(t.resolve_color("surface-alt").unwrap(), "#f5f5f5");
        assert_eq!(t.resolve_color("line").unwrap(), "#737373");
        assert_eq!(t.resolve_color("line-muted").unwrap(), "#d4d4d4");
    }

    // ── Color formats ─────────────────────────────────────────────────────────

    #[test]
    fn rgb_and_hsl_become_the_hex_of_the_same_color_in_either_form() {
        for (written, hex) in [
            ("rgb(23, 99, 207)", "#1763cf"),
            ("rgb(23 99 207)", "#1763cf"),
            ("rgb(23,99,207)", "#1763cf"),
            ("rgb( 0 , 0 , 0 )", "#000000"),
            ("rgb(255 255 255)", "#ffffff"),
            ("rgb(0.4, 127.5, 254.6)", "#0080ff"),
            ("hsl(215, 80%, 45%)", "#1763cf"),
            ("hsl(215 80% 45%)", "#1763cf"),
            ("hsl(0, 100%, 50%)", "#ff0000"),
            ("hsl(120 100% 25%)", "#008000"),
            ("hsl(240, 100%, 50%)", "#0000ff"),
            ("hsl(360, 100%, 50%)", "#ff0000"),
            ("hsl(0, 0%, 100%)", "#ffffff"),
            ("hsl(300, 0%, 50%)", "#808080"),
        ] {
            assert_eq!(normalize_color(written).unwrap(), hex, "{written}");
        }
    }

    #[test]
    fn cmyk_keeps_its_values_written_with_commas() {
        for (written, normalised) in [
            ("cmyk(0, 0, 0, 100)", "cmyk(0, 0, 0, 100)"),
            ("cmyk(91 61 0 19)", "cmyk(91, 61, 0, 19)"),
            ("cmyk(91,61,0,19)", "cmyk(91, 61, 0, 19)"),
            ("cmyk( 12.50 , 0 , 0.0 , 7.25 )", "cmyk(12.5, 0, 0, 7.25)"),
        ] {
            assert_eq!(normalize_color(written).unwrap(), normalised, "{written}");
            assert!(is_cmyk(normalised));
        }
        assert!(!is_cmyk("#1763cf"));
    }

    #[test]
    fn a_color_as_written_resolves_beside_the_color_tokens() {
        let mut t = Tokens::default();
        t.colors.insert("ink".into(), normalize_color("cmyk(0 0 0 100)").unwrap());
        assert_eq!(t.resolve_color("cmyk(0 0 0 100)").unwrap(), "cmyk(0, 0, 0, 100)");
        assert_eq!(t.resolve_color("rgb(23, 99, 207)").unwrap(), "#1763cf");
        assert_eq!(t.resolve_color("hsl(215 80% 45%)").unwrap(), "#1763cf");
        assert_eq!(t.resolve_color("ink").unwrap(), "cmyk(0, 0, 0, 100)");
        assert_eq!(t.resolve_fill("cmyk(0, 100, 100, 0)").unwrap(), "cmyk(0, 100, 100, 0)");
        assert_eq!(t.resolve_border("s cmyk(0 0 0 100)").unwrap(), (1.0, "cmyk(0, 0, 0, 100)".to_string()));
    }

    #[test]
    fn a_color_that_is_not_one_is_an_error_that_names_it() {
        for (written, says) in [
            ("cmyk(0, 0, 100)", "expected 4 values, as in cmyk(0, 0, 0, 100), but found 3"),
            ("cmyk(0, 0, x, 100)", "yellow 'x' is not a number from 0 to 100"),
            ("cmyk(0%, 0%, 0%, 100%)", "cyan '0%' is not a number from 0 to 100"),
            ("rgb(23, 99)", "expected 3 values, as in rgb(23, 99, 207), but found 2"),
            ("rgb()", "expected 3 values, as in rgb(23, 99, 207), but found 0"),
            ("hsl(215, 80%)", "expected 3 values, as in hsl(215, 80%, 45%), but found 2"),
            ("rgb(1, , 3)", "a comma has no value on one side of it"),
            ("rgb(1, 2, 3,)", "a comma has no value on one side of it"),
            ("rgb(.5, 2, 3)", "red '.5' is not a number from 0 to 255"),
            ("rgb(1e2, 2, 3)", "red '1e2' is not a number from 0 to 255"),
            ("hsl(215deg, 80%, 45%)", "hue '215deg' is not a number from 0 to 360"),
            ("lab(50 20 30)", "unknown function 'lab()': expected cmyk(), rgb() or hsl()"),
            ("RGB(23, 99, 207)", "unknown function 'RGB()'"),
            ("rgb(23, 99, 207", "expected #rgb, #rrggbb, cmyk(C, M, Y, K), rgb(R, G, B) or hsl(H, S%, L%)"),
            ("#ggg", "invalid hex color: #ggg"),
            ("#12345", "invalid hex color: #12345"),
            ("#é1", "invalid hex color: #é1"),
        ] {
            let err = normalize_color(written).unwrap_err();
            assert!(err.contains(written) && err.contains(says), "{written}: {err}");
        }
    }

    #[test]
    fn commas_and_spaces_do_not_mix_in_one_color() {
        for written in ["rgb(23, 99 207)", "rgb(23 99, 207)", "cmyk(0, 0 0, 100)", "hsl(215 80%, 45%)"] {
            let err = normalize_color(written).unwrap_err();
            assert_eq!(
                err,
                format!("invalid color '{written}': it mixes commas and spaces: separate the values with one or the other")
            );
        }
    }

    #[test]
    fn rgb_takes_no_percentages_and_hsl_needs_them() {
        assert_eq!(
            normalize_color("rgb(9%, 39%, 81%)").unwrap_err(),
            "invalid color 'rgb(9%, 39%, 81%)': rgb() takes numbers from 0 to 255, not percentages"
        );
        assert_eq!(
            normalize_color("hsl(215, 0.8, 0.45)").unwrap_err(),
            "invalid color 'hsl(215, 0.8, 0.45)': saturation '0.8' needs a %, as in hsl(215, 80%, 45%)"
        );
        assert_eq!(
            normalize_color("hsl(215 80% 45)").unwrap_err(),
            "invalid color 'hsl(215 80% 45)': lightness '45' needs a %, as in hsl(215, 80%, 45%)"
        );
        assert!(normalize_color("hsl(215%, 80%, 45%)").unwrap_err().contains("hue '215%' is not a number from 0 to 360"));
    }

    #[test]
    fn a_value_out_of_its_range_is_an_error_and_a_hue_does_not_wrap() {
        for (written, says) in [
            ("cmyk(101, 0, 0, 0)", "cyan '101' is not a number from 0 to 100"),
            ("cmyk(0 0 0 100.5)", "black '100.5' is not a number from 0 to 100"),
            ("cmyk(0, -1, 0, 0)", "magenta '-1' is not a number from 0 to 100"),
            ("rgb(256, 0, 0)", "red '256' is not a number from 0 to 255"),
            ("rgb(0 0 -1)", "blue '-1' is not a number from 0 to 255"),
            ("hsl(361, 80%, 45%)", "hue '361' is not a number from 0 to 360"),
            ("hsl(2150, 80%, 45%)", "hue '2150' is not a number from 0 to 360"),
            ("hsl(-10, 80%, 45%)", "hue '-10' is not a number from 0 to 360"),
            ("hsl(215, 120%, 45%)", "saturation '120%' is not a percentage from 0% to 100%"),
            ("hsl(215 80% 145%)", "lightness '145%' is not a percentage from 0% to 100%"),
        ] {
            assert_eq!(normalize_color(written).unwrap_err(), format!("invalid color '{written}': {says}"));
        }
    }

    #[test]
    fn a_color_with_an_alpha_points_to_opacity() {
        for written in [
            "rgba(23, 99, 207, 0.5)",
            "hsla(215, 80%, 45%, 0.5)",
            "rgb(23 99 207 / 50%)",
            "hsl(215 80% 45% / 0.5)",
            "rgb(23, 99, 207, 0.5)",
            "hsl(215, 80%, 45%, 0.5)",
            "cmyk(0 0 0 100 / 50%)",
        ] {
            assert_eq!(
                normalize_color(written).unwrap_err(),
                format!("invalid color '{written}': a color has no alpha: fade a box or a layer with opacity")
            );
        }
    }

    // ── Gradients ─────────────────────────────────────────────────────────────

    fn spec<'a>(kind: &'a str, from: Option<&'a str>, to: Option<&'a str>) -> GradientSpec<'a> {
        GradientSpec { kind, angle: None, from, to, stops: Vec::new() }
    }

    fn stop_of(offset: f32, color: &str) -> GradientStop {
        GradientStop { offset, color: color.to_string() }
    }

    #[test]
    fn a_gradient_of_from_and_to_has_a_stop_at_each_end() {
        let gradient = Tokens::default().resolve_gradient("fade", &spec("linear", Some("#f00"), Some("#00f"))).unwrap();
        assert_eq!(gradient.kind, GradientKind::Linear);
        assert_eq!(gradient.angle, 0.0, "the default angle runs top to bottom");
        assert_eq!(gradient.stops, vec![stop_of(0.0, "#ff0000"), stop_of(1.0, "#0000ff")]);
    }

    #[test]
    fn a_gradient_takes_color_tokens_as_well_as_hex() {
        let gradient = Tokens::default().resolve_gradient("fade", &spec("radial", Some("primary"), Some("#ffffff"))).unwrap();
        assert_eq!(gradient.kind, GradientKind::Radial);
        assert_eq!(gradient.stops, vec![stop_of(0.0, "#1763cf"), stop_of(1.0, "#ffffff")]);
    }

    #[test]
    fn a_gradient_follows_a_color_token_the_document_redefines() {
        let mut tokens = Tokens::default();
        tokens.colors.insert("primary".into(), "#112233".into());
        let gradient = tokens.resolve_gradient("fade", &spec("linear", Some("primary"), Some("#fff"))).unwrap();
        assert_eq!(gradient.stops[0].color, "#112233");
    }

    #[test]
    fn a_gradient_of_cmyk_colors_keeps_them_and_one_of_rgb_and_hsl_has_hex() {
        let mut tokens = Tokens::default();
        tokens.colors.insert("ink".into(), "cmyk(0, 0, 0, 100)".into());
        let cmyk = GradientSpec {
            stops: vec![("0%", "cmyk(0 100 100 0)"), ("50%", "ink"), ("100%", "cmyk(100, 0, 0, 0)")],
            ..spec("linear", None, None)
        };
        assert_eq!(
            tokens.resolve_gradient("print", &cmyk).unwrap().stops,
            vec![stop_of(0.0, "cmyk(0, 100, 100, 0)"), stop_of(0.5, "cmyk(0, 0, 0, 100)"), stop_of(1.0, "cmyk(100, 0, 0, 0)")]
        );
        let rgb = spec("linear", Some("rgb(23 99 207)"), Some("hsl(0, 100%, 50%)"));
        assert_eq!(tokens.resolve_gradient("screen", &rgb).unwrap().stops, vec![stop_of(0.0, "#1763cf"), stop_of(1.0, "#ff0000")]);
    }

    #[test]
    fn a_gradient_that_mixes_cmyk_and_rgb_is_an_error_naming_it() {
        let mut tokens = Tokens::default();
        tokens.colors.insert("ink".into(), "cmyk(0, 0, 0, 100)".into());
        for (from, to) in [("cmyk(0, 0, 0, 100)", "#ffffff"), ("primary", "ink"), ("rgb(0 0 0)", "cmyk(0 0 0 100)")] {
            assert_eq!(
                tokens.resolve_gradient("mixed", &spec("linear", Some(from), Some(to))).unwrap_err(),
                "gradient 'mixed': its stops mix CMYK and RGB colors: a gradient is all one or the other",
                "{from} to {to}"
            );
        }
    }

    #[test]
    fn stops_are_read_with_their_offsets_and_win_over_from_and_to() {
        let gradient = GradientSpec {
            kind: "linear",
            angle: Some("135"),
            from: Some("#000"),
            to: Some("#fff"),
            stops: vec![("0%", "#f97316"), ("60.5%", "#ec4899"), ("100%", "#8b5cf6")],
        };
        let gradient = Tokens::default().resolve_gradient("sunset", &gradient).unwrap();
        assert_eq!(gradient.angle, 135.0);
        assert_eq!(gradient.stops, vec![stop_of(0.0, "#f97316"), stop_of(0.605, "#ec4899"), stop_of(1.0, "#8b5cf6")]);
    }

    #[test]
    fn the_first_and_last_color_run_out_to_the_ends() {
        let gradient = GradientSpec { stops: vec![("20%", "#f00"), ("70%", "#00f")], ..spec("linear", None, None) };
        let gradient = Tokens::default().resolve_gradient("fade", &gradient).unwrap();
        assert_eq!(
            gradient.stops,
            vec![stop_of(0.0, "#ff0000"), stop_of(0.2, "#ff0000"), stop_of(0.7, "#0000ff"), stop_of(1.0, "#0000ff")]
        );
    }

    #[test]
    fn a_gradient_that_is_not_one_says_so() {
        let mut stops = spec("linear", None, None);
        stops.stops = vec![("0%", "#f00")];
        let mut backwards = spec("linear", None, None);
        backwards.stops = vec![("50%", "#f00"), ("50%", "#00f")];
        let mut outside = spec("linear", None, None);
        outside.stops = vec![("0%", "#f00"), ("120%", "#00f")];
        let mut no_percent = spec("linear", None, None);
        no_percent.stops = vec![("0%", "#f00"), ("0.5", "#00f")];
        let mut by_gradient = spec("linear", None, None);
        by_gradient.stops = vec![("0%", "#f00"), ("100%", "gradient:other")];
        let mut angled = spec("linear", Some("#f00"), Some("#00f"));
        angled.angle = Some("steep");

        let cases = [
            ("fade", spec("conic", Some("#f00"), Some("#00f")), "invalid type 'conic': expected linear or radial"),
            ("fade", spec("linear", Some("#f00"), None), "give from and to, or at least two stops"),
            ("fade", spec("linear", None, None), "give from and to, or at least two stops"),
            ("fade", stops, "a gradient needs at least two stops"),
            ("fade", backwards, "the stop offsets must increase, but 50% comes after 50%"),
            ("fade", outside, "invalid stop offset '120%': expected a percentage from 0% to 100%"),
            ("fade", no_percent, "invalid stop offset '0.5': expected a percentage from 0% to 100%"),
            ("fade", spec("linear", Some("#f00"), Some("nope")), "unknown color token: 'nope'"),
            ("fade", by_gradient, "is a gradient, which can fill a background or a shape"),
            ("fade", angled, "invalid angle 'steep': expected degrees, like 90"),
            ("Fade", spec("linear", Some("#f00"), Some("#00f")), "the name must be lowercase letters"),
            ("2fade", spec("linear", Some("#f00"), Some("#00f")), "the name must be lowercase letters"),
        ];
        for (name, gradient, expected) in cases {
            let err = Tokens::default().resolve_gradient(name, &gradient).unwrap_err();
            assert!(err.starts_with(&format!("gradient '{name}': ")) && err.contains(expected), "{expected}: {err}");
        }
    }

    #[test]
    fn a_fill_is_a_color_or_a_gradient_of_the_tokens() {
        let mut tokens = Tokens::default();
        tokens.gradients.insert(
            "fade".into(),
            Gradient { kind: GradientKind::Linear, angle: 0.0, stops: vec![stop_of(0.0, "#ff0000"), stop_of(1.0, "#0000ff")] },
        );
        assert_eq!(tokens.resolve_fill("#FFF").unwrap(), "#ffffff");
        assert_eq!(tokens.resolve_fill("primary").unwrap(), "#1763cf");
        assert_eq!(tokens.resolve_fill("gradient:fade").unwrap(), "gradient:fade");
        assert_eq!(tokens.resolve_fill("gradient:missing").unwrap_err(), "unknown gradient token: 'missing'");
    }

    #[test]
    fn a_gradient_is_not_a_color() {
        let mut tokens = Tokens::default();
        tokens.gradients.insert(
            "fade".into(),
            Gradient { kind: GradientKind::Linear, angle: 0.0, stops: vec![stop_of(0.0, "#ff0000"), stop_of(1.0, "#0000ff")] },
        );
        let err = tokens.resolve_color("gradient:fade").unwrap_err();
        assert!(err.contains("'gradient:fade' is a gradient") && err.contains("not color a text, a stroke or a border"), "{err}");
    }

    #[test]
    fn resolve_spacing_shorthand() {
        let t = Tokens::default();
        // single value: all four sides
        assert_eq!(t.resolve_spacing("m").unwrap(), [8.0, 8.0, 8.0, 8.0]);
        // two values: top/bottom, left/right
        assert_eq!(t.resolve_spacing("s m").unwrap(), [4.0, 8.0, 4.0, 8.0]);
        // a length and a slot in one shorthand, as the quote of the default Markdown styles has
        assert_eq!(t.resolve_spacing("0pt 0pt 0pt m").unwrap(), [0.0, 0.0, 0.0, 8.0]);
        assert_eq!(t.resolve_spacing("m 3pt xs").unwrap(), [8.0, 3.0, 2.0, 3.0]);
        // four explicit
        assert_eq!(
            t.resolve_spacing("2pt 4pt 6pt 8pt").unwrap(),
            [2.0, 4.0, 6.0, 8.0]
        );
    }

    #[test]
    fn a_font_measures_each_character_by_its_own_advance_below_and_above_the_latin_table() {
        let advances = HashMap::from([('a', 510), ('ł', 270), ('ɏ', 620), ('ɐ', 530), ('Ж', 880)]);
        let widths = FontWidths::new(300, Vec::new(), advances);
        for (c, advance) in [('a', 510), ('ł', 270), ('ɏ', 620), ('ɐ', 530), ('Ж', 880), ('b', 300), ('Я', 300)] {
            assert_eq!(widths.advance(c), advance, "{c}");
        }
    }

    #[test]
    fn a_font_given_its_ascii_advances_measures_by_them_and_by_its_default_for_the_rest() {
        let ascii: Vec<u16> = (32..=126).map(|cp| cp as u16 * 2).collect();
        let widths = FontWidths::new(400, ascii, HashMap::new());
        assert_eq!(widths.advance('A'), 130);
        assert_eq!(widths.advance('é'), 400);
        assert_eq!(widths.advance('Ж'), 400);
        assert_eq!(FontWidths::default().advance('A'), 0);
    }
}
