#!/usr/bin/env python3
"""Write docs/MANUAL.md, the Markdown version of the manual, from docs/manual/manual.html.

Run after manual_modules.py and number_manual.py (build-manual.sh does), so the generated
tables and page numbers are in place. The PDF's page furniture (running heads, tabs, page
numbers) is dropped; page references become links to their anchors; tables split across
pages are joined; the inline diagrams are written next to the pictures as SVG files."""
import re
from html import escape
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HTML = ROOT / "docs/manual/manual.html"
OUT = ROOT / "docs/MANUAL.md"
MEDIA = ROOT / "docs/manual/media"

VOID = {"br", "img", "col", "meta", "link", "hr", "input"}
SKIP_CLASSES = {"rh", "tab", "pn", "stripe", "co", "rule", "dot", "num", "p", "kicker"}
INLINE = {"b", "strong", "i", "em", "code", "span", "small", "a", "br", "img", "kbd"}


class Node:
    def __init__(self, tag, attrs, parent=None):
        self.tag, self.attrs, self.parent, self.kids = tag, dict(attrs), parent, []

    def cls(self):
        return set((self.attrs.get("class") or "").split())

    def find(self, pred):
        for k in self.kids:
            if isinstance(k, Node):
                if pred(k):
                    yield k
                yield from k.find(pred)

    def text(self):
        return "".join(k if isinstance(k, str) else k.text() for k in self.kids)


class Tree(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = self.cur = Node("root", {})
        self.raw = []  # (start offset, svg) for svgs, kept as source

    def handle_starttag(self, tag, attrs):
        n = Node(tag, attrs, self.cur)
        self.cur.kids.append(n)
        if tag not in VOID:
            self.cur = n

    def handle_startendtag(self, tag, attrs):
        self.cur.kids.append(Node(tag, attrs, self.cur))

    def handle_endtag(self, tag):
        n = self.cur
        while n is not self.root and n.tag != tag:
            n = n.parent
        if n is not self.root:
            self.cur = n.parent

    def handle_data(self, data):
        self.cur.kids.append(data)


def media(src):
    """The image path as seen from docs/MANUAL.md."""
    if src.startswith("../../"):
        return "../" + src[6:]
    if src.startswith("../"):
        return src[3:]
    return "manual/" + src


def inline(n, table=False):
    if isinstance(n, str):
        t = re.sub(r"\s+", " ", n)
        return t.replace("|", "\\|") if table else t
    c = n.cls()
    if c & SKIP_CLASSES and n.tag != "td":
        return ""
    if n.tag == "br":
        return "<br>" if table else " "
    if n.tag == "img":
        if table:  # a thumbnail, so the table keeps its shape
            return f'<img src="{media(n.attrs["src"])}" width="240">'
        return f"![{n.attrs.get('alt', '')}]({media(n.attrs['src'])})"
    if "data-ref" in n.attrs:
        return f"[page {n.text().strip()}](#{n.attrs['data-ref']})"
    body = "".join(inline(k, table) for k in n.kids)
    if n.tag in ("b", "strong"):
        s = body.strip()
        return f"**{s}**" + (" " if body.endswith(" ") else "") if s else body
    if n.tag in ("i", "em"):
        s = body.strip()
        return f"*{s}*" if s else body
    if n.tag == "code":
        return f"`{n.text()}`"
    if "k" in c:
        return f"<kbd>{n.text()}</kbd>"
    if n.tag == "div" and table:  # stacked lines inside a cell
        body = body.strip()
        return "<br>" + (f"*{body}*" if "chain" in c and body else body)
    return body


def clean(s):
    s = re.sub(r"[ \t]+", " ", s).strip()
    s = re.sub(r"^(\s*<br>)+|(<br>\s*)+$", "", s)
    return s.replace("****", "")


def table(n):
    rows = []
    for tr in n.find(lambda x: x.tag == "tr"):
        cells = [k for k in tr.kids if isinstance(k, Node) and k.tag in ("td", "th")]
        rows.append(([clean(inline(c, True)) for c in cells], any(c.tag == "th" for c in cells)))
    if not rows:
        return []
    width = max(len(r) for r, _ in rows)
    if rows[0][1]:
        head, body = rows[0][0], rows[1:]
    else:
        head, body = [""] * width, rows
    out = ["| " + " | ".join(head + [""] * (width - len(head))) + " |", "|" + "---|" * width]
    out += ["| " + " | ".join(r + [""] * (width - len(r))) + " |" for r, _ in body]
    return [("table", out)]


svgs = []


def svg(n, src):
    i = len(svgs) + 1
    name = f"diagram-{i}.svg"
    text = src[i - 1]
    text = text.replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" font-family="Helvetica Neue, Helvetica, Arial, sans-serif" ', 1)
    text = re.sub(r'width="100%"', 'width="600"', text, count=1)
    # a light card behind it, so it reads on a dark page too
    text = re.sub(r"(<svg\b[^>]*>)", r'\1<rect width="100%" height="100%" fill="#ffffff" rx="6"/>', text, count=1)
    svgs.append((name, text))
    return [("p", [f"![]({media('media/' + name)})"])]


def blocks(n, src, depth=0):
    """Block-level Markdown for a node: a list of (kind, lines)."""
    if isinstance(n, str):
        t = n.strip()
        return [("p", [re.sub(r"\s+", " ", t)])] if t else []
    c, tag = n.cls(), n.tag
    if tag in ("style", "head", "title", "script") or c & SKIP_CLASSES:
        return []
    out = []
    if "data-chapter" in n.attrs:
        out.append(("anchor", [f'<a id="chapter-{n.attrs["data-chapter"]}"></a>']))
    if "data-anchor" in n.attrs:
        out.append(("anchor", [f'<a id="{n.attrs["data-anchor"]}"></a>']))
    if tag == "section" and "cover" in c:
        brand = next(n.find(lambda x: "doc" in x.cls())).text().split("\n")
        hero = next(n.find(lambda x: "hero" in x.cls()))
        img = next(hero.find(lambda x: x.tag == "img"))
        spec = clean(inline(next(n.find(lambda x: "spec" in x.cls())), True).replace("<br>", " · ")).strip(" ·")
        lines = [l.strip() for l in brand if l.strip()]
        return out + [("h", ["# Synthmorph " + lines[0]]), ("p", [lines[1] if len(lines) > 1 else ""]),
                      ("p", [f"![]({media(img.attrs['src'])})"]), ("p", [spec])]
    if "chap" in c:
        num = next((k.text() for k in n.find(lambda x: "num" in x.cls())), "")
        kicker = next((k.text() for k in n.find(lambda x: "kicker" in x.cls())), "")
        h1 = next(n.find(lambda x: x.tag == "h1")).text()
        title = f"{num}. {kicker}: {h1}" if num else h1
        return out + [("h", [f"## {title}"])]
    if tag == "h1":
        return out + [("h", ["## " + clean(inline(n))])]
    if tag == "h2":
        t = clean(inline(n))
        return out + ([("cont", [])] if t.endswith("(continued)") else [("h", ["### " + t])])
    if tag == "h3":
        return out + [("h", ["#### " + clean(inline(n))])]
    if "mod" in c:
        name = next(n.find(lambda x: "name" in x.cls())).text()
        where = next((k.text() for k in n.find(lambda x: "where" in x.cls())), "")
        return out + [("h", [f"### {name}" + (f" ({where})" if where and where != "Engine" else "")])]
    if tag == "ul" and "toc" in c:
        items = []
        for li in n.find(lambda x: x.tag == "li"):
            num = next(li.find(lambda x: "n" in x.cls())).text()
            d = next(li.find(lambda x: "d" in x.cls()))
            small = next(d.find(lambda x: x.tag == "small"))
            name = "".join(k for k in d.kids if isinstance(k, str)).strip()
            items.append(f"{num}. [**{name}**](#chapter-{num}): {clean(inline(small))}")
        return out + [("list", items)]
    if tag in ("ul", "ol"):
        items = []
        for i, li in enumerate([k for k in n.kids if isinstance(k, Node) and k.tag == "li"], 1):
            mark = f"{i}." if tag == "ol" or "num-list" in c else "-"
            if "num-list" in c:
                spans = [k for k in li.kids if isinstance(k, Node)]
                body = spans[-1]
                head = next(body.find(lambda x: x.tag == "strong")).text()
                rest = "".join(inline(k) for k in body.kids if not (isinstance(k, Node) and k.tag == "strong"))
                items.append(f"{mark} **{head}:** {clean(rest)}")
                continue
            txt = clean("".join(inline(k) for k in li.kids if not (isinstance(k, Node) and k.tag in ("ul", "ol"))))
            items.append(f"{'  ' * depth}{mark} {txt}")
            for sub in li.kids:
                if isinstance(sub, Node) and sub.tag in ("ul", "ol"):
                    for _, lines in blocks(sub, src, depth + 1):
                        items += lines
        return out + [("list", items)]
    if tag == "table":
        return out + table(n)
    if tag == "pre":
        return out + [("pre", ["```", n.text().rstrip("\n"), "```"])]
    if tag == "svg":
        return out + svg(n, src)
    if "note" in c:
        label = n.attrs.get("data-label", "NOTE")
        label = label if len(label) <= 4 and label not in ("MEMO", "NOTE") else label.capitalize()
        text = " ".join(clean(inline(k)) for k in n.kids if isinstance(k, Node))
        return out + [("p", [f"> **{label}:** {text}"])]
    if "feat" in c:
        items = []
        for d in (k for k in n.kids if isinstance(k, Node)):
            parts = [k for k in d.kids if isinstance(k, Node)]
            items.append(f"- **{clean(inline(parts[0]).replace('**', ''))}:** {clean(inline(parts[1]))}")
        return out + [("list", items)]
    if tag == "p" or tag == "img":
        t = clean(inline(n))
        if "cap" in c or "small" in c:
            t = f"*{t}*" if t and not t.startswith("![") else t
        return out + ([("p", [t])] if t else [])
    kids = [k for k in n.kids if not (isinstance(k, str) and not k.strip())]
    if kids and all(isinstance(k, str) or k.tag in INLINE for k in kids) and tag != "root":
        t = clean(inline(n))
        return out + ([("p", [t])] if t else [])
    for k in n.kids:
        out += blocks(k, src, depth)
    return out


def join(bs):
    """Join tables split across pages and drop the 'continued' headings."""
    merged = []
    for kind, lines in bs:
        if kind == "cont":
            continue
        if kind == "table" and merged:
            # the previous table, possibly behind anchors and page-level notes
            j = len(merged) - 1
            while j >= 0 and merged[j][0] == "anchor":
                j -= 1
            if j >= 0 and merged[j][0] == "table" and merged[j][1][0] == lines[0]:
                merged[j] = ("table", merged[j][1] + lines[2:])
                continue
        merged.append((kind, lines))
    return merged


def main():
    html = HTML.read_text()
    # data-toc/data-ref numbers are filled; svgs are kept as their source text
    src = re.findall(r"<svg\b.*?</svg>", html, flags=re.S)
    t = Tree()
    t.feed(html)
    body = next(t.root.find(lambda x: x.tag == "body"))
    bs = join(blocks(body, src))
    md = ["<!-- Generated from docs/manual/manual.html by scripts/manual_md.py: edit the HTML, not this file. -->", ""]
    for kind, lines in bs:
        md += lines
        md.append("" if kind != "anchor" else "")
    text = re.sub(r"\n{3,}", "\n\n", "\n".join(md)).rstrip() + "\n"
    text = re.sub(r"\bpages? \[page ", "[page ", text)
    OUT.write_text(text)
    for name, s in svgs:
        (MEDIA / name).write_text(s + "\n")
    print(f"wrote docs/MANUAL.md ({len(text.splitlines())} lines, {len(svgs)} diagrams)")


if __name__ == "__main__":
    main()
