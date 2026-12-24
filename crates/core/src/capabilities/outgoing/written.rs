use mailcraft_html::escape;
use serde_json::Value;

use super::{CapabilityError, CapabilityResult};

const MAX_DOCUMENT: usize = 512 * 1024;
const MAX_DEPTH: usize = 32;

fn invalid() -> CapabilityError {
    CapabilityError::Invalid("this is not a text".into())
}

fn text_of<'a>(node: &'a Value, name: &str) -> &'a str {
    node.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn attr<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    node.get("attrs")?.get(name)
}

fn attr_text<'a>(node: &'a Value, name: &str) -> &'a str {
    attr(node, name).and_then(Value::as_str).unwrap_or_default()
}

fn attr_number(node: &Value, name: &str, most: u64) -> u64 {
    attr(node, name)
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, most)
}

fn children(node: &Value) -> &[Value] {
    node.get("content")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn linked(target: &str) -> Option<&str> {
    let target = target.trim();
    let scheme = target.split_once(':')?.0;
    ["http", "https", "mailto"]
        .iter()
        .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
        .then_some(target)
}

fn hex(color: &str) -> Option<&str> {
    let digits = color.strip_prefix('#')?;
    (matches!(digits.len(), 3 | 6) && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(color)
}

fn wrapped(out: &mut String, tag: &str, attributes: &str, inner: impl FnOnce(&mut String)) {
    out.push('<');
    out.push_str(tag);
    out.push_str(attributes);
    out.push('>');
    inner(out);
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
}

fn mark(mark: &Value) -> Option<(&'static str, String)> {
    let tag = match text_of(mark, "type") {
        "bold" => "b",
        "italic" => "i",
        "underline" => "u",
        "strike" => "s",
        "superscript" => "sup",
        "subscript" => "sub",
        "link" => {
            let href = linked(attr_text(mark, "href"))?;
            return Some(("a", format!(" href=\"{}\"", escape(href))));
        }
        "textStyle" => {
            let color = hex(attr_text(mark, "color"))?;
            return Some(("span", format!(" style=\"color:{color}\"")));
        }
        "highlight" => {
            let color = hex(attr_text(mark, "color"))?;
            return Some(("span", format!(" style=\"background-color:{color}\"")));
        }
        _ => return None,
    };
    Some((tag, String::new()))
}

fn words(out: &mut String, node: &Value) {
    let marks: Vec<(&str, String)> = node
        .get("marks")
        .and_then(Value::as_array)
        .map(|marks| marks.iter().take(8).filter_map(mark).collect())
        .unwrap_or_default();
    for (tag, attributes) in &marks {
        out.push_str(&format!("<{tag}{attributes}>"));
    }
    out.push_str(&escape(text_of(node, "text")));
    for (tag, _) in marks.iter().rev() {
        out.push_str(&format!("</{tag}>"));
    }
}

fn aligned(node: &Value) -> &'static str {
    match attr_text(node, "align") {
        "center" => " style=\"text-align:center\"",
        "right" => " style=\"text-align:right\"",
        _ => "",
    }
}

fn list_of(node: &Value) -> Option<(usize, &'static str)> {
    let list = attr(node, "list")?;
    let level = list
        .get("level")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(8);
    let tag = match list.get("kind").and_then(Value::as_str)? {
        "ordered" => "ol",
        _ => "ul",
    };
    Some((usize::try_from(level).unwrap_or(0), tag))
}

fn blocks(out: &mut String, nodes: &[Value], depth: usize) -> CapabilityResult<()> {
    let mut open: Vec<&'static str> = Vec::new();
    for node in nodes {
        let list = list_of(node);
        let wanted = list.map_or(0, |(level, _)| level + 1);
        while open.len() > wanted
            || (open.len() == wanted && list.is_some_and(|(_, tag)| open.last() != Some(&tag)))
        {
            if let Some(tag) = open.pop() {
                out.push_str(&format!("</{tag}>"));
            }
        }
        if let Some((_, tag)) = list {
            while open.len() < wanted {
                out.push_str(&format!("<{tag}>"));
                open.push(tag);
            }
            wrapped(out, "li", "", |out| {
                children(node).iter().for_each(|child| inline(out, child));
            });
        } else {
            one(out, node, depth + 1)?;
        }
    }
    for tag in open.iter().rev() {
        out.push_str(&format!("</{tag}>"));
    }
    Ok(())
}

fn inline(out: &mut String, node: &Value) {
    match text_of(node, "type") {
        "text" => words(out, node),
        "hardBreak" => out.push_str("<br>"),
        "tab" => out.push_str("&#9;"),
        "mention" => out.push_str(&escape(&format!("@{}", attr_text(node, "label")))),
        "due" => out.push_str(&escape(attr_text(node, "date"))),
        "status" => out.push_str(&escape(attr_text(node, "text"))),
        "image" => {
            if let Some(id) = attr_text(node, "src").strip_prefix("cid:") {
                out.push_str(&format!(
                    "<img src=\"cid:{}\" alt=\"{}\">",
                    escape(id),
                    escape(attr_text(node, "alt"))
                ));
            }
        }
        _ => {}
    }
}

fn one(out: &mut String, node: &Value, depth: usize) -> CapabilityResult<()> {
    if depth > MAX_DEPTH {
        return Err(invalid());
    }
    let mut inside = Ok(());
    let inline_all = |out: &mut String| children(node).iter().for_each(|child| inline(out, child));
    match text_of(node, "type") {
        "paragraph" => wrapped(out, "p", aligned(node), |out| {
            if children(node).is_empty() {
                out.push_str("<br>");
            }
            inline_all(out);
        }),
        "heading" => {
            let tag = format!("h{}", attr_number(node, "level", 6));
            wrapped(out, &tag, aligned(node), inline_all);
        }
        "codeBlock" => wrapped(out, "pre", "", inline_all),
        "table" => wrapped(out, "table", " border=\"1\"", |out| {
            inside = blocks(out, children(node), depth);
        }),
        "tableRow" => wrapped(out, "tr", "", |out| {
            inside = blocks(out, children(node), depth);
        }),
        "tableCell" => {
            let spans = format!(
                " colspan=\"{}\" rowspan=\"{}\"",
                attr_number(node, "colspan", 64),
                attr_number(node, "rowspan", 200)
            );
            wrapped(out, "td", &spans, |out| {
                inside = blocks(out, children(node), depth);
            });
        }
        "panel" | "expand" => wrapped(out, "div", "", |out| {
            inside = blocks(out, children(node), depth);
        }),
        "expandTitle" => wrapped(out, "p", "", inline_all),
        _ => inline(out, node),
    }
    inside
}

pub(super) fn html_of_document(document: &str) -> CapabilityResult<String> {
    if document.len() > MAX_DOCUMENT {
        return Err(CapabilityError::Limit("the message is too long".into()));
    }
    let root: Value = serde_json::from_str(document).map_err(|_| invalid())?;
    if text_of(&root, "type") != "doc" {
        return Err(invalid());
    }
    let mut out = String::new();
    blocks(&mut out, children(&root), 0)?;
    Ok(out)
}

#[cfg(test)]
#[path = "written_tests.rs"]
mod tests;
