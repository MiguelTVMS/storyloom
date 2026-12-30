import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

describe("model search result cards", () => {
  const css = read("styles.css");
  const rule = (selector) => {
    const start = css.indexOf(`\n${selector} {`);
    assert.ok(start >= 0, selector);
    return css.slice(start, css.indexOf("}", start));
  };

  test("stack the title over the counts on every card", () => {
    assert.match(read("search-view.js"), /top\.append\(element\("span", \{ textContent: stats \}\)\);\n\s*button\.append\(top, element\("p"/);
    assert.match(rule(".search-hit-top"), /display: grid;\s*grid-template-columns: minmax\(0, 1fr\);/);
  });

  test("show the whole summary without clipping it", () => {
    const text = rule(".search-hit-top strong, .search-hit-top span, .search-hit p");
    assert.match(text, /white-space: normal;/);
    assert.doesNotMatch(css, /\.search-hit[^{]*\{[^}]*text-overflow: ellipsis/);
  });
});
