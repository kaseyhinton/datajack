//! Story 14: reading the learner's own files, good and bad.

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use datajack::books::{BookFile, FileProblem, FileReader};
use datajack::claude::Cancel;
use pdf_extract::content::{Content, Operation};
use pdf_extract::{
    Dictionary, Document, EncryptionState, EncryptionVersion, Object, Permissions, Stream,
};
use zip::write::SimpleFileOptions;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("datajack-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn read(path: &Path) -> Result<BookFile, FileProblem> {
    FileReader::with_program(env!("CARGO_BIN_EXE_datajack")).read(path, &Cancel::default())
}

fn epub(extra: &[(&str, &str)], chapters: &[&str]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, text: &str| {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    add("mimetype", "application/epub+zip");
    add(
        "META-INF/container.xml",
        r#"<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#,
    );
    let items: String = (0..chapters.len())
        .map(|i| format!(r#"<item id="c{i}" href="text/chapter%20{i}.xhtml" media-type="application/xhtml+xml"/>"#))
        .collect();
    // Listed in one order, read in another.
    let order: String = (0..chapters.len())
        .rev()
        .map(|i| format!(r#"<itemref idref="c{i}"/>"#))
        .collect();
    add(
        "OEBPS/book.opf",
        &format!(
            r#"<package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/"><metadata><dc:title>My  Book</dc:title><dc:creator>A. Writer</dc:creator></metadata><manifest>{items}</manifest><spine>{order}</spine></package>"#
        ),
    );
    for (i, chapter) in chapters.iter().enumerate() {
        add(&format!("OEBPS/text/chapter {i}.xhtml"), chapter);
    }
    for (name, text) in extra {
        add(name, text);
    }
    zip.finish().unwrap().into_inner()
}

/// A PDF with a page for each text. An empty text gives a page with only a picture.
fn pdf(pages: &[&str]) -> Document {
    let mut doc = Document::with_version("1.5");
    let tree = doc.new_object_id();
    let mut font = Dictionary::new();
    for (k, v) in [
        ("Type", "Font"),
        ("Subtype", "Type1"),
        ("BaseFont", "Helvetica"),
        ("Encoding", "WinAnsiEncoding"),
    ] {
        font.set(k, Object::Name(v.into()));
    }
    let font = doc.add_object(font);
    let mut picture = Dictionary::new();
    picture.set("Type", Object::Name("XObject".into()));
    picture.set("Subtype", Object::Name("Image".into()));
    picture.set("Width", 1);
    picture.set("Height", 1);
    picture.set("ColorSpace", Object::Name("DeviceGray".into()));
    picture.set("BitsPerComponent", 8);
    let picture = doc.add_object(Stream::new(picture, vec![0]));

    let mut kids = Vec::new();
    for text in pages {
        let operations = if text.is_empty() {
            vec![Operation::new("Do", vec![Object::Name("P".into())])]
        } else {
            vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec![Object::Name("F".into()), 12.into()]),
                Operation::new("Td", vec![72.into(), 700.into()]),
                Operation::new("Tj", vec![Object::string_literal(*text)]),
                Operation::new("ET", vec![]),
            ]
        };
        let content = Content { operations }.encode().unwrap();
        let content = doc.add_object(Stream::new(Dictionary::new(), content));
        let mut fonts = Dictionary::new();
        fonts.set("F", font);
        let mut pictures = Dictionary::new();
        pictures.set("P", picture);
        let mut resources = Dictionary::new();
        resources.set("Font", fonts);
        resources.set("XObject", pictures);
        let mut page = Dictionary::new();
        page.set("Type", Object::Name("Page".into()));
        page.set("Parent", tree);
        page.set("MediaBox", vec![0.into(), 0.into(), 612.into(), 792.into()]);
        page.set("Contents", content);
        page.set("Resources", resources);
        kids.push(Object::Reference(doc.add_object(page)));
    }
    let mut all = Dictionary::new();
    all.set("Type", Object::Name("Pages".into()));
    all.set("Count", kids.len() as i64);
    all.set("Kids", kids);
    doc.objects.insert(tree, all.into());
    let mut root = Dictionary::new();
    root.set("Type", Object::Name("Catalog".into()));
    root.set("Pages", tree);
    let root = doc.add_object(root);
    doc.trailer.set("Root", root);
    let mut info = Dictionary::new();
    info.set("Title", Object::string_literal("Paper Moon"));
    let info = doc.add_object(info);
    doc.trailer.set("Info", info);
    doc
}

fn bytes(mut doc: Document) -> Vec<u8> {
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn locked(mut doc: Document, password: &str) -> Vec<u8> {
    let id = Object::string_literal("0123456789abcdef");
    doc.trailer.set("ID", vec![id.clone(), id]);
    let version = EncryptionVersion::V2 {
        document: &doc,
        owner_password: "owner",
        user_password: password,
        key_length: 128,
        permissions: Permissions::all(),
    };
    let state = EncryptionState::try_from(version).unwrap();
    doc.encrypt(&state).unwrap();
    bytes(doc)
}

const LONG: &str = "It was a quiet morning when the paper moon rose above the painted sea.";

#[test]
fn reads_an_e_book_in_reading_order() {
    let f = Folder::new("epub");
    let path = f.file(
        "x.epub",
        &epub(
            &[],
            &["<p>The end.</p>", "<h1>One</h1><p>Caf&eacute; start.</p>"],
        ),
    );
    let book = read(&path).unwrap();
    assert_eq!(book.title, "My Book");
    assert_eq!(book.author.as_deref(), Some("A. Writer"));
    assert_eq!(book.text, "One\nCafé start.\n\nThe end.");
}

#[test]
fn reads_plain_text_and_names_it_after_the_file() {
    let f = Folder::new("txt");
    let book = read(&f.file("my_old_book.TXT", b"Once upon a time.")).unwrap();
    assert_eq!(
        (book.title.as_str(), book.text.as_str()),
        ("my old book", "Once upon a time.")
    );
}

#[test]
fn reads_a_pdf_even_with_an_empty_password() {
    let f = Folder::new("pdf");
    let book = read(&f.file("a.pdf", &bytes(pdf(&[LONG, "Second page of the story."])))).unwrap();
    assert_eq!(book.title, "Paper Moon");
    assert!(book.text.contains("painted sea"), "{}", book.text);
    assert!(book.text.find("painted").unwrap() < book.text.find("Second page").unwrap());
    let open = read(&f.file("b.pdf", &locked(pdf(&[LONG]), ""))).unwrap();
    assert!(open.text.contains("painted sea"));
}

#[test]
fn locked_files_say_so() {
    let f = Folder::new("locked");
    assert_eq!(
        read(&f.file("a.pdf", &locked(pdf(&[LONG]), "secret"))),
        Err(FileProblem::Locked)
    );
    let protected = |uri: &str| {
        format!(
            r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><e:EncryptedData xmlns:e="http://www.w3.org/2001/04/xmlenc#"><e:CipherData><e:CipherReference URI="{uri}"/></e:CipherData></e:EncryptedData></encryption>"#
        )
    };
    let list = protected("OEBPS/text/chapter%200.xhtml");
    let book = epub(&[("META-INF/encryption.xml", &list)], &["<p>x</p>"]);
    assert_eq!(read(&f.file("a.epub", &book)), Err(FileProblem::Locked));
    // Only a scrambled font: the words can still be read.
    let list = protected("OEBPS/fonts/a.otf");
    let book = epub(&[("META-INF/encryption.xml", &list)], &["<p>Fine</p>"]);
    assert_eq!(read(&f.file("b.epub", &book)).unwrap().text, "Fine");
}

#[test]
fn damaged_files_say_so() {
    let f = Folder::new("damaged");
    let good = epub(&[], &["<p>x</p>"]);
    let mut cut = bytes(pdf(&[LONG]));
    cut.truncate(200);
    for (name, bytes) in [
        ("cut.epub", &good[..good.len() / 2]),
        ("wrong.epub", b"hello".as_slice()),
        ("cut.pdf", &cut),
        ("wrong.pdf", b"hello".as_slice()),
        ("program.txt", b"MZ\x90\0\x03\0\0\0".as_slice()),
    ] {
        assert_eq!(
            read(&f.file(name, bytes)),
            Err(FileProblem::Damaged),
            "{name}"
        );
    }
}

#[test]
fn empty_files_say_so() {
    let f = Folder::new("empty");
    for name in ["a.epub", "a.pdf", "a.txt"] {
        assert_eq!(read(&f.file(name, b"")), Err(FileProblem::Empty), "{name}");
    }
    assert_eq!(read(&f.file("b.txt", b" \r\n\t ")), Err(FileProblem::Empty));
    assert_eq!(
        read(&f.file("b.epub", &epub(&[], &["<p> </p>"]))),
        Err(FileProblem::Empty)
    );
}

#[test]
fn a_scanned_pdf_says_so() {
    let f = Folder::new("scan");
    assert_eq!(
        read(&f.file("a.pdf", &bytes(pdf(&["", "", ""])))),
        Err(FileProblem::Pictures)
    );
    // Page numbers alone do not make it readable.
    assert_eq!(
        read(&f.file("b.pdf", &bytes(pdf(&["", "", "3"])))),
        Err(FileProblem::Pictures)
    );
}

#[test]
fn other_mistakes_say_so() {
    let f = Folder::new("other");
    assert_eq!(read(&f.0.join("none.pdf")), Err(FileProblem::NotFound));
    assert_eq!(read(&f.0), Err(FileProblem::WrongType));
    assert_eq!(read(&f.file("a.docx", b"PK")), Err(FileProblem::WrongType));
}

#[test]
fn the_learners_file_is_never_changed() {
    let f = Folder::new("same");
    for (name, content) in [
        ("a.epub", epub(&[], &["<p>x</p>"])),
        ("a.pdf", bytes(pdf(&[LONG]))),
        ("a.txt", b"words".to_vec()),
    ] {
        let path = f.file(name, &content);
        // Read-only, so any attempt to write would fail too.
        let mut access = std::fs::metadata(&path).unwrap().permissions();
        access.set_readonly(true);
        std::fs::set_permissions(&path, access.clone()).unwrap();
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        read(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), content);
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            before
        );
        #[allow(clippy::permissions_set_readonly_false)]
        access.set_readonly(false);
        std::fs::set_permissions(&path, access).unwrap();
    }
    let left: Vec<_> = std::fs::read_dir(&f.0).unwrap().collect();
    assert_eq!(left.len(), 3, "and nothing is left beside it");
}
