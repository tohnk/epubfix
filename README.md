# epubfix

Repairs common EPUB 2 and EPUB 3 validation errors in place. Drop the executable into a folder of `.epub` files and run it, or pass paths on the command line.

```text
$ epubfix
Scanning /home/you/Books ...
Broken Book.epub:
    package version 1.0 -> 2.0
    removed spine/@page-map
    sanitised 2 id(s)
    stripped 697 legacy attribute(s) for EPUB 3 [valignx693, borderx4]
    index_split_212.html: 6 empty anchor(s) removed, 8 anchor id(s) moved to a legal element
    renamed 1 file(s)
    renumbered playOrder (3 target(s))
    synced NCX dtb:uid to OPF identifier
Fine Book.epub: nothing to do

Done: 1 fixed, 1 already clean, 0 failed.
```

> `epubfix` checks far less than EPUBCheck does — run EPUBCheck to confirm full validity.

## Usage

With no paths, `epubfix` scans the directory containing the executable (not the working directory).

```sh
epubfix --dry-run -r ~/Books        # preview changes and triage issues without writing
epubfix -r ~/"Calibre Library"      # repair a library in place (creates .bak backups)
epubfix --keep-version book.epub    # repair without changing the declared EPUB version
epubfix --only ncx-uid book.epub    # run specific fixer(s) only
epubfix --list                      # list all fixers and their EPUBCheck codes
```

### Options

| Option | Effect |
| --- | --- |
| `-n`, `--dry-run` | Report what would change; write nothing |
| `--no-backup` | Do not write a `.bak` copy of the original |
| `-r`, `--recursive` | Descend into subdirectories when scanning folders |
| `--keep-version` | Never change a book's declared EPUB version |
| `--preserve-presentation` | Convert supported presentational attributes to inline CSS even when overridden by a stylesheet |
| `--strip-presentation` | Remove supported presentational attributes instead of rehousing them in CSS |
| `--language-detect=MODE` | Policy for writing missing `<dc:language>` from text: `en-only` (default), `any`, or `off` |
| `--keep-missing-images` | Report missing `<img>` files instead of removing them |
| `--only NAMES` | Run only the named fixers (comma-separated; see `--list`) |
| `-l`, `--list` | List available fixers and exit |
| `--pause` / `--no-pause` | Wait (or don't wait) for Enter before exiting |
| `-h`, `--help`, `-V`, `--version` | Show help or version |

### Exit Status

| Code | Meaning |
| --- | --- |
| `0` | All books processed cleanly |
| `1` | At least one book failed to process |
| `2` | Invalid arguments |
| `3` | Processing succeeded, but some books have findings or remaining problems needing manual attention |

## What It Fixes

Run `epubfix --list` for the complete ordered list of fixers and their EPUBCheck codes. Major categories include:

- **Packaging & OPF:** OCF `mimetype` placement/compression, UTF-16→UTF-8 transcoding, `container.xml` rootfile, OEBPS `1.0`→`2.0` version, `spine/@toc`, Adobe `spine/@page-map` conversion to NCX `<pageList>`, media types, manifest/guide references, `unique-identifier`, missing/empty metadata (`<dc:language>`, UUIDs, dangling `<meta refines>`), undeclared resources, and unsafe archive filenames.
- **Markup, IDs & Structure:** Truncated documents, bare fragments, XHTML namespaces, invalid/duplicate XML IDs, `<a name>` migration, malformed `data-*` attributes, keyword casing, obsolete/legacy table and presentational attributes (rehoused into `@layer epubfix-hints` CSS by default when not overridden), `<center>`/`<u>`, decorative `<img>` `alt`, nested/misplaced anchors, misplaced blockquotes, bare `<col>`, and inline-in-block containers.
- **Links, CSS & Navigation:** Relocated/dangling resource and CSS `url()`/`@import` references, prohibited CSS bidi properties, dead private URL schemes (`kindle:`, `calibre:`), broken fragments, NCX dead entries / `pageList` / `navPoint` IDs / `playOrder` / `dtb:uid`, and EPUB 3 `nav`/NCX spine ordering.

### Version Retagging

When a book's declared `<package version>` disagrees decisively with its content, `epubfix` updates the declaration before running other fixers (disable with `--keep-version`):

| Input | Action |
| --- | --- |
| Declares EPUB 2, content requires HTML5/EPUB 3 | Upgraded to `3.0` with generated nav, metadata, and manifest properties |
| Declares EPUB 3, content is pure EPUB 2 | Downgraded to `2.0` with EPUB 3-only package constructs removed |
| Evidence mixed, weak, or already valid | Declaration kept; repaired against declared version |

See [`docs/design.md`](docs/design.md) for details on EPUB 2 vs. EPUB 3 rules, presentational CSS rehousing, retagging criteria, and the differential verification gate.

## Safety

- **No-op on clean books:** untouched books are not rewritten.
- **In-memory + atomic replace:** all passes run in memory; modified books are written once to a sibling `.epubfix.tmp` and renamed over the original.
- **Pristine `.bak` backups:** written beside each modified book (unless `--no-backup`) and never overwritten by subsequent runs.
- **Byte-slice markup editing:** edits splice exact byte spans rather than reserializing documents; non-UTF-8 resources pass through untouched.
- **Per-pass rollback & panic isolation:** any pass that turns a previously well-formed XML file malformed is rolled back completely, and a panic on one book is caught so the rest of a sweep continues.
- **Findings over guessing:** unrepairable defects are reported under "needs manual attention" (exit status `3`) instead of silently discarded.

## Building & Testing

Requires Rust 1.88 or newer (Edition 2024, no C dependencies):

```sh
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
```

Cross-compile for Windows from Linux:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

## Adding a Fix

Implement `Fixer` (`src/fixers/mod.rs`) and register it in `fixers::all()` (passes reading/rewriting links must run before `filenames`):

```rust
pub trait Fixer {
    fn name(&self) -> &'static str;
    fn codes(&self) -> &'static [&'static str];
    fn description(&self) -> &'static str;
    fn apply(&self, book: &mut Book) -> Outcome;
}
```

Use `Book` helpers (`opf_text`, `ncx_text`, `markup_names`, `text`, `set_text`, `rename`, `epub_version`, `reference_index`) and the byte-span scanner `epubfix::markup::{scan, Edits}`. A fixer must be a no-op on unrecognized input, report only changes actually made, and record findings when unsure.

## License

MIT (see `Cargo.toml`).
