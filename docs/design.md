# Design Notes

Concise reference for `epubfix`'s cross-cutting repair rules.

## EPUB 2 vs. EPUB 3 Rules

Several fixers branch on `<package version>`:

- **EPUB 3 (HTML5):** strips or rehouses the full HTML5-disallowed presentational attribute set and clamps `border` to `""` or `"1"`. `content-type-meta` runs only on EPUB 3.
- **EPUB 2 (XHTML 1.1):** keeps attributes legal in XHTML 1.1 (such as `align`/`valign` on rows and cells, `cellpadding`/`cellspacing`/`frame`/`rules`/`width`/`border` on `<table>`). `img-alt` and `version-mismatch` run only on EPUB 2. Well-formed `data-*` attributes are reported rather than deleted under EPUB 2.

### Presentational Attribute Rehousing

Presentational attributes apply at the CSS presentational-hints origin, below all author stylesheets:

- If a stylesheet already sets the property, the attribute is inert and removed.
- If no stylesheet sets it, `epubfix` converts the attribute into a generated `<style>` block at the start of `<head>` inside `@layer epubfix-hints { ... }` (one class per distinct declaration). Because unlayered author rules beat layered rules regardless of specificity, this preserves cascade precedence.
- `--preserve-presentation` converts attributes to inline styles unconditionally; `--strip-presentation` drops supported attributes without rehousing. Unsupported attributes are kept and reported.

## Version Retagging

Retagging runs before other fixers so version-sensitive passes apply the right ruleset. It triggers only on observed validation errors, never on valid features (for example, inline `<svg>` is legal in EPUB 2 and does not trigger an upgrade):

- **Decisive EPUB 3 signals:** HTML5-only elements (`section`, `article`, `nav`, `figure`, `video`, `math`, etc.), `epub:` attributes, `<meta charset>`, a nav document, `<meta refines>`, or inline content directly inside `<form>`/`<fieldset>`.
- **Suggestive signals:** inline content in block-only containers such as `<blockquote>` (wrapped in `<div>` below threshold; retagged above threshold), XHTML 1.1 DOCTYPEs, named character entities, legacy `opf:*` attributes, and NCX-without-nav.

### EPUB 2 → EPUB 3 Upgrade Steps

1. Update `<package version="3.0">` and add `dcterms:modified` if absent.
2. Replace XHTML 1.1 DOCTYPEs with `<!DOCTYPE html>` and convert named character entities to numeric entities.
3. Rewrite `opf:role`, `opf:file-as`, and `opf:scheme` to `<meta refines>`.
4. Generate a `properties="nav"` navigation document from the NCX (spine-ordered; falls back to document headings `h1`–`h3` / titles if `navMap` is empty) while keeping the NCX in the manifest for backward compatibility.
5. Scan documents to populate manifest `properties` (`svg`, `scripted`, `mathml`, `remote-resources`, respecting per-property media-type rules).

### EPUB 3 → EPUB 2 Downgrade Steps

Update `<package version="2.0">`, remove EPUB 3-only package constructs (`<meta property>`, manifest `properties`), and restore `spine/@toc` pointing to the NCX.

## Differential Safety Gate & Rollback

Both version retagging and `tests/common/verify.rs` use a **differential** check (comparing before vs. after, rather than requiring the input to be defect-free):

- No archive entry dropped unintentionally.
- No ID lost or newly duplicated.
- No visible body text changed.
- No previously resolving markup, NCX, OPF, or CSS reference broken.
- No document previously reachable from navigation made unreachable.

If a retag fails the gate, the clone is discarded and the book is left untouched. During individual fixer passes, an undo log rolls back the entire pass if any previously well-formed XML file becomes malformed.
