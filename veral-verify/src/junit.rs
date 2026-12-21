//! A small tolerant reader of the XML of a `JUnit` result file (cargo-nextest writes it).
//!
//! It builds the tree of elements with their attributes and text and ignores what it does not need: comments, processing
//! instructions, a document type line, unknown elements and attributes. It never expands an entity of its own (only the five
//! predefined ones and numbers), so a result file cannot make it grow. A tag that is not closed, an end tag that closes another
//! tag, an attribute without a value, text outside the root element, no root element at all, or more than `MAX_DEPTH` open
//! elements is refused. The tree is built with a stack of open elements, never by recursion.

use crate::refusal::Refusal;

/// How many elements may be open at once.
pub const MAX_DEPTH: usize = 64;

/// One element of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The tag name.
    pub name: String,
    /// The attributes, in the order written.
    pub attributes: Vec<(String, String)>,
    /// The text directly inside the element (the pieces joined, CDATA included).
    pub text: String,
    /// The child elements, in the order written.
    pub children: Vec<Element>,
}

impl Element {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            attributes: Vec::new(),
            text: String::new(),
            children: Vec::new(),
        }
    }

    /// The value of an attribute.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(each, _)| each == name)
            .map(|(_, value)| value.as_str())
    }

    /// Every element of a name below this one, in the order written (this one included when it has the name).
    pub fn collect<'a>(&'a self, name: &str, into: &mut Vec<&'a Element>) {
        if self.name == name {
            into.push(self);
        }
        for child in &self.children {
            child.collect(name, into);
        }
    }

    /// The first element below this one (this one included) that has one of the names.
    #[must_use]
    pub fn first_named(&self, names: &[&str]) -> Option<&Element> {
        if names.contains(&self.name.as_str()) {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.first_named(names))
    }

    /// The name of the first element below this one (this one included) that has one of the names.
    #[must_use]
    pub fn first_of(&self, names: &[&str]) -> Option<&str> {
        self.first_named(names).map(|element| element.name.as_str())
    }
}

fn fault(what: &str) -> Refusal {
    Refusal::new(format!("result file: it is not well formed XML ({what})"))
}

/// Reads the text as one document. The element returned is a stand-in that holds the root element as its only child.
pub fn parse(text: &str) -> Result<Element, Refusal> {
    let mut open = vec![Element::new("#document")];
    let mut position = 0;
    while position < text.len() {
        let rest = &text[position..];
        let current = open.last_mut().ok_or_else(|| fault("internal"))?;
        if !rest.starts_with('<') {
            let end = rest.find('<').unwrap_or(rest.len());
            current.text.push_str(&unescape(&rest[..end]));
            position += end;
        } else if let Some(after) = rest.strip_prefix("<!--") {
            position += 4
                + after
                    .find("-->")
                    .ok_or_else(|| fault("a comment is not closed"))?
                + 3;
        } else if let Some(after) = rest.strip_prefix("<![CDATA[") {
            let end = after
                .find("]]>")
                .ok_or_else(|| fault("a CDATA section is not closed"))?;
            current.text.push_str(&after[..end]);
            position += 9 + end + 3;
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            let end = rest
                .find('>')
                .ok_or_else(|| fault("a declaration is not closed"))?;
            position += end + 1;
        } else if let Some(after) = rest.strip_prefix("</") {
            let end = after.find('>').ok_or_else(|| fault("an end tag is not closed"))?;
            let name = after[..end].trim();
            if open.len() < 2 || open.last().is_none_or(|element| element.name != name) {
                return Err(fault(&format!("the end tag `{name}` closes no open tag")));
            }
            let closed = open.pop().ok_or_else(|| fault("internal"))?;
            open.last_mut()
                .ok_or_else(|| fault("internal"))?
                .children
                .push(closed);
            position += 2 + end + 1;
        } else {
            let end = tag_end(rest).ok_or_else(|| fault("a tag is not closed"))?;
            let (element, self_closing) = start_tag(&rest[1..end])?;
            if self_closing {
                current.children.push(element);
            } else if open.len() > MAX_DEPTH {
                return Err(fault(&format!("more than {MAX_DEPTH} elements are open at once")));
            } else {
                open.push(element);
            }
            position += end + 1;
        }
    }
    let [document] = open.as_mut_slice() else {
        return Err(fault("a tag is never closed"));
    };
    if !document.text.trim().is_empty() {
        return Err(fault("there is text outside the root element"));
    }
    if document.children.is_empty() {
        return Err(fault("there is no root element"));
    }
    Ok(std::mem::replace(document, Element::new("")))
}

/// The index of the `>` that ends the tag that starts the text, outside quotes.
fn tag_end(rest: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (index, byte) in rest.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), found) if found == open => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return Some(index),
            _ => {}
        }
    }
    None
}

/// The element of the text between `<` and `>`, and whether it closes itself.
fn start_tag(inner: &str) -> Result<(Element, bool), Refusal> {
    let trimmed = inner.trim_end();
    let (body, self_closing) = trimmed
        .strip_suffix('/')
        .map_or((trimmed, false), |body| (body, true));
    let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
    let name = &body[..name_end];
    if name.is_empty() {
        return Err(fault("a tag has no name"));
    }
    let mut element = Element::new(name);
    let mut rest = body[name_end..].trim_start();
    while !rest.is_empty() {
        let equals = rest.find('=').ok_or_else(|| fault("an attribute has no value"))?;
        let key = rest[..equals].trim_end();
        if key.is_empty() || key.contains(char::is_whitespace) {
            return Err(fault("an attribute has no value"));
        }
        let after = rest[equals + 1..].trim_start();
        let quote = after.chars().next().filter(|each| *each == '"' || *each == '\'');
        let quote = quote.ok_or_else(|| fault("an attribute value is not quoted"))?;
        let value_end = after[1..]
            .find(quote)
            .ok_or_else(|| fault("an attribute value is not closed"))?;
        element
            .attributes
            .push((key.to_string(), unescape(&after[1..=value_end])));
        rest = after[value_end + 2..].trim_start();
    }
    Ok((element, self_closing))
}

/// The text with the five predefined entities and numeric references replaced; any other `&` is kept as it is.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        rest = &rest[index..];
        let replaced = rest
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| entity(&rest[1..end]).map(|each| (each, end)));
        if let Some((each, end)) = replaced {
            out.push(each);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}
