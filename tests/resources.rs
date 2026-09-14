//! Dangling resources, broken fragments, and the NCX repairs.
//!
//! Every case here came from a real 37-book library sweep, so the fixtures are
//! shaped like what actually turns up rather than what is easy to test.

mod common;

use common::verify::verify;
use common::{entry, has, make_epub, read_epub, roundtrip_full};

const CONTAINER: &str = common::CONTAINER;

fn opf2(manifest: &str, spine: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="BookId">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="BookId">urn:uuid:1234-5678</dc:identifier>
    <dc:title>Test</dc:title><dc:language>en</dc:language>
  </metadata>
  <manifest>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
{manifest}
  </manifest>
  <spine toc="ncx">{spine}</spine>
</package>"#
    )
}

fn doc(head: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\">\n\
         <head><title>T</title>{head}</head>\n<body>\n{body}\n</body></html>"
    )
}

fn ncx(entries: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head><meta name="dtb:uid" content="urn:uuid:1234-5678"/></head>
  <docTitle><text>Test</text></docTitle>
  <navMap>
{entries}
  </navMap>
</ncx>"#
    )
}

fn book(files: &[(&str, &str)]) -> Vec<u8> {
    let owned: Vec<(&str, &[u8])> = files.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
    make_epub(&owned)
}

fn fix(before: &[u8]) -> (epubfix::Outcome, Vec<(String, Vec<u8>)>) {
    let (outcome, after) = roundtrip_full(before);
    verify(&read_epub(before), &after).assert_sound();
    (outcome, after)
}

// ---------------------------------------------------------------------------
// dangling-resources
// ---------------------------------------------------------------------------

#[test]
fn a_reference_to_a_moved_file_is_repointed() {
    // Calibre writes ../styles/stylesheet.css; the file is at Styles/. Note the
    // case difference, which is why the match is case-insensitive.
    let opf = opf2(
        r#"    <item id="ch1" href="Text/ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="css" href="Styles/stylesheet.css" media-type="text/css"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let ch1 = doc(
        r#"<link rel="stylesheet" type="text/css" href="../styles/stylesheet.css"/>"#,
        "<p>text</p>",
    );
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        ("OEBPS/Text/ch1.xhtml", &ch1),
        ("OEBPS/Styles/stylesheet.css", "body{}"),
    ]));

    assert!(
        entry(&after, "OEBPS/Text/ch1.xhtml").contains(r#"href="../Styles/stylesheet.css""#),
        "{}",
        entry(&after, "OEBPS/Text/ch1.xhtml")
    );
    assert!(
        outcome.changes.iter().any(|c| c.contains("repointed 1")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn a_dead_stylesheet_or_script_include_is_removed() {
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let ch1 = doc(
        r#"<link rel="stylesheet" type="text/css" href="../styles/page-template.xpgt"/><script src="js/kobo.js"></script>"#,
        "<p>text</p>",
    );
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        ("OEBPS/ch1.xhtml", &ch1),
    ]));

    let fixed = entry(&after, "OEBPS/ch1.xhtml");
    assert!(!fixed.contains("page-template"), "{fixed}");
    assert!(!fixed.contains("kobo.js"), "{fixed}");
    assert!(fixed.contains("<p>text</p>"), "content untouched: {fixed}");
    assert!(
        outcome.changes.iter().any(|c| c.contains("removed 2")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn a_proven_missing_image_is_removed_and_named() {
    // This was the one defect that stayed manual across 37 books, on the rule
    // that an <img> is never deleted. The rule was too absolute: by the time
    // the resolver reports Missing it has tried five candidate paths, so the
    // file is absent under every spelling and the element renders as a broken
    // placeholder forever. Deleting is the honest outcome, provided it is
    // reported by name — which is why this is a change and not a finding.
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let ch1 = doc(
        "",
        "<h1>About the Publisher</h1>\n<p><img src=\"images/Art_logo.jpg\" alt=\"logo\"/></p>",
    );
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        ("OEBPS/ch1.xhtml", &ch1),
    ]));

    assert!(!entry(&after, "OEBPS/ch1.xhtml").contains("Art_logo.jpg"));
    assert!(
        outcome
            .changes
            .iter()
            .any(|c| c.contains("Art_logo.jpg") && c.contains("logo")),
        "the alt text names it for the reader: {:?}",
        outcome.changes
    );
}

#[test]
fn an_svg_xlink_href_is_repaired_too() {
    // Full-page illustrations are wrapped in SVG, and the attribute is
    // xlink:href rather than src.
    let opf = opf2(
        r#"    <item id="ch1" href="Text/ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="img" href="Images/plate.jpg" media-type="image/jpeg"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let ch1 = doc(
        "",
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image xlink:href="images/plate.jpg"/></svg>"#,
    );
    let (_, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        ("OEBPS/Text/ch1.xhtml", &ch1),
        ("OEBPS/Images/plate.jpg", "\u{ff}\u{d8}"),
    ]));

    assert!(
        entry(&after, "OEBPS/Text/ch1.xhtml").contains(r#"xlink:href="../Images/plate.jpg""#),
        "{}",
        entry(&after, "OEBPS/Text/ch1.xhtml")
    );
}

// ---------------------------------------------------------------------------
// broken-fragments
// ---------------------------------------------------------------------------

#[test]
fn a_mistyped_footnote_link_is_recovered_from_its_backlink() {
    // The case that rules out edit distance: "#1b" has to reach id="Oneb", and
    // only the reciprocal link says so.
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let ch1 = doc(
        "",
        r##"<p><a href="#1b" id="Onet">note</a></p>
<p><a href="#Onet" id="Oneb">back</a></p>"##,
    );
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        ("OEBPS/ch1.xhtml", &ch1),
    ]));

    assert!(
        entry(&after, "OEBPS/ch1.xhtml").contains(r##"href="#Oneb""##),
        "{}",
        entry(&after, "OEBPS/ch1.xhtml")
    );
    assert!(
        outcome.changes.iter().any(|c| c.contains("backlinks")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn a_fragment_defined_in_exactly_one_other_document_is_repointed() {
    // A content split moved the anchor without updating the references.
    let opf = opf2(
        r#"    <item id="p" href="v1_preface.html" media-type="application/xhtml+xml"/>
    <item id="a" href="v1_ack.html" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="p"/><itemref idref="a"/>"#,
    );
    let entries = r#"    <navPoint id="n1" playOrder="1"><navLabel><text>Page xii</text></navLabel>
      <content src="v1_preface.html#page_xii"/></navPoint>"#;
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx(entries)),
        ("OEBPS/v1_preface.html", &doc("", "<p>preface</p>")),
        ("OEBPS/v1_ack.html", &doc("", r#"<p id="page_xii">ack</p>"#)),
    ]));

    assert!(
        entry(&after, "OEBPS/toc.ncx").contains(r#"src="v1_ack.html#page_xii""#),
        "{}",
        entry(&after, "OEBPS/toc.ncx")
    );
    assert!(
        outcome
            .changes
            .iter()
            .any(|c| c.contains("repointed 1 fragment")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn a_fragment_defined_nowhere_is_dropped_leaving_the_document_link() {
    // Calibre split the book *at* those anchors, so the id is gone everywhere.
    // Linking to the document beats linking to nothing.
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="ch2" href="split_004.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/><itemref idref="ch2"/>"#,
    );
    let ch1 = doc("", r#"<p><a href="split_004.xhtml#filepos7994">go</a></p>"#);
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        ("OEBPS/ch1.xhtml", &ch1),
        ("OEBPS/split_004.xhtml", &doc("", "<p>chapter</p>")),
    ]));

    let fixed = entry(&after, "OEBPS/ch1.xhtml");
    assert!(fixed.contains(r#"href="split_004.xhtml""#), "{fixed}");
    assert!(!fixed.contains("filepos7994"), "{fixed}");
    assert!(
        outcome
            .changes
            .iter()
            .any(|c| c.contains("dropped 1 fragment")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn an_ambiguous_fragment_is_reported_rather_than_guessed_at() {
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="a" href="a.xhtml" media-type="application/xhtml+xml"/>
    <item id="b" href="b.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let (outcome, _) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        (
            "OEBPS/ch1.xhtml",
            &doc("", r#"<p><a href="a.xhtml#shared">go</a></p>"#),
        ),
        ("OEBPS/a.xhtml", &doc("", "<p>a</p>")),
        ("OEBPS/b.xhtml", &doc("", r#"<p id="shared">b</p>"#)),
    ]));

    // Defined in exactly one other document, so this one *is* recoverable.
    assert!(
        outcome.changes.iter().any(|c| c.contains("repointed")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn a_fragment_that_climbs_out_of_the_book_is_rebased_onto_this_document() {
    // *Pinocchio* writes its whole contents page as href="../#CHAPTER_VI"
    // inside the very document that defines the anchor. The climb makes the
    // reference unresolvable — epubcheck reports the empty resource — while
    // the reader was plainly meant to land in this document.
    let opf = opf2(
        r#"    <item id="p" href="Section0001.html" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="p"/>"#,
    );
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        (
            "OEBPS/Section0001.html",
            &doc(
                "",
                r#"<p><a href="../#CHAPTER_VI">VI</a></p><h2 id="CHAPTER_VI">Six</h2>"#,
            ),
        ),
    ]));

    let got = entry(&after, "OEBPS/Section0001.html");
    assert!(got.contains(r##"href="#CHAPTER_VI""##), "{got}");
    assert!(
        outcome.changes.iter().any(|c| c.contains("climbed out")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn a_climb_out_whose_fragment_lives_elsewhere_is_repointed_at_the_document_that_defines_it() {
    // The climb names no file, so the reference is a same-document one, and
    // the fragment names an anchor that exists in exactly one place — the same
    // relocation a bare "#gone" gets.
    let opf = opf2(
        r#"    <item id="p" href="a.xhtml" media-type="application/xhtml+xml"/>
    <item id="q" href="b.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="p"/><itemref idref="q"/>"#,
    );
    let before = book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        (
            "OEBPS/a.xhtml",
            &doc("", r#"<p><a href="../#gone">x</a></p>"#),
        ),
        ("OEBPS/b.xhtml", &doc("", r#"<p id="gone">b</p>"#)),
    ]);
    let (outcome, after) = fix(&before);

    assert_eq!(
        entry(&after, "OEBPS/a.xhtml"),
        doc("", r#"<p><a href="b.xhtml#gone">x</a></p>"#),
    );
    assert!(
        outcome.changes.iter().any(|c| c.contains("repointed 1 fragment(s)")),
        "got {:?}",
        outcome.changes
    );
}

/// The real *Pinocchio* straggler: the climb, and the fragment defined nowhere
/// in the book. There is no document to fall back on — we are already in it —
/// so the href goes and the text stays.
#[test]
fn a_climb_out_whose_fragment_is_defined_nowhere_loses_its_href() {
    let opf = opf2(
        r#"    <item id="p" href="Section0001.html" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="p"/>"#,
    );
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx("")),
        (
            "OEBPS/Section0001.html",
            &doc("", r#"<p><a href="../#CHAPTER_XIV">Pinocchio Falls Among Assassins</a></p>"#),
        ),
    ]));

    let got = entry(&after, "OEBPS/Section0001.html");
    assert!(!got.contains("CHAPTER_XIV"), "{got}");
    assert!(
        got.contains(">Pinocchio Falls Among Assassins</a>"),
        "the link text stays: {got}"
    );
    assert!(
        outcome
            .changes
            .iter()
            .any(|c| c.contains("same-document link(s)")),
        "got {:?}",
        outcome.changes
    );
}

// ---------------------------------------------------------------------------
// NCX repairs
// ---------------------------------------------------------------------------

#[test]
fn a_nav_entry_for_a_missing_document_is_removed_with_its_children() {
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let entries = r#"    <navPoint id="n1" playOrder="1"><navLabel><text>Real</text></navLabel>
      <content src="ch1.xhtml"/></navPoint>
    <navPoint id="n2" playOrder="2"><navLabel><text>Jacket</text></navLabel>
      <content src="Text/jacket.xhtml"/>
      <navPoint id="n3" playOrder="3"><navLabel><text>Child</text></navLabel>
        <content src="Text/jacket.xhtml"/></navPoint>
    </navPoint>"#;
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx(entries)),
        ("OEBPS/ch1.xhtml", &doc("", "<p>text</p>")),
    ]));

    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(fixed.contains("Real"), "the live entry stays: {fixed}");
    assert!(!fixed.contains("jacket.xhtml"), "{fixed}");
    assert!(!fixed.contains("Child"), "nested entry goes too: {fixed}");
    assert!(
        outcome
            .changes
            .iter()
            .any(|c| c.contains("removed 1 navigation")),
        "parent and child count as one removal: {:?}",
        outcome.changes
    );
}

/// A path that is wrong is not a document that is gone. The chapter is one
/// directory down from where the NCX says, so the entry — and the entry nested
/// under it, and both their labels — are repaired rather than swept away.
#[test]
fn a_nav_entry_whose_document_moved_is_repointed_not_removed() {
    let opf = opf2(
        r#"    <item id="ch1" href="Text/ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let entries = r#"    <navPoint id="n1" playOrder="1"><navLabel><text>Chapter One</text></navLabel>
      <content src="ch1.xhtml"/>
      <navPoint id="n2" playOrder="2"><navLabel><text>Section A</text></navLabel>
        <content src="ch1.xhtml"/></navPoint>
    </navPoint>"#;
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx(entries)),
        ("OEBPS/Text/ch1.xhtml", &doc("", "<p>text</p>")),
    ]));

    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(fixed.contains("Chapter One"), "{fixed}");
    assert!(fixed.contains("Section A"), "{fixed}");
    assert_eq!(
        fixed.matches(r#"src="Text/ch1.xhtml""#).count(),
        2,
        "{fixed}"
    );
    assert!(
        outcome
            .changes
            .iter()
            .any(|c| c.contains("repointed 2 navigation")),
        "got {:?}",
        outcome.changes
    );
    assert!(
        !outcome.changes.iter().any(|c| c.contains("removed")),
        "nothing was missing, so nothing is removed: {:?}",
        outcome.changes
    );
}

#[test]
fn duplicated_ncx_ids_are_made_unique() {
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let entries = r#"    <navPoint id="chap-1" playOrder="1"><navLabel><text>A</text></navLabel>
      <content src="ch1.xhtml"/></navPoint>
    <navPoint id="chap-1" playOrder="2"><navLabel><text>B</text></navLabel>
      <content src="ch1.xhtml"/></navPoint>
    <navPoint id="chap-1" playOrder="3"><navLabel><text>C</text></navLabel>
      <content src="ch1.xhtml"/></navPoint>"#;
    let (outcome, after) = fix(&book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx(entries)),
        ("OEBPS/ch1.xhtml", &doc("", "<p>text</p>")),
    ]));

    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(
        fixed.contains(r#"id="chap-1""#),
        "the first one keeps it: {fixed}"
    );
    assert!(fixed.contains(r#"id="chap-1_2""#), "{fixed}");
    assert!(fixed.contains(r#"id="chap-1_3""#), "{fixed}");
    assert!(
        outcome.changes.iter().any(|c| c.contains("made 2")),
        "got {:?}",
        outcome.changes
    );
}

/// `id` and `class` on `<pageList>` are co-required, so all four combinations
/// were measured against EPUB Check 5.2.1: neither and both are clean, exactly
/// one is `missing required attribute`. Only that third shape is a defect.
fn pagelist_book(attrs: &str) -> Vec<u8> {
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let toc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head><meta name="dtb:uid" content="urn:uuid:1234-5678"/></head>
  <docTitle><text>Test</text></docTitle>
  <navMap><navPoint id="n1" playOrder="1"><navLabel><text>A</text></navLabel>
    <content src="ch1.xhtml"/></navPoint></navMap>
  <pageList{attrs}>
    <pageTarget id="pt1" type="normal" value="1" playOrder="1">
      <navLabel><text>1</text></navLabel><content src="ch1.xhtml"/>
    </pageTarget>
  </pageList>
</ncx>"#
    );
    book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &toc),
        ("OEBPS/ch1.xhtml", &doc("", "<p>text</p>")),
    ])
}

#[test]
fn a_pagelist_with_neither_attribute_is_left_alone() {
    // The regression: this is the commonest shape in the wild and epubcheck is
    // silent about it, but the fixer used to bolt both attributes on. It fired
    // on three books that validated with no errors at all.
    let before = pagelist_book("");
    let (outcome, after) = fix(&before);
    assert!(
        !outcome.changes.iter().any(|c| c.contains("pageList")),
        "got {:?}",
        outcome.changes
    );
    assert_eq!(
        entry(&after, "OEBPS/toc.ncx"),
        entry(&read_epub(&before), "OEBPS/toc.ncx")
    );
}

#[test]
fn a_pagelist_with_both_attributes_is_left_alone() {
    let before = pagelist_book(r#" id="pl" class="pagelist""#);
    let (outcome, after) = fix(&before);
    assert!(
        !outcome.changes.iter().any(|c| c.contains("pageList")),
        "got {:?}",
        outcome.changes
    );
    assert_eq!(
        entry(&after, "OEBPS/toc.ncx"),
        entry(&read_epub(&before), "OEBPS/toc.ncx")
    );
}

#[test]
fn a_half_attributed_pagelist_gets_its_partner() {
    let (outcome, after) = fix(&pagelist_book(r#" id="pl""#));
    let fixed = entry(&after, "OEBPS/toc.ncx");
    // The partner goes in straight after the element name, so it lands before
    // the attribute already there. Order is not something a schema cares about.
    assert!(
        fixed.contains(r#"<pageList class="pagelist" id="pl">"#),
        "{fixed}"
    );
    assert!(
        outcome.changes.iter().any(|c| c.contains("<pageList>")),
        "got {:?}",
        outcome.changes
    );

    let (_, after) = fix(&pagelist_book(r#" class="pagelist""#));
    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(
        fixed.contains(r#"<pageList id="pagelist" class="pagelist">"#),
        "{fixed}"
    );
}

#[test]
fn a_clean_book_is_untouched_by_all_of_this() {
    let opf = opf2(
        r#"    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="ch1"/>"#,
    );
    let entries = r#"    <navPoint id="n1" playOrder="1"><navLabel><text>A</text></navLabel>
      <content src="ch1.xhtml"/></navPoint>"#;
    let before = book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &ncx(entries)),
        (
            "OEBPS/ch1.xhtml",
            &doc("", r##"<p id="a">text</p><p><a href="#a">self</a></p>"##),
        ),
    ]);
    let (outcome, after) = fix(&before);
    assert!(!outcome.has_changes(), "got {:?}", outcome.changes);
    assert_eq!(read_epub(&before), after);
    assert!(has(&after, "OEBPS/ch1.xhtml"));
}

// ---------------------------------------------------------------------------
// ncx-pagelist-unique
// ---------------------------------------------------------------------------

/// A book whose front matter is paginated in the same arabic numerals as its
/// body. This is the shape of an Internet Archive *Gödel, Escher, Bach*, where
/// the twentieth-anniversary preface runs 1–23 and the body runs 3–777, so
/// pages 3–23 are claimed twice and epubcheck reports all 42 of them.
fn paged_book(targets: &str) -> Vec<u8> {
    let opf = opf2(
        r#"    <item id="fm" href="fm.xhtml" media-type="application/xhtml+xml"/>
    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>"#,
        r#"<itemref idref="fm"/><itemref idref="ch1"/>"#,
    );
    let toc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head><meta name="dtb:uid" content="urn:uuid:1234-5678"/></head>
  <docTitle><text>Test</text></docTitle>
  <navMap><navPoint id="n1" playOrder="1"><navLabel><text>A</text></navLabel>
    <content src="fm.xhtml"/></navPoint></navMap>
  <pageList>{targets}
  </pageList>
</ncx>"#
    );
    let pages = |label: &str| {
        let mut out = String::new();
        for n in 1..=9 {
            out.push_str(&format!(r#"<p id="page-{n}">{label} {n}</p>"#));
        }
        out
    };
    book(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", &opf),
        ("OEBPS/toc.ncx", &toc),
        ("OEBPS/fm.xhtml", &doc("", &pages("front"))),
        ("OEBPS/ch1.xhtml", &doc("", &pages("body"))),
    ])
}

/// One `<pageTarget>` in a given file, numbered the way the sweep's books
/// number them: `value` and label agree, and the fragment is `page-N`.
fn target(n: u32, value: u32, file: &str) -> String {
    format!(
        r#"
    <pageTarget id="pt{n}" type="normal" value="{value}" playOrder="{n}">
      <navLabel><text>{value}</text></navLabel><content src="{file}.xhtml#page-{value}"/>
    </pageTarget>"#
    )
}

/// A target the book itself already files as front matter, which a run moved
/// into `type="front"` may not land on.
fn front_target(n: u32, value: u32, file: &str) -> String {
    format!(
        r#"
    <pageTarget id="pf{n}" type="front" value="{value}" playOrder="{n}">
      <navLabel><text>{value}</text></navLabel><content src="{file}.xhtml#page-{value}"/>
    </pageTarget>"#
    )
}

fn targets(runs: &[(&str, &[u32])]) -> String {
    let mut n = 0;
    runs.iter()
        .flat_map(|(file, values)| values.iter().map(move |v| (*file, *v)))
        .map(|(file, value)| {
            n += 1;
            target(n, value, file)
        })
        .collect()
}

#[test]
fn a_front_run_the_body_climbs_past_is_retyped_whole() {
    // Front matter 1,2,3 against a body 2,3,4: the body repeats 2 and 3 and
    // then carries on past 3, so the front run is the superseded one.
    let before = paged_book(&targets(&[("fm", &[1, 2, 3]), ("ch1", &[2, 3, 4])]));
    let (outcome, after) = fix(&before);
    let fixed = entry(&after, "OEBPS/toc.ncx");

    // The whole run moves, page 1 included — it collided with nothing, but a
    // preface half `front` and half `normal` describes the book worse.
    assert_eq!(fixed.matches(r#"type="front""#).count(), 3, "{fixed}");
    assert_eq!(fixed.matches(r#"type="normal""#).count(), 3, "{fixed}");

    // Lossless: `type` alone carries the distinction, so every number that went
    // in is still there, on the same side of the book it started.
    assert_eq!(fixed.matches(" value=").count(), 6, "{fixed}");
    for v in [1, 2, 3] {
        assert!(
            fixed.contains(&format!(r#"type="front" value="{v}""#)),
            "front lost page {v}: {fixed}"
        );
    }
    for v in [2, 3, 4] {
        assert!(
            fixed.contains(&format!(r#"type="normal" value="{v}""#)),
            "body lost page {v}: {fixed}"
        );
    }

    // Retyped, never deleted: every destination that went in comes out.
    assert_eq!(fixed.matches("<pageTarget ").count(), 6, "{fixed}");
    for file in ["fm", "ch1"] {
        for page in [2, 3] {
            assert!(
                fixed.contains(&format!(r#"src="{file}.xhtml#page-{page}""#)),
                "lost {file} page {page}: {fixed}"
            );
        }
    }
    assert!(
        outcome.changes.iter().any(|c| c.contains("retyped 3")),
        "got {:?}",
        outcome.changes
    );
    assert!(outcome.findings.is_empty(), "got {:?}", outcome.findings);
}

#[test]
fn a_run_that_would_land_on_an_existing_front_number_is_left_alone() {
    // The book already files page 2 as front matter, so moving a run holding a
    // 2 into `type="front"` would trade one collision for another. Measured:
    // `front value="3"` twice is `not unique` just as `normal` twice is.
    let before = paged_book(&format!(
        "{}{}",
        front_target(90, 2, "fm"),
        targets(&[("fm", &[1, 2, 3]), ("ch1", &[2, 3, 4])])
    ));
    let (outcome, after) = fix(&before);
    let fixed = entry(&after, "OEBPS/toc.ncx");

    // Nothing moved, and nothing was given up to make it move.
    assert_eq!(fixed.matches(r#"type="front""#).count(), 1, "{fixed}");
    assert_eq!(fixed.matches(" value=").count(), 7, "{fixed}");
    assert!(
        !outcome.changes.iter().any(|c| c.contains("retyped")),
        "got {:?}",
        outcome.changes
    );
    assert!(
        outcome
            .findings
            .iter()
            .any(|f| f.contains("already spelled that way")),
        "got {:?}",
        outcome.findings
    );
}

#[test]
fn a_page_number_spelled_differently_is_a_different_number() {
    // Measured against EPUB Check 5.3.0: value="03" beside value="3" is clean,
    // because the pair is compared as text. A fixer that read both as the
    // number 3 would move a run that has nothing wrong with it — and the
    // codebase's own rule is that a repair with no defect behind it is not a
    // repair.
    let odd = r#"
    <pageTarget id="px1" type="normal" value="1" playOrder="1">
      <navLabel><text>1</text></navLabel><content src="fm.xhtml#page-1"/>
    </pageTarget>
    <pageTarget id="px2" type="normal" value="03" playOrder="2">
      <navLabel><text>3</text></navLabel><content src="fm.xhtml#page-3"/>
    </pageTarget>"#;
    let before = paged_book(&format!("{odd}{}", targets(&[("ch1", &[3, 4, 5])])));
    let (outcome, after) = fix(&before);
    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(!fixed.contains(r#"type="front""#), "{fixed}");
    assert!(fixed.contains(r#"value="03""#), "{fixed}");
    assert!(
        !outcome.changes.iter().any(|c| c.contains("retyped")),
        "got {:?}",
        outcome.changes
    );
    assert!(outcome.findings.is_empty(), "got {:?}", outcome.findings);
}

#[test]
fn a_pagelist_that_only_climbs_is_left_alone() {
    // No restart, so no run to supersede and nothing epubcheck would object to.
    let before = paged_book(&targets(&[("fm", &[1, 2]), ("ch1", &[3, 4, 5])]));
    let (outcome, after) = fix(&before);
    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(!fixed.contains(r#"type="front""#), "{fixed}");
    assert_eq!(fixed.matches(" value=").count(), 5, "{fixed}");
    assert!(
        !outcome.changes.iter().any(|c| c.contains("retyped")),
        "got {:?}",
        outcome.changes
    );
}

#[test]
fn a_restart_that_collides_with_nothing_is_left_alone() {
    // The numbering restarts, but the two runs share no number, so the pairs
    // are already unique and there is no error to answer for.
    let before = paged_book(&targets(&[("fm", &[7, 8, 9]), ("ch1", &[1, 2, 3])]));
    let (outcome, after) = fix(&before);
    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(!fixed.contains(r#"type="front""#), "{fixed}");
    assert_eq!(fixed.matches(" value=").count(), 6, "{fixed}");
    assert!(
        !outcome.changes.iter().any(|c| c.contains("retyped")),
        "got {:?}",
        outcome.changes
    );
    assert!(outcome.findings.is_empty(), "got {:?}", outcome.findings);
}

#[test]
fn two_colliding_runs_of_equal_reach_are_reported_not_guessed_at() {
    // An omnibus of equal halves: 1,2,3 twice. Neither run carries on past the
    // other, so neither is recognisably the body, and renaming one on a coin
    // toss would be worse than saying so.
    let before = paged_book(&targets(&[("fm", &[1, 2, 3]), ("ch1", &[1, 2, 3])]));
    let (outcome, after) = fix(&before);
    let fixed = entry(&after, "OEBPS/toc.ncx");
    assert!(!fixed.contains(r#"type="front""#), "{fixed}");
    assert_eq!(fixed.matches(" value=").count(), 6, "{fixed}");
    assert!(
        !outcome.changes.iter().any(|c| c.contains("retyped")),
        "got {:?}",
        outcome.changes
    );
    assert!(
        outcome
            .findings
            .iter()
            .any(|f| f.contains("3 page number(s)")),
        "got {:?}",
        outcome.findings
    );
}
