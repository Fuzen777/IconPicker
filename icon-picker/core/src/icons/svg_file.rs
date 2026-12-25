//! An SVG parsed and cleaned of everything that reaches outside the file (other files, the network, stylesheets, fonts,
//! scripts), ready to render or recolor.
//!
//! The elevated copy of the app draws the SVGs it is handed with administrator rights, and a folder search must never
//! start a download, so nothing outside the file may load. The renderer has its own switches too (`svg_renderer`).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};
use roxmltree::{Document, Node, ParsingOptions};

use super::svg_css::CssVariables;

/// The largest SVG the app opens.
const MAXIMUM_FILE_SIZE: u64 = 16 * 1024 * 1024;

/// Drawing nested elements is recursive: a much deeper document would overflow the stack, which can't be caught.
const MAXIMUM_DEPTH: usize = 256;

/// Same-file references (`<use>`, patterns, masks) multiply what is drawn; a few chained ones would take minutes and
/// gigabytes.
const MAXIMUM_DRAWN_ELEMENTS: usize = 100_000;

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

const PAINT_ATTRIBUTES: [&str; 5] = ["fill", "stroke", "stop-color", "flood-color", "color"];

static LENGTH: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^([+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)\s*([a-zA-Z%]*)$"));
/// fill, stroke, stop-color, flood-color and color declarations inside `style=""` or `<style>`. What comes before the name
/// is captured, so `background-color` can be told apart.
static PAINT_DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r#"(?i)(^|[^\w-])(fill|stroke|stop-color|flood-color|color)\s*:\s*([^;}"]+)"#)
});
static URL: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?i)url\(\s*(?:'([^']*)'|"([^"]*)"|([^'")]*))\s*\)"#));
static IMPORT_RULE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)@import[^;]*;?"));
static FONT_FACE_RULE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)@font-face\s*\{[^}]*\}"));

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is valid")
}

/// The size an SVG's content is drawn in, in its own units: its viewBox, or else its width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgBox {
    pub width: f32,
    pub height: f32,
}

impl SvgBox {
    pub fn is_nearly_square(&self) -> bool {
        let longest = self.width.max(self.height);
        longest - self.width.min(self.height) <= longest * 0.05
    }
}

/// An element of the cleaned document, in the SVG namespace.
#[derive(Debug, Clone)]
struct Element {
    name: String,
    /// `xlink:` and `xml:` attributes keep that prefix.
    attributes: Vec<(String, String)>,
    children: Vec<Content>,
}

#[derive(Debug, Clone)]
enum Content {
    Element(Element),
    Text(String),
}

impl Element {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value.as_str()))
    }

    fn set_attribute(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|(key, _)| key == name) {
            Some((_, current)) => value.clone_into(current),
            None => self.attributes.push((name.to_owned(), value.to_owned())),
        }
    }

    fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|child| match child {
            Content::Element(element) => Some(element),
            Content::Text(_) => None,
        })
    }

    /// Calls `visit` for this element and every one inside it.
    fn visit<'a>(&'a self, visit: &mut impl FnMut(&'a Element)) {
        visit(self);
        for element in self.elements() {
            element.visit(visit);
        }
    }

    fn visit_mut(&mut self, visit: &mut impl FnMut(&mut Element)) {
        visit(self);
        for child in &mut self.children {
            if let Content::Element(element) = child {
                element.visit_mut(visit);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SvgFile {
    root: Element,
}

impl SvgFile {
    /// The SVG in the bytes, cleaned, or none when they aren't a readable SVG or it is too deep or too large to draw.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let text = decode_xml(bytes)?;
        let options = ParsingOptions {
            // Entities some editors define (Illustrator's &ns_svg;) are read; without a resolver, none loads a file.
            allow_dtd: true,
            entity_resolver: None,
            ..ParsingOptions::default()
        };
        let document = Document::parse_with_options(&text, options).ok()?;
        let root = document.root_element();
        if root.tag_name().name() != "svg" || !is_svg_element(root) || is_too_deep(root) {
            return None;
        }
        let variables = collect_variables(root);
        let svg = Self {
            root: clean_element(root, &variables),
        };
        svg.is_within_drawing_limits().then_some(svg)
    }

    /// The SVG file, cleaned, or none when it can't be read, is too large or isn't a readable SVG.
    pub fn load(path: &Path) -> Option<Self> {
        if fs::metadata(path).ok()?.len() > MAXIMUM_FILE_SIZE {
            return None;
        }
        Self::parse(&fs::read(path).ok()?)
    }

    /// The size an SVG file's content is drawn in, reading only its first element. None when it can't be read, isn't an SVG
    /// or doesn't say.
    pub fn read_box(path: &Path) -> Option<SvgBox> {
        let bytes = fs::read(path).ok()?;
        let text = decode_xml(&bytes)?;
        let options = ParsingOptions {
            allow_dtd: true,
            entity_resolver: None,
            ..ParsingOptions::default()
        };
        let document = close_first_element(&text)?;
        let document = Document::parse_with_options(&document, options).ok()?;
        let root = document.root_element();
        if root.tag_name().name() != "svg" {
            return None;
        }
        read_box(
            root.attribute("viewBox"),
            root.attribute("width"),
            root.attribute("height"),
        )
    }

    /// The size the content is drawn in, or none when the SVG doesn't say.
    pub fn view_box(&self) -> Option<SvgBox> {
        read_box(
            self.root.attribute("viewBox"),
            self.root.attribute("width"),
            self.root.attribute("height"),
        )
    }

    /// Whether the SVG uses masks, whose own black and white paints decide what shows: recoloring would fill in their
    /// cut-outs.
    pub fn has_mask(&self) -> bool {
        let mut has_mask = false;
        self.root
            .visit(&mut |element| has_mask |= element.name == "mask");
        has_mask
    }

    /// The cleaned SVG as XML.
    pub fn to_xml(&self) -> String {
        let mut xml = String::new();
        write_element(&self.root, true, &mut xml);
        xml
    }

    /// A copy with every solid paint (attributes, inline styles, `<style>` rules, gradient stops, currentColor) replaced
    /// by one color, such as `#1E90FF`. The root gets the color and a fill too, so SVGs with no color at all, and
    /// templates that draw nothing until colored (`context-fill`), are recolored as well.
    pub fn recolor(&self, color: &str) -> Self {
        let mut root = self.root.clone();
        root.visit_mut(&mut |element| {
            for (name, value) in &mut element.attributes {
                if PAINT_ATTRIBUTES.contains(&name.as_str()) && is_replaceable_paint(value) {
                    color.clone_into(value);
                } else if name == "style" {
                    *value = replace_paint_declarations(value, color);
                }
            }
            if element.name == "style" {
                for child in &mut element.children {
                    if let Content::Text(css) = child {
                        *css = replace_paint_declarations(css, color);
                    }
                }
            }
        });
        root.set_attribute("color", color);
        let style_sets_fill = root
            .attribute("style")
            .is_some_and(|style| style.to_ascii_lowercase().contains("fill"));
        if root.attribute("fill").is_none() && !style_sets_fill {
            root.set_attribute("fill", color);
        }
        Self { root }
    }

    /// Whether the document draws at most `MAXIMUM_DRAWN_ELEMENTS` elements, no deeper than `MAXIMUM_DEPTH`, counting
    /// each same-file reference as a copy of what it points to. A `<use>` loop counts as too much.
    fn is_within_drawing_limits(&self) -> bool {
        let mut elements_by_id = HashMap::new();
        self.root.visit(&mut |element| {
            if let Some(id) = element.attribute("id") {
                elements_by_id.entry(id).or_insert(element);
            }
        });
        let mut measurer = DrawingMeasurer {
            elements_by_id,
            measured: HashMap::new(),
            measuring: HashSet::new(),
        };
        measurer.measure(&self.root, 1).is_some()
    }
}

#[derive(Clone, Copy)]
struct DrawnSize {
    depth: usize,
    count: usize,
}

struct DrawingMeasurer<'a> {
    elements_by_id: HashMap<&'a str, &'a Element>,
    /// By address: each element is one object of the document, which doesn't change meanwhile.
    measured: HashMap<*const Element, DrawnSize>,
    measuring: HashSet<*const Element>,
}

impl<'a> DrawingMeasurer<'a> {
    /// None when it is too much. Recursion stays within `MAXIMUM_DEPTH` levels, references included.
    fn measure(&mut self, element: &'a Element, level: usize) -> Option<DrawnSize> {
        if level > MAXIMUM_DEPTH {
            return None;
        }
        let key = std::ptr::from_ref(element);
        if let Some(size) = self.measured.get(&key) {
            return Some(*size);
        }
        if !self.measuring.insert(key) {
            return None;
        }
        let mut size = DrawnSize { depth: 1, count: 1 };
        for part in self.parts(element) {
            let part_size = self.measure(part, level + 1)?;
            size.depth = size.depth.max(part_size.depth + 1);
            size.count += part_size.count;
            if size.count > MAXIMUM_DRAWN_ELEMENTS || size.depth > MAXIMUM_DEPTH {
                return None;
            }
        }
        self.measuring.remove(&key);
        self.measured.insert(key, size);
        Some(size)
    }

    /// What drawing an element draws: what it links to, the masks, patterns and so on it uses, and its children.
    fn parts(&self, element: &'a Element) -> Vec<&'a Element> {
        let find = |id: &str| self.elements_by_id.get(id.trim()).copied();
        let linked = element
            .attributes
            .iter()
            .filter(|(name, _)| matches!(name.as_str(), "href" | "xlink:href"))
            .filter_map(|(_, link)| find(link.trim().strip_prefix('#')?));
        let used = element
            .attributes
            .iter()
            .flat_map(|(_, value)| URL.captures_iter(value))
            .filter_map(|url| find(url_target(&url).trim().strip_prefix('#')?))
            // A mask or pattern inside itself is the renderer's to refuse: it draws the rest of the file.
            .filter(|target| !self.measuring.contains(&std::ptr::from_ref(*target)));
        linked.chain(used).chain(element.elements()).collect()
    }
}

/// The document's text: UTF-8 unless a byte order mark or the XML declaration says otherwise.
fn decode_xml(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let declared = || {
        let start = &bytes[..bytes.len().min(200)];
        let declaration = start.strip_prefix(b"<?xml")?;
        let declaration = String::from_utf8_lossy(declaration.split(|byte| *byte == b'>').next()?);
        let (_, name) = declaration.split_once("encoding")?;
        let name = name.trim_start().strip_prefix('=')?.trim_start();
        let name = name.trim_start_matches(['"', '\'']);
        encoding_rs::Encoding::for_label(name.split(['"', '\'']).next()?.as_bytes())
    };
    let (encoding, mark_length) = encoding_rs::Encoding::for_bom(bytes)
        .or_else(|| declared().map(|encoding| (encoding, 0)))
        .unwrap_or((encoding_rs::UTF_8, 0));
    let text = &bytes[mark_length..];
    encoding.decode_without_bom_handling_and_without_replacement(text)
}

/// The document up to its first element's opening tag, closed there. None when it has no complete one.
fn close_first_element(xml: &str) -> Option<String> {
    let mut start = 0;
    loop {
        start += xml[start..].find('<')?;
        let rest = &xml[start..];
        let length = if rest.starts_with("<?") {
            rest.find("?>")? + 2
        } else if rest.starts_with("<!--") {
            rest.find("-->")? + 3
        } else {
            tag_length(rest)?
        };
        if rest[1..].starts_with(['!', '?']) {
            start += length;
            continue;
        }
        let end = start + length - 1;
        let tag = xml[..end].trim_end_matches('/');
        return Some(format!("{tag}/>"));
    }
}

/// The length of the tag or DOCTYPE the text starts with. A `>` in quotes or in the DOCTYPE's brackets doesn't end it.
fn tag_length(xml: &str) -> Option<usize> {
    let mut quote = None;
    let mut is_in_brackets = false;
    for (index, byte) in xml.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), _) if byte == open => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'[') => is_in_brackets = true,
            (None, b']') => is_in_brackets = false,
            (None, b'>') if !is_in_brackets => return Some(index + 1),
            _ => {}
        }
    }
    None
}

/// Whether an element is in the SVG namespace, or in none, as in files whose root has no `xmlns`.
fn is_svg_element(node: Node<'_, '_>) -> bool {
    matches!(node.tag_name().namespace(), None | Some(SVG_NAMESPACE))
}

/// Checked without recursion, before anything recursive touches the document.
fn is_too_deep(root: Node<'_, '_>) -> bool {
    let mut pending = vec![(root, 1)];
    while let Some((node, depth)) = pending.pop() {
        if depth > MAXIMUM_DEPTH {
            return true;
        }
        let children = node.children().filter(Node::is_element);
        pending.extend(children.map(|child| (child, depth + 1)));
    }
    false
}

/// A copy of an element without every way an SVG can load something else: links to other files or the web (only same-file
/// `#id` and embedded `data:` links stay), `url()` references to other files, imported stylesheets, web fonts, scripts and
/// event handlers. Comments, processing instructions (stylesheet links among them), the DOCTYPE and other programs'
/// elements aren't copied either.
fn clean_element(node: Node<'_, '_>, variables: &CssVariables<'_>) -> Element {
    let name = node.tag_name().name().to_owned();
    let attributes = node
        .attributes()
        .filter_map(|attribute| {
            let name = attribute.name();
            let is_external_link = name == "href" && !is_same_file_link(attribute.value());
            if is_external_link || name.to_ascii_lowercase().starts_with("on") {
                return None;
            }
            let name = match attribute.namespace() {
                None | Some(SVG_NAMESPACE) => name.to_owned(),
                Some(XLINK_NAMESPACE) => format!("xlink:{name}"),
                Some(XML_NAMESPACE) => format!("xml:{name}"),
                Some(_) => return None,
            };
            // Variables come first: one could hold a `url()`.
            let value = if name == "style" {
                variables.simplify_css(attribute.value())
            } else {
                variables.simplify_attribute(attribute.value())?
            };
            Some((name, remove_external_urls(&value).into_owned()))
        })
        .collect();
    let is_style = name == "style";
    let children = node
        .children()
        .filter_map(|child| {
            if child.is_text() {
                let text = child.text().unwrap_or_default();
                let text = if is_style {
                    clean_css(text, variables)
                } else {
                    text.to_owned()
                };
                return Some(Content::Text(text));
            }
            let is_kept =
                child.is_element() && is_svg_element(child) && child.tag_name().name() != "script";
            is_kept.then(|| Content::Element(clean_element(child, variables)))
        })
        .collect();
    Element {
        name,
        attributes,
        children,
    }
}

fn collect_variables<'a>(root: Node<'a, '_>) -> CssVariables<'a> {
    let mut variables = CssVariables::default();
    for node in root.descendants() {
        if let Some(style) = node.attribute("style") {
            variables.collect(style);
        }
        if node.is_text()
            && node
                .parent()
                .is_some_and(|parent| parent.tag_name().name() == "style")
        {
            variables.collect(node.text().unwrap_or_default());
        }
    }
    variables
}

fn clean_css(css: &str, variables: &CssVariables<'_>) -> String {
    let without_imports = IMPORT_RULE.replace_all(css, "");
    let without_fonts = FONT_FACE_RULE.replace_all(&without_imports, "");
    remove_external_urls(&variables.simplify_css(&without_fonts)).into_owned()
}

fn is_same_file_link(link: &str) -> bool {
    let link = link.trim();
    let is_data = link
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("data:"));
    link.starts_with('#') || is_data
}

fn url_target<'a>(url: &'a Captures<'_>) -> &'a str {
    (1..=3)
        .find_map(|group| url.get(group))
        .map_or("", |target| target.as_str())
}

fn remove_external_urls(value: &str) -> Cow<'_, str> {
    URL.replace_all(value, |url: &Captures<'_>| {
        if url_target(url).trim().starts_with('#') {
            url[0].to_owned()
        } else {
            "none".to_owned()
        }
    })
}

fn write_element(element: &Element, is_root: bool, xml: &mut String) {
    xml.push('<');
    xml.push_str(&element.name);
    if is_root {
        xml.push_str(&format!(
            " xmlns=\"{SVG_NAMESPACE}\" xmlns:xlink=\"{XLINK_NAMESPACE}\""
        ));
    }
    for (name, value) in &element.attributes {
        xml.push(' ');
        xml.push_str(name);
        xml.push_str("=\"");
        write_escaped(value, xml);
        xml.push('"');
    }
    xml.push('>');
    for child in &element.children {
        match child {
            Content::Element(element) => write_element(element, false, xml),
            Content::Text(text) => write_escaped(text, xml),
        }
    }
    xml.push_str("</");
    xml.push_str(&element.name);
    xml.push('>');
}

fn write_escaped(text: &str, xml: &mut String) {
    for character in text.chars() {
        match character {
            '&' => xml.push_str("&amp;"),
            '<' => xml.push_str("&lt;"),
            '>' => xml.push_str("&gt;"),
            '"' => xml.push_str("&quot;"),
            // Written as they are, these would be read back as spaces in an attribute.
            '\t' => xml.push_str("&#9;"),
            '\n' => xml.push_str("&#10;"),
            '\r' => xml.push_str("&#13;"),
            _ => xml.push(character),
        }
    }
}

fn read_box(view_box: Option<&str>, width: Option<&str>, height: Option<&str>) -> Option<SvgBox> {
    let is_usable = |length: &f32| length.is_finite() && *length > 0.0;
    if let Some(view_box) = view_box {
        let numbers: Vec<&str> = view_box
            .split([' ', ',', '\t', '\n', '\r'])
            .filter(|part| !part.is_empty())
            .collect();
        if let [_, _, width, height] = numbers[..]
            && let Some(width) = width.parse().ok().filter(is_usable)
            && let Some(height) = height.parse().ok().filter(is_usable)
        {
            return Some(SvgBox { width, height });
        }
    }
    let width = width.and_then(length_to_pixels).filter(is_usable);
    let height = height.and_then(length_to_pixels).filter(is_usable);
    Some(SvgBox {
        width: width.or(height)?,
        height: height.or(width)?,
    })
}

/// None for percentages and anything else that gives no size of its own.
fn length_to_pixels(length: &str) -> Option<f32> {
    let parts = LENGTH.captures(length.trim())?;
    let pixels_per_unit = match parts[2].to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" | "em" => 16.0,
        "mm" => 96.0 / 25.4,
        "cm" => 96.0 / 2.54,
        "in" => 96.0,
        "ex" => 8.0,
        _ => return None,
    };
    Some(parts[1].parse::<f32>().ok()? * pixels_per_unit)
}

fn is_replaceable_paint(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    !matches!(value.as_str(), "" | "none" | "transparent" | "inherit") && !value.starts_with("url(")
}

fn replace_paint_declarations(css: &str, color: &str) -> String {
    PAINT_DECLARATION
        .replace_all(css, |declaration: &Captures<'_>| {
            if is_replaceable_paint(&declaration[3]) {
                format!("{}{}:{color}", &declaration[1], &declaration[2])
            } else {
                declaration[0].to_owned()
            }
        })
        .into_owned()
}
