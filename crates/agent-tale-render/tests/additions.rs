//! Our additions to plain markdown HTML (rules 1 to 6 of rust-03a).

use agent_tale_core::read_body;
use agent_tale_render::{Heading, Options, Rendered, heading_id, render};

/// Tales that exist, and their addresses.
fn href(slug: &str) -> Option<String> {
    ["other", "with-heading", "quote\"d"]
        .contains(&slug)
        .then(|| format!("/tales/{slug}/"))
}

fn page(markdown: &str, options: Options) -> Rendered {
    let body = read_body(markdown).unwrap_or_else(|| panic!("unreadable"));
    render(&body, &href, &options)
}

fn html(markdown: &str) -> String {
    page(markdown, Options::default()).html
}

fn allowing_html(markdown: &str) -> String {
    page(
        markdown,
        Options {
            allow_html: true,
            ..Options::default()
        },
    )
    .html
}

// ─── 1. Wikilinks ───

#[test]
fn a_wikilink_to_a_tale_is_a_link() {
    assert_eq!(
        html("See [[other]] and [[other|the other one]]."),
        "<p>See <a class=\"wikilink\" href=\"/tales/other/\">other</a> and \
         <a class=\"wikilink\" href=\"/tales/other/\">the other one</a>.</p>"
    );
}

#[test]
fn a_wikilink_to_a_heading_adds_the_heading_id() {
    assert_eq!(
        html("[[with-heading#Why We Built It!|why]]"),
        "<p><a class=\"wikilink\" href=\"/tales/with-heading/#why-we-built-it\">why</a></p>"
    );
}

#[test]
fn a_broken_wikilink_is_no_link() {
    assert_eq!(
        html("See [[gone]] and [[gone|its alias]]."),
        "<p>See <span class=\"wikilink wikilink-broken\">gone</span> and \
         <span class=\"wikilink wikilink-broken\">its alias</span>.</p>"
    );
}

#[test]
fn an_embed_and_an_unreadable_wikilink_stay_text() {
    assert_eq!(
        html("![[other]] and [[ ]] and [[other|]]"),
        "<p>![[other]] and [[ ]] and [[other|]]</p>"
    );
}

#[test]
fn wikilinks_in_code_and_html_stay_as_written() {
    assert_eq!(
        html("`[[other]]` and <b>[[other]]</b>"),
        "<p><code>[[other]]</code> and &lt;b&gt;<a class=\"wikilink\" href=\"/tales/other/\">other</a>&lt;/b&gt;</p>"
    );
}

#[test]
fn a_wikilink_inside_a_link_is_not_a_second_link() {
    assert_eq!(
        html("[see [[other]]](/x)"),
        "<p><a href=\"/x\">see <span class=\"wikilink\">other</span></a></p>"
    );
}

#[test]
fn display_text_and_address_are_escaped() {
    assert_eq!(
        html("[[quote\"d|a > b & \"c\"]]"),
        "<p><a class=\"wikilink\" href=\"/tales/quote&quot;d/\">a &gt; b &amp; &quot;c&quot;</a></p>"
    );
}

// ─── 2. Heading ids ───

#[test]
fn every_heading_gets_an_id() {
    assert_eq!(
        html("# Hello, World!\n\nSetext\n---"),
        "<h1 id=\"hello-world\">Hello, World!</h1>\n<h2 id=\"setext\">Setext</h2>"
    );
}

#[test]
fn two_headings_with_the_same_text_get_different_ids() {
    let page = page(
        "# Notes\n## Notes\n### Notes\n## notes-1",
        Options::default(),
    );
    let ids: Vec<_> = page.headings.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["notes", "notes-1", "notes-2", "notes-1-1"]);
}

#[test]
fn a_thai_heading_keeps_its_letters_and_marks() {
    let page = page("## ภาษาไทย ที่นี่ 🌱", Options::default());
    assert_eq!(page.headings[0].id, "ภาษาไทย-ที่นี่");
    assert_eq!(page.html, "<h2 id=\"ภาษาไทย-ที่นี่\">ภาษาไทย ที่นี่ 🌱</h2>");
}

#[test]
fn a_heading_with_nothing_left_is_a_section() {
    let page = page("# 🌱\n\n# !!!", Options::default());
    let ids: Vec<_> = page.headings.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["section", "section-1"]);
}

#[test]
fn the_headings_are_returned_with_level_id_and_plain_text() {
    let page = page(
        "# The *first* `one`\n\nText.\n\n### About [[other|that tale]]",
        Options::default(),
    );
    assert_eq!(
        page.headings,
        [
            Heading {
                level: 1,
                id: "the-first-one".into(),
                text: "The first one".into()
            },
            Heading {
                level: 3,
                id: "about-that-tale".into(),
                text: "About that tale".into()
            },
        ]
    );
}

#[test]
fn hyphens_are_trimmed_from_both_ends() {
    assert_eq!(heading_id("🌱 Growing things 🌱"), "growing-things");
    assert_eq!(heading_id(" - Dash - "), "dash");
    assert_eq!(heading_id("--"), "section");
    // Only the ends: inside, hyphens stay as written.
    assert_eq!(heading_id("a -- b"), "a----b");
}

#[test]
fn the_id_rule() {
    assert_eq!(
        heading_id("Snake_case and kebab-case"),
        "snake_case-and-kebab-case"
    );
    assert_eq!(heading_id("Ünïcödé Straße"), "ünïcödé-straße");
    assert_eq!(heading_id("a  b"), "a--b");
    assert_eq!(heading_id("C++ & Rust 2024"), "c--rust-2024");
}

// ─── 3. Safe by default ───

#[test]
fn raw_html_is_shown_as_text() {
    assert_eq!(
        html("<script>alert(1)</script>\n\nA <b onclick=\"x()\">tag</b> and <!-- a comment -->."),
        "&lt;script&gt;alert(1)&lt;/script&gt;\n<p>A &lt;b onclick=&quot;x()&quot;&gt;tag&lt;/b&gt; and &lt;!-- a comment --&gt;.</p>"
    );
}

#[test]
fn raw_html_passes_through_when_allowed() {
    assert_eq!(
        allowing_html("<div class=\"x\">\nblock\n</div>\n\nA <b>tag</b> and <!-- a comment -->."),
        "<div class=\"x\">\nblock\n</div>\n<p>A <b>tag</b> and <!-- a comment -->.</p>"
    );
}

#[test]
fn a_dangerous_link_gets_an_empty_address_with_or_without_html() {
    let markdown = "[js](javascript:alert(1)) [vb](vbscript:x) [data](data:text/html,x) ![i](data:image/png;base64,AA)";
    let expected = "<p><a href=\"\">js</a> <a href=\"\">vb</a> <a href=\"\">data</a> \
                    <img src=\"\" alt=\"i\" loading=\"lazy\" decoding=\"async\" /></p>";
    assert_eq!(html(markdown), expected);
    assert_eq!(allowing_html(markdown), expected);
}

#[test]
fn text_attributes_and_code_are_escaped() {
    assert_eq!(
        html("[a & b](/x?a=1&b=\"2\" \"t <&>\") `<&>`\n\n```\n<&>\n```"),
        "<p><a href=\"/x?a=1&amp;b=%222%22\" title=\"t &lt;&amp;&gt;\">a &amp; b</a> <code>&lt;&amp;&gt;</code></p>\n\
         <pre><code>&lt;&amp;&gt;\n</code></pre>"
    );
}

// ─── 4. Code blocks ───

#[test]
fn a_code_block_has_its_language_and_no_colouring() {
    assert_eq!(
        html("```rust title=x\nlet a = \"<b>\";\n```"),
        "<pre><code class=\"language-rust\">let a = &quot;&lt;b&gt;&quot;;\n</code></pre>"
    );
}

// ─── 5. Links out ───

#[test]
fn a_link_to_another_site_gets_rel_and_no_target() {
    assert_eq!(
        html(
            "[a](https://example.com) [b](HTTP://x.y) [c](//cdn.example.com/x) <https://auto.example.com> www.example.com"
        ),
        "<p><a href=\"https://example.com\" rel=\"noopener noreferrer\">a</a> \
         <a href=\"HTTP://x.y\" rel=\"noopener noreferrer\">b</a> \
         <a href=\"//cdn.example.com/x\" rel=\"noopener noreferrer\">c</a> \
         <a href=\"https://auto.example.com\" rel=\"noopener noreferrer\">https://auto.example.com</a> \
         <a href=\"http://www.example.com\" rel=\"noopener noreferrer\">www.example.com</a></p>"
    );
}

#[test]
fn a_local_or_mail_link_gets_no_rel() {
    assert_eq!(
        html("[a](/tales/x/) [b](#top) [c](other.html) [d](mailto:a@b.c)"),
        "<p><a href=\"/tales/x/\">a</a> <a href=\"#top\">b</a> <a href=\"other.html\">c</a> \
         <a href=\"mailto:a@b.c\">d</a></p>"
    );
}

// ─── 6. Images ───

#[test]
fn an_image_loads_lazily_with_its_alt_and_address_as_written() {
    assert_eq!(
        html("Look: ![A *small* cat](../img/cat.png \"Cat\")"),
        "<p>Look: <img src=\"../img/cat.png\" alt=\"A small cat\" title=\"Cat\" loading=\"lazy\" decoding=\"async\" /></p>"
    );
}

// ─── 7. The common extras, as the library writes them ───

#[test]
fn a_task_list_checkbox_is_disabled() {
    assert_eq!(
        html("- [ ] to do\n- [x] done"),
        "<ul>\n<li><input type=\"checkbox\" disabled=\"\" /> to do</li>\n\
         <li><input type=\"checkbox\" disabled=\"\" checked=\"\" /> done</li>\n</ul>"
    );
}

#[test]
fn plain_mode_adds_nothing() {
    let plain = Options {
        plain: true,
        ..Options::default()
    };
    assert_eq!(
        page("# Hi\n\n[[other]] [x](https://x.y) ![i](/i.png)", plain).html,
        "<h1>Hi</h1>\n<p>[[other]] <a href=\"https://x.y\">x</a> <img src=\"/i.png\" alt=\"i\" /></p>"
    );
}

// ─── Figures (rust-03b) ───

#[test]
fn an_image_alone_in_its_paragraph_is_a_figure_captioned_by_its_alt() {
    assert_eq!(
        html("Before.\n\n![The graph, at noon.](/i/graph.png)\n\nAfter."),
        "<p>Before.</p>\n<figure><img src=\"/i/graph.png\" alt=\"The graph, at noon.\" loading=\"lazy\" decoding=\"async\" />\
         <figcaption aria-hidden=\"true\">The graph, at noon.</figcaption></figure>\n<p>After.</p>"
    );
}

#[test]
fn a_figure_with_a_title_is_captioned_by_the_title() {
    assert_eq!(
        html("![A cat](/cat.png \"Our cat, asleep\")"),
        "<figure><img src=\"/cat.png\" alt=\"A cat\" title=\"Our cat, asleep\" loading=\"lazy\" decoding=\"async\" />\
         <figcaption>Our cat, asleep</figcaption></figure>"
    );
}

#[test]
fn an_image_with_no_alt_or_title_is_a_figure_without_caption() {
    assert_eq!(
        html("![](/x.png)"),
        "<figure><img src=\"/x.png\" alt=\"\" loading=\"lazy\" decoding=\"async\" /></figure>"
    );
}

#[test]
fn an_image_among_words_or_in_a_tight_list_stays_inline() {
    assert_eq!(
        html("See ![a](/a.png) here."),
        "<p>See <img src=\"/a.png\" alt=\"a\" loading=\"lazy\" decoding=\"async\" /> here.</p>"
    );
    assert_eq!(
        html("- ![a](/a.png)"),
        "<ul>\n<li><img src=\"/a.png\" alt=\"a\" loading=\"lazy\" decoding=\"async\" /></li>\n</ul>"
    );
}
