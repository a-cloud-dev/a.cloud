const SAFE_SCHEMES: [&str; 3] = ["http://", "https://", "mailto:"];

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn is_safe(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    SAFE_SCHEMES.iter().any(|scheme| lower.starts_with(scheme))
        && !url.contains(char::is_whitespace)
}

fn take_bracketed(text: &str) -> Option<(&str, &str, usize)> {
    let close = text.find("](")?;
    let end = text[close..].find(')')? + close;
    Some((&text[1..close], &text[close + 2..end], end + 1))
}

fn inline(text: &str, images: usize) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("**")
            && let Some(end) = after.find("**")
            && end > 0
        {
            out.push_str(&format!(
                "<strong>{}</strong>",
                inline(&after[..end], images)
            ));
            rest = &after[end + 2..];
        } else if first == '*'
            && let Some(end) = rest[1..].find('*')
            && end > 0
        {
            out.push_str(&format!("<em>{}</em>", inline(&rest[1..=end], images)));
            rest = &rest[end + 2..];
        } else if rest.starts_with("![")
            && let Some((alt, target, used)) = take_bracketed(&rest[1..])
            && let Some(number) = target
                .strip_prefix("inline:")
                .and_then(|n| n.parse::<usize>().ok())
            && (1..=images).contains(&number)
        {
            out.push_str(&format!(
                "<img src=\"cid:inline{number}\" alt=\"{}\" style=\"max-width:100%\">",
                escape(alt)
            ));
            rest = &rest[1 + used..];
        } else if first == '['
            && let Some((label, target, used)) = take_bracketed(rest)
            && is_safe(target)
        {
            out.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                escape(target),
                escape(label)
            ));
            rest = &rest[used..];
        } else {
            out.push_str(&escape(&first.to_string()));
            rest = &rest[first.len_utf8()..];
        }
    }
    out
}

pub fn to_html(text: &str, images: usize) -> String {
    let mut html =
        String::from("<div style=\"font-family:sans-serif;font-size:14px;line-height:1.5\">");
    let mut list = false;
    let mut quote = false;
    for line in text.replace("\r\n", "\n").lines() {
        let in_list = line.starts_with("- ");
        let in_quote = line.starts_with('>');
        if list && !in_list {
            html.push_str("</ul>");
        }
        if quote && !in_quote {
            html.push_str("</blockquote>");
        }
        if in_list && !list {
            html.push_str("<ul>");
        }
        if in_quote && !quote {
            html.push_str("<blockquote style=\"margin:0 0 0 4px;padding-left:12px;border-left:2px solid #ccc;color:#555\">");
        }
        (list, quote) = (in_list, in_quote);
        if in_list {
            html.push_str(&format!("<li>{}</li>", inline(&line[2..], images)));
        } else if in_quote {
            html.push_str(&format!("{}<br>", inline(line[1..].trim_start(), images)));
        } else if line.trim().is_empty() {
            html.push_str("<br>");
        } else {
            html.push_str(&format!("<div>{}</div>", inline(line, images)));
        }
    }
    if list {
        html.push_str("</ul>");
    }
    if quote {
        html.push_str("</blockquote>");
    }
    html.push_str("</div>");
    html
}

pub fn to_plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("![") {
        out.push_str(&rest[..start]);
        match take_bracketed(&rest[start + 1..]) {
            Some((alt, target, used)) if target.starts_with("inline:") => {
                out.push_str(&format!("[{alt}]"));
                rest = &rest[start + 1 + used..];
            }
            _ => {
                out.push_str("![");
                rest = &rest[start + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}
