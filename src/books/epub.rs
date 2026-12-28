//! Reads e-books. An EPUB is a zip file of web pages, with a list that puts them in order.

use std::io::{Cursor, Read};

use roxmltree::{Document, ParsingOptions};
use zip::ZipArchive;

use super::file::{FileProblem, Inside};

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// More text than any real book. Stops a tiny file that unpacks to something enormous.
const MAX_TEXT: u64 = 100 * 1024 * 1024;

pub fn read(bytes: &[u8]) -> Result<Inside, FileProblem> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| FileProblem::Damaged)?;
    if is_locked(&mut zip) {
        return Err(FileProblem::Locked);
    }
    let container = part(&mut zip, "META-INF/container.xml")?;
    let list_name = parse(&container)?
        .descendants()
        .find(|n| n.has_tag_name_any("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or(FileProblem::Damaged)?
        .to_string();
    let list_text = part(&mut zip, &list_name)?;
    let list = parse(&list_text)?;

    let about = |name: &str| {
        list.descendants()
            .find(|n| n.has_tag_name_any(name))
            .and_then(|n| n.text())
            .map(str::to_string)
    };
    let folder = list_name.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut text = String::new();
    let mut missing = 0;
    let order: Vec<&str> = list
        .descendants()
        .filter(|n| n.has_tag_name_any("itemref"))
        .filter_map(|n| n.attribute("idref"))
        .collect();
    for id in &order {
        let page = list
            .descendants()
            .find(|n| n.has_tag_name_any("item") && n.attribute("id") == Some(id))
            .and_then(|n| n.attribute("href"))
            .ok_or(FileProblem::Damaged)
            .and_then(|href| part(&mut zip, &join(folder, href)));
        match page {
            Ok(page) => {
                text.push_str(&page_text(&page));
                text.push_str("\n\n");
            }
            Err(_) => missing += 1,
        }
        if text.len() as u64 > MAX_TEXT {
            return Err(FileProblem::TooBig);
        }
    }
    // One lost page is no reason to refuse a book. Losing most of them is.
    if order.is_empty() || missing * 2 > order.len() {
        return Err(FileProblem::Damaged);
    }
    Ok(Inside {
        title: about("title"),
        author: about("creator"),
        text,
    })
}

/// Finds elements whatever namespace they are in, since e-books are careless about it.
trait AnyNamespace {
    fn has_tag_name_any(&self, name: &str) -> bool;
}

impl AnyNamespace for roxmltree::Node<'_, '_> {
    fn has_tag_name_any(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}

fn parse(text: &str) -> Result<Document<'_>, FileProblem> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(text, options).map_err(|_| FileProblem::Damaged)
}

/// Copy protection leaves a list of scrambled parts. Scrambled fonts are common and harmless.
fn is_locked(zip: &mut Archive) -> bool {
    if (0..zip.len()).any(|i| zip.by_index_raw(i).is_ok_and(|f| f.encrypted())) {
        return true;
    }
    let Ok(list) = part(zip, "META-INF/encryption.xml") else {
        return false;
    };
    let Ok(list) = parse(&list) else { return true };
    list.descendants()
        .filter(|n| n.has_tag_name_any("CipherReference"))
        .filter_map(|n| n.attribute("URI"))
        .any(|uri| {
            let uri = uri.to_ascii_lowercase();
            [".xhtml", ".html", ".htm", ".xml"]
                .iter()
                .any(|e| uri.ends_with(e))
        })
}

fn part(zip: &mut Archive, name: &str) -> Result<String, FileProblem> {
    let mut file = zip.by_name(name).map_err(|_| FileProblem::Damaged)?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_TEXT)
        .read_to_end(&mut bytes)
        .map_err(|_| FileProblem::Damaged)?;
    let (text, _, _) = encoding_rs::UTF_8.decode(&bytes);
    Ok(text.into_owned())
}

/// Follows a link from inside a folder of the zip file.
fn join(folder: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or(href);
    let mut parts: Vec<String> = folder
        .split('/')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    for piece in href.split('/') {
        match piece {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(unescape_url(name)),
        }
    }
    parts.join("/")
}

/// Turns "%20" and its kind back into letters.
fn unescape_url(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let code = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The words on a web page. Forgiving, because many e-books have untidy pages.
fn page_text(page: &str) -> String {
    const BREAKS: [&str; 16] = [
        "p",
        "div",
        "br",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "li",
        "tr",
        "blockquote",
        "section",
        "article",
        "hr",
        "td",
    ];
    const HIDDEN: [&str; 4] = ["head", "script", "style", "svg"];

    let mut out = String::new();
    let mut rest = page;
    while let Some(at) = rest.find('<') {
        push_words(&mut out, &rest[..at]);
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        if HIDDEN.contains(&name.as_str()) && !closing && !tag.ends_with('/') {
            let close = format!("</{name}");
            // Searched without changing letter case, so positions stay right.
            let skip = rest
                .char_indices()
                .find(|(i, _)| {
                    rest.get(*i..i + close.len())
                        .is_some_and(|s| s.eq_ignore_ascii_case(&close))
                })
                .map_or(rest.len(), |(i, _)| i);
            rest = &rest[skip..];
        } else if BREAKS.contains(&name.as_str()) && !out.is_empty() && !out.ends_with('\n') {
            out.truncate(out.trim_end_matches(' ').len());
            out.push('\n');
        }
    }
    if !rest.starts_with('<') {
        push_words(&mut out, rest);
    }
    out.trim().to_string()
}

fn push_words(out: &mut String, text: &str) {
    let text = unescape(text);
    for c in text.chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with([' ', '\n']) {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
}

/// Turns "&amp;" and its kind back into letters.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let code = name
                .strip_prefix('#')
                .and_then(|n| match n.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => n.parse().ok(),
                });
            let c = code.and_then(char::from_u32).or(match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                "hellip" => Some('…'),
                "lsquo" => Some('‘'),
                "rsquo" => Some('’'),
                "ldquo" => Some('“'),
                "rdquo" => Some('”'),
                "eacute" => Some('é'),
                "egrave" => Some('è'),
                "agrave" => Some('à'),
                "ccedil" => Some('ç'),
                "uuml" => Some('ü'),
                "ouml" => Some('ö'),
                "auml" => Some('ä'),
                _ => None,
            })?;
            Some((c, end + 1))
        });
        match known {
            Some((c, used)) => {
                out.push(c);
                rest = &rest[used..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_words_and_drops_the_rest() {
        let page = "<html><HEAD><title>No</title></HEAD><body><h1>One</h1><!-- <p>no</p> -->\
            <p>Tom &amp; Jerry&#8217;s\n <i>big</i> day</p><script>var x = '<p>';</script><p>End";
        assert_eq!(page_text(page), "One\nTom & Jerry’s big day\nEnd");
        assert_eq!(unescape("a & b &unknown; &#x41;"), "a & b &unknown; A");
    }

    #[test]
    fn follows_links_inside_the_book() {
        assert_eq!(
            join("OEBPS", "text/ch%201.xhtml#top"),
            "OEBPS/text/ch 1.xhtml"
        );
        assert_eq!(join("OEBPS/lists", "../a.xhtml"), "OEBPS/a.xhtml");
        assert_eq!(join("", "100%.html"), "100%.html");
    }
}
