import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Markdown } from "./Markdown";

const html = (text: string) => render(<Markdown text={text} />).container.querySelector(".md")?.innerHTML;

describe("Markdown", () => {
  it("renders what models write", () => {
    expect(html("Mana **reja**:\n\n1. **09:00** — *ish*\n2. `ls`\n   - ichki")).toBe(
      "<p>Mana <strong>reja</strong>:</p><ol start=\"1\"><li><strong>09:00</strong> — <em>ish</em></li>" +
        "<li><code>ls</code><ul><li>ichki</li></ul></li></ol>",
    );
    expect(html("| A | B |\n|---|:-:|\n| 1 | 2 |")).toContain("<td>2</td>");
    expect(html("## Sarlavha")).toContain('role="heading"');
    expect(html("> iqtibos")).toBe("<blockquote><p>iqtibos</p></blockquote>");
    expect(html("bir\nikki")).toBe("<p>bir<br>ikki</p>");
  });

  it("keeps an unfinished code block readable while streaming", () => {
    expect(html("```js\nlet a = '**x**';")).toBe("<pre tabindex=\"0\"><code>let a = '**x**';</code></pre>");
  });

  it("leaves plain signs alone", () => {
    expect(html("2 * 3 * 4 va snake_case_nom")).toBe("<p>2 * 3 * 4 va snake_case_nom</p>");
    expect(html("**")).toBe("<p>**</p>");
  });

  it("stays fast and whole on hostile text", () => {
    const n = 20_000;
    const start = performance.now();
    for (const text of [">".repeat(n), "**a ".repeat(n), "`a".repeat(n), "[a](".repeat(n), `# ${" ".repeat(n)}x`, `|${"-".repeat(n)}`, "*a ".repeat(n)]) {
      expect(html(text)).toBeTruthy();
    }
    expect(performance.now() - start).toBeLessThan(3000);
  });

  it("never makes HTML or a link", () => {
    const out = html('<img src=x onerror=alert(1)> [bosing](javascript:alert(1)) ![r](https://x.uz/a.png)');
    expect(out).not.toMatch(/<(img|a)\b/);
    expect(out).toContain("bosing (javascript:alert(1)");
    expect(out).toContain("r (https://x.uz/a.png)");
  });
});
