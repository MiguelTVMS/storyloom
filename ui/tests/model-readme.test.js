import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { stringsFor } from "../i18n.js";
import { createReadmeView, readmeUrl, renderReadme } from "../model-readme.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const render = (source) => renderReadme(source, "org/model");

describe("model README", () => {
  test("hides front matter and renders headings and paragraphs", () => {
    const html = render("---\nlicense: mit\n---\n# Qwen\n\nOne line\nwraps on.  \nNext\n\nSecond.\n\n## Usage ##\n## Usage\nTitle\n===\n\nSub\n---\n\n---");
    assert.doesNotMatch(html, /license/);
    assert.match(html, /<h1 data-readme-anchor="qwen">Qwen<\/h1>/);
    assert.match(html, /<p>One line\nwraps on\.<br>\nNext<\/p>\n<p>Second\.<\/p>/);
    assert.match(html, /<h2 data-readme-anchor="usage">Usage<\/h2>/);
    assert.match(html, /data-readme-anchor="usage-1"/);
    assert.match(html, /<h1 data-readme-anchor="title">Title<\/h1>/);
    assert.match(html, /<h2 data-readme-anchor="sub">Sub<\/h2>/);
    assert.match(html, /<hr>$/);
    assert.equal(render("---\ntext"), "<hr>\n<p>text</p>");
    assert.equal(render(null), "");
  });

  test("renders nested ordered and bulleted lists", () => {
    const html = render([
      "- Model",
      "    - 35B total",
      "        - 3B active",
      "    - text",
      "lazy continuation",
      "- **Vision**",
      "",
      "3. Third",
      "",
      "    ```json",
      "    {}",
      "    ```",
      "4. Fourth",
      "* other",
    ].join("\n"));
    assert.match(html, /<ul>\s*<li>Model\n<ul><li>35B total\n<ul><li>3B active<\/li><\/ul><\/li><li>text\nlazy continuation<\/li><\/ul><\/li><li><strong>Vision<\/strong><\/li><\/ul>/);
    assert.match(html, /<ol start="3"><li><p>Third<\/p>\n<pre><code>\{\}<\/code><\/pre><\/li><li><p>Fourth<\/p><\/li><\/ol>/);
    assert.match(render("- a\n\n- b"), /<li><p>a<\/p><\/li><li><p>b<\/p><\/li>/);
    assert.match(render("-\n  inside"), /<li>inside<\/li>/);
  });

  test("renders tables with alignment", () => {
    const html = render("| Model | Size | Note | X |\n| :--- | :---: | ---: | --- |\n| **Q4** | 4 \\| 5 GB | `a` |\n| Q8 | 8 | b | c |\n\nAfter");
    assert.match(html, /<div class="readme-table"><table><thead><tr><th data-align="left">Model<\/th><th data-align="center">Size<\/th><th data-align="right">Note<\/th><th>X<\/th>/);
    assert.match(html, /<td data-align="center">4 \| 5 GB<\/td><td data-align="right"><code>a<\/code><\/td><td><\/td>/);
    assert.match(html, /<\/tbody><\/table><\/div>\n<p>After<\/p>/);
    assert.match(render("a | b\n| --- |"), /^<p>/);
  });

  test("keeps fenced and inline code literal", () => {
    const html = render("```python\nif a < b:\n  print('<script>')\n```\n~~~\n[x]: y\n~~~\n\n    indented\n\nUse `<think>` and `` ` `` and a \\*star\\*.");
    assert.match(html, /<pre><code>if a &lt; b:\n {2}print\('&lt;script&gt;'\)<\/code><\/pre>/);
    assert.match(html, /<pre><code>\[x\]: y<\/code><\/pre>/);
    assert.match(html, /<pre><code>indented<\/code><\/pre>/);
    assert.match(html, /<code>&lt;think&gt;<\/code> and <code>`<\/code> and a \*star\*\./);
    assert.match(render("lone ` tick\n\n```open\nbody"), /lone ` tick<\/p>\n<pre><code>body/);
  });

  test("renders emphasis, quotes, links, and images", () => {
    const html = render([
      "***both*** **bold** __also__ *one* _two_ ~~gone~~ snake_case_name &amp; &nbsp; back\\",
      "slash",
      "",
      "[Guide](https://docs.example.com/a_(b) \"Doc\") [local](./README2.md) [web](<http://example.org/x y>)",
      "<https://auto.example.com> and https://bare.example.com/path.",
      "",
      "![chart](assets/chart.png \"Chart\") [![badge](https://img.example.com/b.svg)](https://example.com)",
      "[ref][r] [r][] [r] [missing]",
      "",
      "[r]: https://ref.example.com \"Ref\"",
      "[r]: https://other.example.com",
      "",
      "> quoted",
      "lazy",
      "",
      "> [!Tip]",
      "> Use care",
    ].join("\n"));
    assert.match(html, /<strong><em>both<\/em><\/strong> <strong>bold<\/strong> <strong>also<\/strong> <em>one<\/em> <em>two<\/em> <del>gone<\/del> snake_case_name &amp; &nbsp; back<br>\nslash/);
    assert.match(html, /href="https:\/\/docs.example.com\/a_\(b\)"/);
    assert.match(html, /href="https:\/\/huggingface.co\/org\/model\/blob\/main\/README2.md"/);
    assert.match(html, /href="http:\/\/example.org\/x%20y"/);
    assert.match(html, />https:\/\/auto.example.com<\/a> and <a href="https:\/\/bare.example.com\/path"/);
    assert.match(html, /<img src="https:\/\/huggingface.co\/org\/model\/resolve\/main\/assets\/chart.png" alt="chart" title="Chart" loading="lazy"/);
    assert.match(html, /<a href="https:\/\/example.com\/"[^>]*><img src="https:\/\/img.example.com\/b.svg"/);
    assert.equal(html.match(/https:\/\/ref.example.com\/" title/g).length, 3);
    assert.match(html, /\[missing\]/);
    assert.match(html, /<blockquote><p>quoted\nlazy<\/p><\/blockquote>/);
    assert.match(html, /<blockquote data-alert="tip"><p><strong>Tip<\/strong><\/p><p>Use care<\/p><\/blockquote>/);
  });

  test("accepts only safe addresses", () => {
    assert.equal(readmeUrl("//cdn.example.com/a.png", "o/m", true), "https://cdn.example.com/a.png");
    assert.equal(readmeUrl("/docs", "o/m"), "https://huggingface.co/docs");
    assert.equal(readmeUrl("https://huggingface.co/o/m/blob/main/a.png", "o/m", true), "https://huggingface.co/o/m/resolve/main/a.png");
    for (const bad of ["javascript:alert(1)", "JaVaScRiPt:alert(1)", "java&#09;script:alert(1)", "&#106;avascript&colon;x", "data:text/html,x", "file:///etc/passwd", "https://user@example.com", "https://[bad", "", "storyloom://models"]) {
      assert.equal(readmeUrl(bad, "o/m"), "", bad);
      assert.equal(readmeUrl(bad, "o/m", true), "", bad);
    }
    for (const bad of ["http://example.com/a.png", "https://localhost/a.png", "https://127.0.0.1/a.png", "https://[::1]/a.png", "https://printer.local/a.png"]) {
      assert.equal(readmeUrl(bad, "o/m", true), "", bad);
    }
    assert.equal(render("[x](javascript:alert(1)) ![alt](data:image/png;base64,AA)"), "<p>x alt</p>");
    assert.match(render("[go](#Usage%20now) [bad](#%E0%A4%A)"), /data-readme-jump="usage-now">go<\/a> <a href="#" data-readme-jump="/);
    assert.match(render("(see https://example.com/x)"), /href="https:\/\/example.com\/x"/);
  });

  test("rebuilds safe HTML that model cards use", () => {
    const html = render([
      '<div style="color:red" onclick="x()">',
      '<p align="center"><a href="https://example.com" target="_blank"><img src="logo.png" width="120px" onerror="x()"></a></p>',
      "<h2>Inside</h2>",
      '<table><tr><th colspan="2">Head</th><tr><td rowspan=2>A<td>B</td></table>',
      "<center>mid</center><hr><font>font</font><a name=x>named</a>",
      "<pre>a &lt; <b>b</b></pre>",
      "</div>",
      "",
      '<picture><source media="(prefers-color-scheme: dark)" srcset="dark.png 1x"><source media="(prefers-color-scheme: light)" srcset="light.png"><img src="light.png" alt="logo"></picture>',
      "",
      "Text <b>with *style*</b><br><img src='i.png'> <span>unclosed",
      "",
      '<a href="https://example.com">',
      '<img src="https://example.com/i.png">',
      "</a>",
      "",
      "<details open>",
      "<summary>More</summary>",
      "",
      "- item",
      "",
      "</details>",
      "",
      "<section>",
      "",
      "plain <del>x</del></i>",
      "",
      "</section>",
      "",
      "<p>unclosed paragraph",
    ].join("\n"));
    assert.match(html, /^<div>\n<p data-align="center"><a href="https:\/\/example.com\/"[^>]*><img src="https:\/\/huggingface.co\/org\/model\/resolve\/main\/logo.png" alt="" width="120" loading/);
    assert.match(html, /<h2 data-readme-anchor="inside">Inside<\/h2>/);
    assert.match(html, /<th colspan="2">Head<\/th>/);
    assert.match(html, /<td rowspan="2">A<\/td><td>B<\/td>/);
    assert.match(html, /<div data-align="center">mid<\/div><hr>fontnamed/);
    assert.match(html, /<pre><code>a &lt; b<\/code><\/pre>/);
    assert.match(html, /light.png" alt="logo" class="readme-light"[^>]*><img src="[^"]*dark.png" alt="logo" class="readme-dark"/);
    assert.match(html, /Text <b>with <em>style<\/em><\/b><br><img src="[^"]*\/i.png"[^>]*> <span>unclosed<\/span>/);
    assert.match(html, /<p><a href="https:\/\/example.com\/"[^>]*>\s*<img src="https:\/\/example.com\/i.png"/);
    assert.match(html, /<details open>[^]*<summary>More<\/summary>[^]*<li>item<\/li>/);
    assert.match(html, /<p>plain <del>x<\/del><\/p>/);
    assert.match(html, /<p>unclosed paragraph<\/p>$/);
  });

  test("strips scripts and unsafe HTML", () => {
    const html = render([
      "<!-- hidden",
      "comment -->",
      "<script>alert(1)",
      "</script>",
      "<style>body{}</style>",
      "",
      '<div><!DOCTYPE html><iframe src="https://evil.example"></iframe><form action="/x"><input value="y"><button>b</button></form><a href="javascript:alert(2)">bad</a><svg onload="x()"><circle/></svg></div>',
      "",
      'Inline <script>alert(3)</script><iframe src=x></iframe><a href="javascript:alert(4)" onmouseover="x()">link</a><font>f</font> <!-- c --> <think>kept</think> 1 < 2',
      "",
      "<iframe src=x></iframe>",
    ].join("\n"));
    assert.doesNotMatch(html, /hidden|alert|body\{|script|iframe|svg|<form|<input|<button|javascript|onmouseover|onload|evil/i);
    assert.match(html, /<div>bbad<\/div>/);
    assert.match(html, /Inline linkf  &lt;think&gt;kept&lt;\/think&gt; 1 &lt; 2/);
    assert.equal(render("<script>alert(5)\n\nrest"), "");
    assert.equal(render("<!-- never closed"), "");
    assert.equal(render("a <script>b"), "<p>a </p>");
    assert.equal(render("<div><think></think> [open</div>\n\n[`a]` open [x"), "<div>&lt;think&gt;&lt;/think&gt; [open</div>\n<p>[<code>a]</code> open [x</p>");
  });

  test("limits very deep nesting", () => {
    assert.match(render(`${"> ".repeat(20)}deep`), /deep/);
    assert.match(render(`${"[".repeat(16)}x${"](https://e.com)".repeat(16)}`), /x/);
  });
});

function fakeContainer() {
  const listeners = {};
  const nodes = [];
  const container = {
    innerHTML: "",
    listeners,
    nodes,
    addEventListener(name, fn) { listeners[name] = fn; },
    querySelectorAll() { return nodes; },
  };
  return container;
}

function node(attributes, extra = {}) {
  return { getAttribute: (name) => attributes[name] ?? null, ...extra };
}

describe("README view", () => {
  const en = stringsFor("en-US", "en-US");
  const pt = stringsFor("pt-BR", "en-US");

  test("shows the README or a short message in both languages", () => {
    const box = fakeContainer();
    const view = createReadmeView(box, { openLink() {} });
    view.show({ repo: "o/m", readme: "# Title\n\n> [!Note]\n> body" }, pt);
    assert.match(box.innerHTML, /<h1 data-readme-anchor="title">Title<\/h1>/);
    assert.match(box.innerHTML, /<strong>Nota<\/strong>/);
    view.show({ repo: "o/m", readme: "", readme_failed: true }, en);
    assert.equal(box.innerHTML, `<p class="note">${en.searchReadmeFailed}</p>`);
    view.show({ repo: "o/m", readme: "", readme_failed: true }, pt);
    assert.match(box.innerHTML, /Não foi possível carregar o README/);
    view.show({ repo: "o/m", readme: "---\nlicense: mit\n---\n" }, en);
    assert.equal(box.innerHTML, `<p class="note">${en.searchReadmeEmpty}</p>`);
  });

  test("opens web links outside the app and jumps to sections", () => {
    const box = fakeContainer();
    const opened = [];
    createReadmeView(box, { openLink: (url) => opened.push(url) });
    const click = (anchor, name = "click") => {
      let prevented = false;
      box.listeners[name]({ target: { closest: () => anchor }, preventDefault: () => { prevented = true; } });
      return prevented;
    };
    assert.equal(click(null), false);
    assert.equal(click(node({ href: "https://example.com/" })), true);
    assert.equal(click(node({ href: "https://example.org/" }), "auxclick"), true);
    assert.deepEqual(opened, ["https://example.com/", "https://example.org/"]);
    const details = { tagName: "DETAILS", open: false, parentElement: box };
    let scrolled = false;
    box.nodes.push(node({ "data-readme-anchor": "usage" }, { parentElement: details, scrollIntoView: () => { scrolled = true; } }));
    click(node({ href: "#", "data-readme-jump": "missing" }));
    assert.equal(scrolled, false);
    click(node({ href: "#", "data-readme-jump": "usage" }));
    assert.equal(scrolled, true);
    assert.equal(details.open, true);
    const classes = [];
    box.listeners.error({ target: { tagName: "IMG", classList: { add: (name) => classes.push(name) } } });
    box.listeners.error({ target: { tagName: "DIV" } });
    assert.deepEqual(classes, ["readme-broken"]);
  });

  test("is wired into Model Search and Help", async () => {
    assert.match(read("index.html"), /<article id="search-readme" class="search-readme"/);
    assert.match(read("index.html"), /data-help-topic="search" data-help-section="readme"/);
    assert.match(read("app.js"), /readmeView\.show\(detail, copy\)/);
    assert.match(read("app.js"), /"open_readme_link"/);
    assert.match(read("help/en-US/search.md"), /\{#readme\}/);
    assert.match(read("help/pt-BR/search.md"), /\{#readme\}/);
    assert.equal(await createPreviewBackend().invoke("open_readme_link", { url: "https://example.com/" }), "https://example.com/");
  });
});
