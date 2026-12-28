//! Story 12: the library, against a small web server on this computer.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use datajack::books::{Library, LibraryProblem};
use flate2::{Compression, write::GzEncoder};

const CATALOG: &str = "Text#,Type,Issued,Title,Language,Authors,Subjects,LoCC,Bookshelves
11,Text,2008-06-27,Alice's Adventures in Wonderland,en,\"Carroll, Lewis, 1832-1898\",x,PR,x
12,Text,1991-02-01,Through the Looking-Glass,en,\"Carroll, Lewis, 1832-1898\",x,PR,x
13,Text,1991-02-01,Cut Short,en,\"Carroll, Lewis, 1832-1898\",x,PR,x
";

/// Serves the catalog and one book. Counts how often the catalog is fetched.
fn serve() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let fetched = Arc::new(AtomicUsize::new(0));
    let count = fetched.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
            let path = first.split(' ').nth(1).unwrap();
            let (status, body, claimed) = match path {
                "/catalog" => {
                    count.fetch_add(1, Ordering::Relaxed);
                    let mut z = GzEncoder::new(Vec::new(), Compression::fast());
                    z.write_all(CATALOG.as_bytes()).unwrap();
                    ("200 OK", z.finish().unwrap(), 0)
                }
                // Only the older place has this book.
                "/1/11/11-0.txt" => ("200 OK", b"*** START OF THE PROJECT GUTENBERG EBOOK ***\nAlice!\n*** END OF THE PROJECT GUTENBERG EBOOK ***".to_vec(), 0),
                "/cache/epub/13/pg13.txt" => ("200 OK", b"Half a bo".to_vec(), 500),
                _ => ("404 Not Found", Vec::new(), 0),
            };
            let size = body.len().max(claimed);
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(&body);
        }
    });
    (address, fetched)
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("datajack-library-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn searches_its_own_copy_and_fetches_the_chosen_book() {
    let (address, fetched) = serve();
    let dir = folder("search");
    let library = Library::new(&dir, &format!("{address}/catalog"), &address);
    let found = library.search("alices adventures", "carroll").unwrap();
    assert_eq!(
        (found[0].id, found[0].author.as_str()),
        (11, "Lewis Carroll")
    );
    assert_eq!(library.search("dune", ""), Err(LibraryProblem::NoMatch));
    assert_eq!(
        fetched.load(Ordering::Relaxed),
        1,
        "the catalog is fetched once"
    );

    assert_eq!(library.text(11).unwrap(), "Alice!");
    assert_eq!(
        library.text(12),
        Err(LibraryProblem::NoMatch),
        "listed, but has no text"
    );
    assert_eq!(
        library.text(13),
        Err(LibraryProblem::Unreachable),
        "never half a book"
    );

    // With the site gone, the copy still answers.
    let offline = Library::new(&dir, "http://127.0.0.1:9/catalog", "http://127.0.0.1:9");
    assert_eq!(offline.search("looking glass", "").unwrap().len(), 1);
    assert_eq!(offline.text(11), Err(LibraryProblem::Unreachable));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn says_when_the_site_cannot_be_reached() {
    let library = Library::new(
        folder("offline"),
        "http://127.0.0.1:9/catalog",
        "http://127.0.0.1:9",
    );
    assert_eq!(
        library.search("alice", ""),
        Err(LibraryProblem::Unreachable)
    );
}
