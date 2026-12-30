//! What an answer was made from, checked against what Claude really did.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::claude::{Reply, WebPage, same_page};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Research {
    /// Made from these web pages. Every one of them was opened.
    Pages(Vec<WebPage>),
    /// The web was searched, but nothing useful was found.
    NothingFound,
    /// The web could not be reached.
    NoWeb,
}

/// A page Claude says it used.
#[derive(Debug, Clone, Deserialize)]
pub struct Cited {
    pub name: String,
    pub url: String,
}

pub fn cited_schema() -> Value {
    json!({
        "type": "array",
        "description": "Every web page you opened and used for this answer. Empty if there are none.",
        "items": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "The page's title and site"},
                "url": {"type": "string", "description": "The exact web address you opened"}
            },
            "required": ["name", "url"]
        }
    })
}

pub const HOW_TO_RESEARCH: &str = "\
Research it first:
- Search the web. Then open two to four of the most useful pages with WebFetch, all at once. A search result on its own is not enough: open the page.
- Prefer sources a teacher would accept: encyclopedias, universities, public bodies, museums, journals, respected news. Use more than one site.
- Build the answer on what the pages say, not on memory alone.
- List a page in \"pages_used\" only if it opened and you used it. Never list a page you did not open.
- If a page does not open, try another. If nothing opens or nothing useful turns up, leave \"pages_used\" empty and answer from what you know well.";

impl Research {
    /// Keeps only the pages that really opened, whatever Claude claims.
    pub fn check(cited: &[Cited], reply: &Reply) -> Research {
        let pages: Vec<WebPage> = reply
            .opened
            .iter()
            .filter_map(|page| {
                let claim = cited.iter().find(|c| same_page(&c.url, &page.url))?;
                // The page's own title is best. Claude's name for it is next.
                let name = [page.name.trim(), claim.name.trim(), &page.url]
                    .into_iter()
                    .find(|n| !n.is_empty())?;
                Some(WebPage {
                    name: name.to_string(),
                    url: page.url.clone(),
                })
            })
            .collect();
        if !pages.is_empty() {
            Research::Pages(pages)
        } else if reply.opened.is_empty() && reply.web_failures > 0 {
            Research::NoWeb
        } else {
            Research::NothingFound
        }
    }

    pub fn pages(&self) -> &[WebPage] {
        match self {
            Research::Pages(pages) => pages,
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str, url: &str) -> WebPage {
        WebPage {
            name: name.into(),
            url: url.into(),
        }
    }

    fn cited(url: &str) -> Cited {
        Cited {
            name: "Claude's name".into(),
            url: url.into(),
        }
    }

    #[test]
    fn invented_pages_are_dropped() {
        let reply = Reply {
            opened: vec![
                page("Real", "https://www.a.example/x/"),
                page("", "https://b.example/y"),
            ],
            searches: 1,
            ..Reply::default()
        };
        let claims = [
            cited("https://a.example/x#top"),
            cited("https://b.example/y"),
            cited("https://made.up/z"),
        ];
        let research = Research::check(&claims, &reply);
        assert_eq!(
            research.pages(),
            [
                page("Real", "https://www.a.example/x/"),
                page("Claude's name", "https://b.example/y")
            ]
        );
    }

    #[test]
    fn says_why_there_are_no_pages() {
        let nothing = Reply {
            searches: 2,
            ..Reply::default()
        };
        assert_eq!(
            Research::check(&[cited("https://made.up")], &nothing),
            Research::NothingFound
        );
        let opened = Reply {
            opened: vec![page("x", "https://a.example")],
            ..Reply::default()
        };
        assert_eq!(Research::check(&[], &opened), Research::NothingFound);
        let broken = Reply {
            searches: 1,
            web_failures: 3,
            ..Reply::default()
        };
        assert_eq!(Research::check(&[], &broken), Research::NoWeb);
    }
}
