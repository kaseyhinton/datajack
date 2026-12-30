//! Free classic books from Project Gutenberg.
//!
//! Its web site is for people, and blocks programs. For programs it offers a catalog file,
//! renewed every week, and mirror sites that hold the books. So the search happens here, in
//! our own copy of the catalog, and only the one chosen book is fetched, from a mirror.
//! See https://www.gutenberg.org/policy/robot_access.html

use std::fs;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use flate2::read::GzDecoder;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

const CATALOG: &str = "https://www.gutenberg.org/cache/epub/feeds/pg_catalog.csv.gz";
const MIRROR: &str = "https://gutenberg.pglaf.org";
/// The catalog is renewed once a week, so asking more often is no use.
const CATALOG_LIFE: Duration = Duration::from_secs(7 * 24 * 3600);
/// Mirrors can be slow, and War and Peace is over three million letters.
const TIME_LIMIT: Duration = Duration::from_secs(180);

/// A book in the library.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Match {
    pub id: u32,
    /// Other editions of the same book, in case this one has no text.
    pub others: Vec<u32>,
    pub title: String,
    pub author: String,
    /// The language's short code, such as "en".
    pub language: String,
    /// Whether the title is exactly what was asked for.
    pub exact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryProblem {
    /// The library does not have it.
    NoMatch,
    /// The library could not be reached.
    Unreachable,
}

#[derive(Debug, Clone)]
pub struct Library {
    folder: PathBuf,
    catalog: String,
    mirror: String,
}

impl Default for Library {
    fn default() -> Self {
        Library::new(crate::paths::home().join("gutenberg"), CATALOG, MIRROR)
    }
}

impl Library {
    /// `folder` is where the catalog is kept between visits.
    pub fn new(folder: impl Into<PathBuf>, catalog: &str, mirror: &str) -> Self {
        Library {
            folder: folder.into(),
            catalog: catalog.into(),
            mirror: mirror.into(),
        }
    }

    /// Every book whose title, and author if given, holds all the words. Best match first.
    pub fn search(&self, title: &str, author: &str) -> Result<Vec<Match>, LibraryProblem> {
        let found = look_up(&self.catalog()?, title, author);
        if found.is_empty() {
            Err(LibraryProblem::NoMatch)
        } else {
            Ok(found)
        }
    }

    /// The full text of a book, without the library's own notices around it.
    pub fn text(&self, id: u32) -> Result<String, LibraryProblem> {
        let folders: String = {
            let digits = id.to_string();
            let lead = &digits[..digits.len() - 1];
            let lead = if lead.is_empty() { "0" } else { lead };
            lead.chars().map(|c| format!("{c}/")).collect()
        };
        let places = [
            format!("{}/cache/epub/{id}/pg{id}.txt", self.mirror),
            format!("{}/{folders}{id}/{id}-0.txt", self.mirror),
            format!("{}/{folders}{id}/{id}.txt", self.mirror),
        ];
        for place in places {
            match fetch(&place) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    return Ok(without_notices(&text).to_string());
                }
                Err(Missing::NotThere) => continue,
                Err(Missing::Unreachable) => return Err(LibraryProblem::Unreachable),
            }
        }
        // Some entries are only sound or pictures.
        Err(LibraryProblem::NoMatch)
    }

    /// The full text of a match, from the first edition that has one.
    pub fn text_of(&self, book: &Match) -> Result<String, LibraryProblem> {
        std::iter::once(&book.id)
            .chain(book.others.iter().take(4))
            .map(|id| self.text(*id))
            .find(|t| *t != Err(LibraryProblem::NoMatch))
            .unwrap_or(Err(LibraryProblem::NoMatch))
    }

    /// The catalog, from our copy if it is fresh.
    fn catalog(&self) -> Result<Vec<u8>, LibraryProblem> {
        let file = self.folder.join("catalog.csv.gz");
        let age = fs::metadata(&file)
            .and_then(|m| m.modified())
            .ok()
            .map(|at| SystemTime::now().duration_since(at).unwrap_or_default());
        let ours = || fs::read(&file).ok().and_then(|b| unpack(&b));
        if age.is_some_and(|a| a < CATALOG_LIFE)
            && let Some(catalog) = ours()
        {
            return Ok(catalog);
        }
        let fresh = fetch(&self.catalog).ok();
        if let Some((packed, catalog)) = fresh.and_then(|b| unpack(&b).map(|c| (b, c))) {
            // Failing to keep a copy only means fetching it again next time.
            let part = self.folder.join("catalog.part");
            let _ = fs::create_dir_all(&self.folder)
                .and_then(|()| fs::write(&part, packed))
                .and_then(|()| fs::rename(&part, &file));
            return Ok(catalog);
        }
        // An old catalog is far better than none.
        ours().ok_or(LibraryProblem::Unreachable)
    }
}

fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    GzDecoder::new(Cursor::new(packed))
        .read_to_end(&mut out)
        .ok()?;
    out.starts_with(b"Text#").then_some(out)
}

enum Missing {
    NotThere,
    Unreachable,
}

fn fetch(url: &str) -> Result<Vec<u8>, Missing> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(concat!("DataJack/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(TIME_LIMIT))
        .build()
        .into();
    let mut answer = agent.get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(400..500) => Missing::NotThere,
        _ => Missing::Unreachable,
    })?;
    // A download that is cut short is an error here, never half a book.
    answer
        .body_mut()
        .with_config()
        .limit(100 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| Missing::Unreachable)
}

/// One row of the catalog.
#[derive(serde::Deserialize)]
struct Row<'a> {
    #[serde(rename = "Text#")]
    id: u32,
    #[serde(rename = "Type")]
    kind: &'a str,
    #[serde(rename = "Title")]
    title: &'a str,
    #[serde(rename = "Language")]
    language: &'a str,
    #[serde(rename = "Authors")]
    authors: &'a str,
}

fn look_up(catalog: &[u8], title: &str, author: &str) -> Vec<Match> {
    let title = simplify(title);
    let author = simplify(author);
    let title_words: Vec<&str> = title.split(' ').filter(|w| !w.is_empty()).collect();
    let author_words: Vec<&str> = author.split(' ').filter(|w| !w.is_empty()).collect();
    if title_words.is_empty() {
        return Vec::new();
    }

    let mut found: Vec<((u8, bool, u32), Match)> = Vec::new();
    // A damaged row is skipped. It must not end the search.
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(catalog);
    let Ok(headers) = reader.byte_headers().cloned() else {
        return Vec::new();
    };
    let mut record = csv::ByteRecord::new();
    while reader.read_byte_record(&mut record).unwrap_or(false) {
        let Ok(row) = record.deserialize::<Row>(Some(&headers)) else {
            continue;
        };
        if row.kind != "Text" {
            continue;
        }
        let theirs = simplify(row.title);
        let has_all =
            |words: &[&str], text: &str| words.iter().all(|w| text.split(' ').any(|t| t == *w));
        if !has_all(&title_words, &theirs) || !has_all(&author_words, &simplify(row.authors)) {
            continue;
        }
        let main = simplify(row.title.split([';', ':', '\n']).next().unwrap_or_default());
        let rank = if theirs == title || main == title {
            0
        } else if theirs.starts_with(&title) {
            1
        } else {
            2
        };
        let whole_title = row.title.split_whitespace().collect::<Vec<_>>().join(" ");
        found.push((
            (rank, row.language != "en", row.id),
            Match {
                id: row.id,
                others: Vec::new(),
                title: whole_title,
                author: spell_authors(row.authors),
                language: row.language.to_string(),
                exact: rank == 0,
            },
        ));
    }
    found.sort_by_key(|(rank, _)| *rank);
    let mut books: Vec<Match> = Vec::new();
    for (_, m) in found {
        // Editions that look the same in a list are one choice.
        let same = books.iter_mut().find(|b| {
            simplify(&b.title) == simplify(&m.title)
                && b.author == m.author
                && b.language == m.language
        });
        match same {
            Some(book) => book.others.push(m.id),
            None => books.push(m),
        }
    }
    books
}

/// Lower case, no accents, no punctuation, and no "the" at the start.
fn simplify(text: &str) -> String {
    let plain: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c) && !matches!(c, '\'' | '’'))
        .flat_map(char::to_lowercase)
        .map(|c| {
            if c.is_alphanumeric() || c == '&' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = plain
        .split_whitespace()
        .map(|w| if w == "&" { "and" } else { w })
        .collect();
    match words.as_slice() {
        ["the" | "a" | "an", rest @ ..] if !rest.is_empty() => rest.join(" "),
        all => all.join(" "),
    }
}

/// Turns "Austen, Jane, 1775-1817; Smith, Al [Editor]" into "Jane Austen".
fn spell_authors(authors: &str) -> String {
    let spell = |person: &str| -> String {
        let parts: Vec<&str> = person
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty() && !p.contains(|c: char| c.is_ascii_digit()))
            .collect();
        match parts.as_slice() {
            [last, first, ..] => {
                let first = first.split('(').next().unwrap_or(first).trim();
                format!("{first} {last}")
            }
            [only] => only.to_string(),
            [] => String::new(),
        }
    };
    let people: Vec<String> = authors
        .split(';')
        .filter(|p| !p.contains('['))
        .map(spell)
        .filter(|p| !p.is_empty())
        .collect();
    match people.as_slice() {
        [] => "Author unknown".into(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [one, ..] => format!("{one} and others"),
    }
}

/// Cuts away the library's licence before and after the book.
pub fn without_notices(text: &str) -> &str {
    let mut from = 0;
    let mut to = text.len();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let upper = line.trim_start().to_ascii_uppercase();
        if upper.starts_with("***") && upper.contains("PROJECT GUTENBERG") {
            if upper.contains("START OF") {
                from = at + line.len();
            } else if upper.contains("END OF") {
                to = at;
                break;
            }
        }
        at += line.len();
    }
    text[from.min(to)..to].trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "Text#,Type,Issued,Title,Language,Authors,Subjects,LoCC,Bookshelves
1342,Text,1998-06-01,Pride and Prejudice,en,\"Austen, Jane, 1775-1817\",x,PR,x
20686,Text,2007-02-01,\"Pride and Prejudice, a play\",en,\"MacKaye, Steele, Mrs., 1845-1924; Austen, Jane, 1775-1817\",x,PS,x
26301,Sound,2008-01-01,Pride and Prejudice,en,\"Austen, Jane, 1775-1817\",x,PR,x
36777,Text,2011-01-01,Orgueil et Préjugé,fr,\"Austen, Jane, 1775-1817; Someone, Else, 1800- [Translator]\",x,PR,x
84,Text,1993-10-01,\"Frankenstein; or, The modern Prometheus\",en,\"Shelley, Mary Wollstonecraft, 1797-1851\",x,PR,x
2,Text,1972-12-01,\"The Bill of Rights
The Ten Amendments\",en,United States,x,JK,x
bad,row
35,Text,1992-10-01,The Time Machine,en,\"Wells, H. G. (Herbert George), 1866-1946\",x,PR,x
";

    #[test]
    fn editions_that_look_the_same_are_one_choice() {
        let more = format!(
            "{SMALL}99,Text,x,The Time Machine,en,\"Wells, H. G. (Herbert George), 1866-1946\",x,PR,x\n"
        );
        let found = look_up(more.as_bytes(), "time machine", "");
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].id, &found[0].others[..]), (35, &[99][..]));
    }

    fn ids(title: &str, author: &str) -> Vec<u32> {
        look_up(SMALL.as_bytes(), title, author)
            .iter()
            .map(|m| m.id)
            .collect()
    }

    #[test]
    fn finds_every_match_best_first() {
        assert_eq!(ids("pride & prejudice", ""), [1342, 20686]);
        assert_eq!(ids("PREJUDICE pride", ""), [1342, 20686]);
        assert_eq!(ids("Pride and Prejudice", "mackaye"), [20686]);
        assert_eq!(ids("orgueil et prejuge", "jane austen"), [36777]);
        assert_eq!(ids("frankenstein", "Mary Shelley"), [84]);
        assert_eq!(ids("Time Machine", ""), [35]);
        assert_eq!(ids("the bill of rights", ""), [2]);
    }

    #[test]
    fn finds_nothing_for_part_words_or_blanks() {
        assert!(ids("prej", "").is_empty());
        assert!(ids("", "austen").is_empty());
        assert!(ids("?!", "").is_empty());
        assert!(ids("Pride and Prejudice", "tolstoy").is_empty());
    }

    #[test]
    fn spells_authors_the_usual_way() {
        assert_eq!(spell_authors("Austen, Jane, 1775-1817"), "Jane Austen");
        assert_eq!(
            spell_authors("Wells, H. G. (Herbert George), 1866-1946"),
            "H. G. Wells"
        );
        assert_eq!(
            spell_authors("Homer, 751? BCE-651? BCE; Butler, Samuel, 1835-1902 [Translator]"),
            "Homer"
        );
        assert_eq!(spell_authors("United States"), "United States");
        assert_eq!(spell_authors(""), "Author unknown");
    }

    #[test]
    fn cuts_the_licence_away() {
        let text = "Licence\n*** START OF THE PROJECT GUTENBERG EBOOK X ***\r\n\r\nOnce.\nThe end.\n*** END OF THE PROJECT GUTENBERG EBOOK X ***\nMore licence";
        assert_eq!(without_notices(text), "Once.\nThe end.");
        assert_eq!(without_notices("  No notices here "), "No notices here");
    }
}
