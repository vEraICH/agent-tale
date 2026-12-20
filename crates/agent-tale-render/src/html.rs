//! The HTML writer. It walks the tree and writes what `markdown::to_html_with_options` writes from
//! the same source (`markdown` 1.0.0, `src/to_html.rs`), with the safe defaults, then adds our
//! rules unless the options say plain.
//!
//! That writer works from parse events, and copies a few line endings from the source; the tree
//! has none, so this one takes them from the source by the nodes' positions: the document's line
//! ending, the one after a forced break, and whether the document ends with one.

use std::collections::HashMap;
use std::mem;

use agent_tale_core::{Segment, WikilinkData, split_text};
use markdown::mdast::{AlignKind, Node};

use crate::id::{Ids, heading_id};
use crate::{Heading, Options, Rendered};

/// Schemes allowed in a link and in an image, as the `markdown` crate allows them.
const SAFE_HREF: [&str; 6] = ["http", "https", "irc", "ircs", "mailto", "xmpp"];
const SAFE_SRC: [&str; 2] = ["http", "https"];

pub(crate) struct Writer<'a> {
    source: &'a str,
    /// The document's first line ending, used for every one the writer makes.
    eol: &'static str,
    href: &'a dyn Fn(&str) -> Option<String>,
    options: &'a Options,
    out: String,
    /// One entry per open list (tight or not), block quote or footnote (never tight).
    tight: Vec<bool>,
    /// The first definition of each identifier: its address and title.
    definitions: HashMap<String, (String, Option<String>)>,
    /// Footnote definitions as written: identifier and HTML, in document order.
    footnotes: Vec<(String, String)>,
    /// Footnotes called: identifier and how often, in order of first call.
    calls: Vec<(String, usize)>,
    /// The checkbox of the task-list item whose first paragraph comes next, with the space or
    /// tab written after it (the tree drops that one character).
    check: Option<(bool, &'a str)>,
    /// Inside a link's text: a wikilink there is not made a second link.
    in_link: usize,
    ids: Ids,
    headings: Vec<Heading>,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(
        source: &'a str,
        href: &'a dyn Fn(&str) -> Option<String>,
        options: &'a Options,
    ) -> Self {
        Self {
            source,
            eol: first_line_ending(source),
            href,
            options,
            out: String::new(),
            tight: Vec::new(),
            definitions: HashMap::new(),
            footnotes: Vec::new(),
            calls: Vec::new(),
            check: None,
            in_link: 0,
            ids: Ids::default(),
            headings: Vec::new(),
        }
    }

    pub(crate) fn document(mut self, root: &Node) -> Rendered {
        self.collect_definitions(root);
        let children = root.children().map_or(&[][..], Vec::as_slice);
        self.flow(children);
        // The line ending after the last block that writes anything, if the source has one.
        let last = children
            .iter()
            .rev()
            .find(|n| !matches!(n, Node::Definition(_) | Node::FootnoteDefinition(_)));
        if let Some(end) = last.and_then(end_offset)
            && self.source[end..].contains(['\n', '\r'])
        {
            self.source_line_ending_after(end);
        }
        if !self.calls.is_empty() {
            self.footnote_section();
        }
        Rendered {
            html: self.out,
            headings: self.headings,
        }
    }

    // ─── Output ───

    fn push(&mut self, value: &str) {
        self.out.push_str(value);
    }

    fn line_ending(&mut self) {
        self.out.push_str(self.eol);
    }

    fn line_ending_if_needed(&mut self) {
        if !matches!(self.out.as_bytes().last(), None | Some(b'\n' | b'\r')) {
            self.line_ending();
        }
    }

    /// The line ending written in the source after `offset` (the end of a block), unless the
    /// output already ends with one. In a file with mixed line endings this is not always the
    /// document's first.
    fn source_line_ending_after(&mut self, offset: usize) {
        if !matches!(self.out.as_bytes().last(), None | Some(b'\n' | b'\r')) {
            let eol = first_line_ending(self.source.get(offset..).unwrap_or(""));
            self.out.push_str(eol);
        }
    }

    fn text_encoded(&mut self, value: &str) {
        self.out.push_str(&encode(value, true));
    }

    fn plain(&self) -> bool {
        self.options.plain
    }

    // ─── Blocks ───

    fn flow(&mut self, nodes: &[Node]) {
        let mut previous: Option<&Node> = None;
        for node in nodes {
            // The source's line ending between two blocks is written, unless the writer drops
            // it: after a paragraph in a tight list, a definition or a footnote definition.
            if let Some(previous) = previous
                && !self.drops_line_ending_after(previous)
            {
                match end_offset(previous) {
                    Some(end) => self.source_line_ending_after(end),
                    None => self.line_ending_if_needed(),
                }
            }
            self.block(node);
            previous = Some(node);
        }
    }

    fn drops_line_ending_after(&self, node: &Node) -> bool {
        match node {
            Node::Paragraph(_) => self.is_tight(),
            Node::Definition(_) | Node::FootnoteDefinition(_) => true,
            _ => false,
        }
    }

    fn is_tight(&self) -> bool {
        self.tight.last().copied().unwrap_or(false)
    }

    fn block(&mut self, node: &Node) {
        match node {
            Node::Paragraph(p) if !self.plain() && !self.is_tight() && self.check.is_none() => {
                match sole_image(&p.children) {
                    Some(image) => self.figure(image),
                    None => self.paragraph(&p.children),
                }
            }
            Node::Paragraph(p) => self.paragraph(&p.children),
            Node::Heading(h) => {
                let text = plain_text(&h.children);
                let id = self.ids.unique(&text);
                self.line_ending_if_needed();
                self.push(&format!("<h{}", h.depth));
                if !self.plain() {
                    self.push(" id=\"");
                    self.text_encoded(&id);
                    self.push("\"");
                }
                self.push(">");
                self.inlines(&h.children);
                self.push(&format!("</h{}>", h.depth));
                self.headings.push(Heading {
                    level: h.depth,
                    id,
                    text,
                });
            }
            Node::ThematicBreak(_) => {
                self.line_ending_if_needed();
                self.push("<hr />");
            }
            Node::Blockquote(q) => {
                self.tight.push(false);
                self.line_ending_if_needed();
                self.push("<blockquote>");
                self.flow(&q.children);
                self.tight.pop();
                self.line_ending_if_needed();
                self.push("</blockquote>");
            }
            Node::List(list) => {
                let loose = list.spread
                    || list
                        .children
                        .iter()
                        .any(|i| matches!(i, Node::ListItem(item) if item.spread));
                self.tight.push(!loose);
                self.line_ending_if_needed();
                self.push(if list.ordered { "<ol" } else { "<ul" });
                if let Some(start) = list.start.filter(|s| list.ordered && *s != 1) {
                    self.push(&format!(" start=\"{start}\""));
                }
                self.push(">");
                for item in &list.children {
                    self.list_item(item);
                }
                self.tight.pop();
                self.line_ending();
                self.push(if list.ordered { "</ol>" } else { "</ul>" });
            }
            Node::Code(code) => self.code(node, code),
            Node::Html(html) => {
                self.line_ending_if_needed();
                self.raw_html(&html.value);
            }
            Node::Table(table) => self.table(&table.children, &table.align),
            Node::FootnoteDefinition(def) => {
                // Written now, in place, so calls inside it count in document order; shown in
                // the footnote section at the end.
                let outer = mem::take(&mut self.out);
                self.tight.push(false);
                self.flow(&def.children);
                self.tight.pop();
                let html = mem::replace(&mut self.out, outer);
                self.footnotes.push((def.identifier.clone(), html));
            }
            Node::Definition(_) => {}
            // Anything else (only inline nodes are left) as inline content.
            other => self.inline(other),
        }
    }

    fn paragraph(&mut self, children: &[Node]) {
        let tight = self.is_tight();
        if !tight {
            self.line_ending_if_needed();
            self.push("<p>");
        }
        if let Some((checked, space)) = self.check.take() {
            self.push("<input type=\"checkbox\" disabled=\"\" ");
            if checked {
                self.push("checked=\"\" ");
            }
            self.push("/>");
            self.push(space);
        }
        self.inlines(children);
        if !tight {
            self.push("</p>");
        }
    }

    /// An image alone in its paragraph, as a figure with a caption: the image's title, or else
    /// its alt text. A caption made from the alt text is hidden from screen readers, which
    /// already read the alt text. No caption when both are empty.
    fn figure(&mut self, image: &Node) {
        let (url, alt, title) = match image {
            Node::Image(i) => (i.url.clone(), i.alt.as_str(), i.title.clone()),
            Node::ImageReference(r) => {
                let (url, title) = self.definition(&r.identifier);
                (url, r.alt.as_str(), title)
            }
            _ => return self.inline(image),
        };
        self.line_ending_if_needed();
        self.push("<figure>");
        self.image(&url, alt, title.as_deref());
        match title.as_deref().filter(|t| !t.is_empty()) {
            Some(title) => {
                self.push("<figcaption>");
                self.text_encoded(title);
                self.push("</figcaption>");
            }
            None if !alt.is_empty() => {
                self.push("<figcaption aria-hidden=\"true\">");
                self.text_encoded(alt);
                self.push("</figcaption>");
            }
            None => {}
        }
        self.push("</figure>");
    }

    fn list_item(&mut self, node: &Node) {
        let Node::ListItem(item) = node else {
            return self.block(node);
        };
        self.line_ending_if_needed();
        self.push("<li>");
        self.check = item
            .checked
            .map(|checked| (checked, self.space_after_check(node)));
        self.flow(&item.children);
        self.check = None;
        let last = item
            .children
            .iter()
            .rev()
            .find(|n| !matches!(n, Node::Definition(_) | Node::FootnoteDefinition(_)));
        let tight_paragraph = self.is_tight() && matches!(last, Some(Node::Paragraph(_)));
        if !tight_paragraph && last.is_some() {
            self.line_ending_if_needed();
        }
        self.push("</li>");
    }

    /// The space or tab after a task-list item's `[ ]`, as written.
    fn space_after_check(&self, item: &Node) -> &'a str {
        let source = self.source;
        let start = item.position().map_or(0, |p| p.start.offset);
        source[start..]
            .find(']')
            .map(|i| start + i + 1)
            .and_then(|at| {
                source[at..]
                    .chars()
                    .next()
                    .map(|c| &source[at..at + c.len_utf8()])
            })
            .filter(|s| matches!(*s, " " | "\t"))
            .unwrap_or(" ")
    }

    fn code(&mut self, node: &Node, code: &markdown::mdast::Code) {
        self.line_ending_if_needed();
        self.push("<pre><code");
        if let Some(lang) = &code.lang {
            self.push(" class=\"language-");
            self.text_encoded(lang);
            self.push("\"");
        }
        self.push(">");
        match self.fence(node) {
            // Indented: every line is content.
            None => {
                self.text_encoded(&code.value);
                self.line_ending_if_needed();
                self.push("</code></pre>");
            }
            // Fenced and closed: the lines between the fences, each with its line ending.
            Some((lines, true)) => {
                if lines > 2 {
                    self.text_encoded(&code.value);
                    self.line_ending();
                }
                self.push("</code></pre>");
            }
            // Fenced and never closed: it runs to the end of its container, with the line
            // ending after its last line if that is inside it. Inside a container the library
            // writes one more line ending, as CommonMark counts the one after the code as part
            // of it.
            Some((lines, false)) => {
                self.text_encoded(&code.value);
                if let Some(slice) = node
                    .position()
                    .and_then(|p| self.source.get(p.start.offset..p.end.offset))
                    && slice.ends_with(['\n', '\r'])
                    && !code.value.is_empty()
                {
                    let at = slice.trim_end_matches(['\n', '\r']).len();
                    self.push(first_line_ending(&slice[at..]));
                }
                if lines > 1 && !self.tight.is_empty() {
                    self.line_ending();
                }
                if !code.value.is_empty() {
                    self.line_ending_if_needed();
                }
                self.push("</code></pre>");
                self.line_ending_if_needed();
            }
        }
    }

    /// For fenced code: how many lines it spans, and whether a closing fence ends it.
    /// `None` for indented code.
    fn fence(&self, node: &Node) -> Option<(usize, bool)> {
        let position = node.position()?;
        let slice = self
            .source
            .get(position.start.offset..position.end.offset)?;
        let opening = slice.trim_start_matches([' ', '\t']);
        let marker = opening.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let width = opening.chars().take_while(|&c| c == marker).count();
        if width < 3 {
            return None;
        }
        let lines = position.end.line - position.start.line + 1;
        let last = slice.lines().last().unwrap_or("");
        let last = last
            .trim_start_matches([' ', '\t', '>'])
            .trim_end_matches([' ', '\t']);
        let closed =
            lines > 1 && last.chars().count() >= width && last.chars().all(|c| c == marker);
        Some((lines, closed))
    }

    fn table(&mut self, rows: &[Node], align: &[AlignKind]) {
        self.line_ending_if_needed();
        self.push("<table>");
        for (i, row) in rows.iter().enumerate() {
            let Node::TableRow(row) = row else { continue };
            let head = i == 0;
            if head {
                self.line_ending_if_needed();
                self.push("<thead>");
            } else if i == 1 {
                // The line ending after the delimiter row comes before the body.
                self.line_ending();
                self.push("<tbody>");
            }
            self.line_ending_if_needed();
            self.push("<tr>");
            // As many cells as the delimiter row has: extra ones dropped, missing ones empty.
            for (column, align) in align.iter().enumerate() {
                self.line_ending_if_needed();
                self.push(if head { "<th" } else { "<td" });
                self.push(match align {
                    AlignKind::Left => " align=\"left\"",
                    AlignKind::Right => " align=\"right\"",
                    AlignKind::Center => " align=\"center\"",
                    AlignKind::None => "",
                });
                self.push(">");
                if let Some(Node::TableCell(cell)) = row.children.get(column) {
                    self.inlines(&cell.children);
                }
                self.push(if head { "</th>" } else { "</td>" });
            }
            self.line_ending_if_needed();
            self.push("</tr>");
            if head {
                self.line_ending_if_needed();
                self.push("</thead>");
            }
        }
        if rows.len() > 1 {
            self.line_ending_if_needed();
            self.push("</tbody>");
        }
        self.line_ending_if_needed();
        self.push("</table>");
    }

    // ─── Inline content ───

    fn inlines(&mut self, nodes: &[Node]) {
        for node in nodes {
            self.inline(node);
        }
    }

    fn inline(&mut self, node: &Node) {
        match node {
            Node::Text(t) => self.text(&t.value),
            Node::Emphasis(x) => self.wrap("em", &x.children),
            Node::Strong(x) => self.wrap("strong", &x.children),
            Node::Delete(x) => self.wrap("del", &x.children),
            Node::InlineCode(c) => {
                let value = self.inline_code(node, &c.value);
                self.push("<code>");
                self.text_encoded(&value);
                self.push("</code>");
            }
            Node::Break(_) => {
                self.push("<br />");
                // The line ending after the break, as written.
                let at = node.position().map_or(0, |p| p.start.offset);
                let eol = first_line_ending(&self.source[at..]);
                self.push(eol);
            }
            Node::Html(h) => self.raw_html(&h.value),
            Node::Link(l) => self.link(&l.url, l.title.as_deref(), &l.children),
            Node::LinkReference(r) => {
                let (url, title) = self.definition(&r.identifier);
                self.link(&url, title.as_deref(), &r.children);
            }
            Node::Image(i) => self.image(&i.url, &i.alt, i.title.as_deref()),
            Node::ImageReference(r) => {
                let (url, title) = self.definition(&r.identifier);
                self.image(&url, &r.alt, title.as_deref());
            }
            Node::FootnoteReference(f) => self.call(&f.identifier),
            other => self.inlines(other.children().map_or(&[][..], Vec::as_slice)),
        }
    }

    /// Inline code as the library writes it: each line ending a space, then one space trimmed
    /// from each side if both are spaces and something else is between. The tree trims before
    /// turning line endings into spaces, so with a line ending inside, the raw code is rebuilt
    /// first: the tree's value, with back the spaces it trimmed (read from the source).
    fn inline_code(&self, node: &Node, value: &str) -> String {
        if !value.contains(['\n', '\r']) {
            return value.to_owned();
        }
        let raw = match node
            .position()
            .and_then(|p| self.source.get(p.start.offset..p.end.offset))
        {
            Some(slice) => {
                let inner = slice.trim_matches('`');
                if trims(inner, |b| b == b' ') {
                    format!(" {value} ")
                } else {
                    value.to_owned()
                }
            }
            None => value.to_owned(),
        };
        let spaced = raw.replace("\r\n", " ").replace(['\r', '\n'], " ");
        if trims(&spaced, |b| b == b' ') {
            spaced[1..spaced.len() - 1].to_owned()
        } else {
            spaced
        }
    }

    fn wrap(&mut self, tag: &str, children: &[Node]) {
        self.push(&format!("<{tag}>"));
        self.inlines(children);
        self.push(&format!("</{tag}>"));
    }

    fn text(&mut self, value: &str) {
        if self.plain() {
            return self.text_encoded(value);
        }
        for segment in split_text(value) {
            match segment {
                Segment::Text(s) => self.text_encoded(s),
                Segment::Link(link) => self.wikilink(&link),
            }
        }
    }

    fn wikilink(&mut self, link: &WikilinkData) {
        let target = (self.href)(&link.slug);
        match target {
            // Inside a link's text a second link can't be made: the text stays, marked.
            Some(_) if self.in_link > 0 => {
                self.push("<span class=\"wikilink\">");
                self.text_encoded(&link.display_text);
                self.push("</span>");
            }
            Some(mut href) => {
                if let Some(heading) = &link.heading {
                    href.push('#');
                    href.push_str(&heading_id(heading));
                }
                self.push("<a class=\"wikilink\" href=\"");
                self.text_encoded(&href);
                self.push("\">");
                self.text_encoded(&link.display_text);
                self.push("</a>");
            }
            None => {
                self.push("<span class=\"wikilink wikilink-broken\">");
                self.text_encoded(&link.display_text);
                self.push("</span>");
            }
        }
    }

    fn raw_html(&mut self, value: &str) {
        let html = encode(value, !self.options.allow_html);
        self.push(&html);
    }

    fn definition(&self, identifier: &str) -> (String, Option<String>) {
        self.definitions
            .get(identifier)
            .cloned()
            .unwrap_or_default()
    }

    fn link(&mut self, url: &str, title: Option<&str>, children: &[Node]) {
        self.push("<a href=\"");
        let href = sanitize_with_protocols(url, &SAFE_HREF);
        self.push(&href);
        self.push("\"");
        if let Some(title) = title {
            self.push(" title=\"");
            self.text_encoded(title);
            self.push("\"");
        }
        if !self.plain() && is_other_site(&href) {
            self.push(" rel=\"noopener noreferrer\"");
        }
        self.push(">");
        self.in_link += 1;
        self.inlines(children);
        self.in_link -= 1;
        self.push("</a>");
    }

    fn image(&mut self, url: &str, alt: &str, title: Option<&str>) {
        self.push("<img src=\"");
        self.push(&sanitize_with_protocols(url, &SAFE_SRC));
        self.push("\" alt=\"");
        self.text_encoded(alt);
        self.push("\"");
        if let Some(title) = title {
            self.push(" title=\"");
            self.text_encoded(title);
            self.push("\"");
        }
        if !self.plain() {
            self.push(" loading=\"lazy\" decoding=\"async\"");
        }
        self.push(" />");
    }

    // ─── Footnotes ───

    fn call(&mut self, identifier: &str) {
        let index = match self.calls.iter().position(|(id, _)| id == identifier) {
            Some(i) => i,
            None => {
                self.calls.push((identifier.to_owned(), 0));
                self.calls.len() - 1
            }
        };
        self.calls[index].1 += 1;
        let count = self.calls[index].1;
        let id = markdown::sanitize(identifier);
        self.push(&format!(
            "<sup><a href=\"#user-content-fn-{id}\" id=\"user-content-fnref-{id}"
        ));
        if count > 1 {
            self.push(&format!("-{count}"));
        }
        self.push(&format!(
            "\" data-footnote-ref=\"\" aria-describedby=\"footnote-label\">{}</a></sup>",
            index + 1
        ));
    }

    fn footnote_section(&mut self) {
        self.line_ending_if_needed();
        self.push("<section data-footnotes=\"\" class=\"footnotes\"><h2 id=\"footnote-label\" class=\"sr-only\">Footnotes</h2>");
        self.line_ending();
        self.push("<ol>");
        for (identifier, count) in mem::take(&mut self.calls) {
            self.footnote_item(&identifier, count);
        }
        self.line_ending();
        self.push("</ol>");
        self.line_ending();
        self.push("</section>");
        self.line_ending();
    }

    fn footnote_item(&mut self, identifier: &str, count: usize) {
        let id = markdown::sanitize(identifier);
        self.line_ending();
        self.push(&format!("<li id=\"user-content-fn-{id}\">"));
        self.line_ending();
        let backrefs: Vec<String> = (1..=count)
            .map(|n| {
                let (suffix, sup) = if n > 1 {
                    (format!("-{n}"), format!("<sup>{n}</sup>"))
                } else {
                    (String::new(), String::new())
                };
                format!(
                    "<a href=\"#user-content-fnref-{id}{suffix}\" data-footnote-backref=\"\" aria-label=\"Back to content\" class=\"data-footnote-backref\">↩{sup}</a>"
                )
            })
            .collect();
        let backrefs = backrefs.join(" ");
        let value = self
            .footnotes
            .iter()
            .find(|(i, _)| i == identifier)
            .map(|(_, html)| html.clone())
            .unwrap_or_default();
        let body = value.trim_end_matches(['\n', '\r']);
        if let Some(before) = body.strip_suffix("</p>") {
            let after = &value[before.len()..];
            self.push(&format!("{before} {backrefs}{after}"));
        } else {
            self.push(&value);
            self.line_ending_if_needed();
            self.push(&backrefs);
        }
        self.line_ending_if_needed();
        self.push("</li>");
    }

    // ─── Definitions, read before anything is written ───

    fn collect_definitions(&mut self, node: &Node) {
        if let Node::Definition(d) = node {
            self.definitions
                .entry(d.identifier.clone())
                .or_insert_with(|| (d.url.clone(), d.title.clone()));
        }
        for child in node.children().map_or(&[][..], Vec::as_slice) {
            self.collect_definitions(child);
        }
    }
}

/// The one image in a paragraph that holds nothing else (spaces aside), if it is that.
fn sole_image(children: &[Node]) -> Option<&Node> {
    let mut found = None;
    for child in children {
        match child {
            Node::Image(_) | Node::ImageReference(_) if found.is_none() => found = Some(child),
            Node::Text(t) if t.value.trim().is_empty() => {}
            _ => return None,
        }
    }
    found
}

/// A heading's text without markup: text, inline code, a wikilink as its display text.
fn plain_text(nodes: &[Node]) -> String {
    let mut text = String::new();
    fn walk(node: &Node, text: &mut String) {
        match node {
            Node::Text(t) => {
                for segment in split_text(&t.value) {
                    match segment {
                        Segment::Text(s) => text.push_str(s),
                        Segment::Link(link) => text.push_str(&link.display_text),
                    }
                }
            }
            Node::InlineCode(c) => text.push_str(&c.value),
            Node::Break(_) => text.push(' '),
            Node::Html(_) | Node::Image(_) | Node::ImageReference(_) => {}
            Node::FootnoteReference(_) => {}
            other => {
                for child in other.children().map_or(&[][..], Vec::as_slice) {
                    walk(child, text);
                }
            }
        }
    }
    for node in nodes {
        walk(node, &mut text);
    }
    text.trim().to_owned()
}

/// The library's rule for trimming code: more than two bytes, a space at each end, and something
/// that is not a space between them.
fn trims(value: &str, is_space: impl Fn(u8) -> bool) -> bool {
    let bytes = value.as_bytes();
    bytes.len() > 2
        && bytes[0] == b' '
        && bytes[bytes.len() - 1] == b' '
        && !bytes[1..bytes.len() - 1].iter().all(|&b| is_space(b))
}

fn end_offset(node: &Node) -> Option<usize> {
    node.position().map(|p| p.end.offset)
}

/// The first line ending in `value`, or `\n` if it has none.
fn first_line_ending(value: &str) -> &'static str {
    match value.find(['\n', '\r']) {
        Some(i) if value[i..].starts_with("\r\n") => "\r\n",
        Some(i) if value.as_bytes()[i] == b'\r' => "\r",
        _ => "\n",
    }
}

/// `&`, `"`, `<` and `>` as entities (when `html` is true), and NUL as U+FFFD, as the `markdown`
/// crate encodes.
fn encode(value: &str, html: bool) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\0' => out.push('\u{FFFD}'),
            '&' if html => out.push_str("&amp;"),
            '"' if html => out.push_str("&quot;"),
            '<' if html => out.push_str("&lt;"),
            '>' if html => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// An address made safe as the `markdown` crate makes it: percent-encoded and escaped, and empty
/// if it has a scheme not in `protocols` (`javascript:`, `data:` …).
fn sanitize_with_protocols(url: &str, protocols: &[&str]) -> String {
    let value = markdown::sanitize(url);
    let end = value.find(['?', '#', '/']);
    let colon = value.find(':').filter(|&c| end.is_none_or(|e| c < e));
    match colon {
        Some(colon) if !protocols.contains(&value[..colon].to_lowercase().as_str()) => {
            String::new()
        }
        _ => value,
    }
}

/// A link to another site: an absolute `http`/`https` address, or one that starts with `//`.
fn is_other_site(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("//")
}
