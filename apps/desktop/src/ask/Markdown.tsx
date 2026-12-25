import { Fragment, memo, type ReactNode } from "react";

/**
 * The Markdown that models write, as React elements: paragraphs, headings, lists, quotes, tables,
 * code, bold and italic. Never HTML, and links are not clickable: the text is shown with its
 * address, so a reply cannot send the owner to a page they did not see.
 */
export const Markdown = memo(function Markdown({ text }: { text: string }) {
  return <div className="md">{blocks(text.replaceAll("\r\n", "\n").split("\n"), 0)}</div>;
});

/** Quotes and lists inside each other beyond this are shown as written. */
const MAX_DEPTH = 8;
const FENCE = /^\s*(```|~~~)/;
const HEADING = /^\s{0,3}(#{1,6})\s+(\S.*)$/;
const ITEM = /^(\s*)(?:([-*+•])|(\d{1,3})[.)])\s+(.*)$/;
const QUOTE = /^\s*>\s?(.*)$/;
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/;
const TABLE_LINE = /^\s*\|.*\|\s*$/;
const TABLE_RULE = /^\s*\|(\s*:?-+:?\s*\|)+\s*$/;

const isTable = (lines: readonly string[], i: number) => TABLE_LINE.test(lines[i] ?? "") && TABLE_RULE.test(lines[i + 1] ?? "");
const startsBlock = (lines: readonly string[], i: number) => {
  const l = lines[i] ?? "";
  return FENCE.test(l) || HEADING.test(l) || ITEM.test(l) || QUOTE.test(l) || RULE.test(l) || isTable(lines, i);
};
const cells = (line: string) => line.trim().slice(1, -1).split("|").map((c) => c.trim());

function blocks(lines: readonly string[], depth: number): ReactNode[] {
  if (depth > MAX_DEPTH) return [<p key={0}>{lines.join("\n")}</p>];
  const out: ReactNode[] = [];
  let i = 0;
  const takeWhile = (more: (line: string) => boolean): string[] => {
    const from = i;
    while (i < lines.length && more(lines[i] ?? "")) i++;
    return lines.slice(from, i);
  };
  while (i < lines.length) {
    const line = lines[i] ?? "";
    const key = i;
    const fence = FENCE.exec(line)?.[1];
    const heading = HEADING.exec(line);
    if (line.trim() === "") {
      i++;
    } else if (fence) {
      i++;
      const code = takeWhile((l) => !l.trim().startsWith(fence));
      i++; // the closing fence; still missing while the reply is streaming
      out.push(<pre key={key} tabIndex={0}><code>{code.join("\n")}</code></pre>);
    } else if (heading) {
      i++;
      out.push(<p key={key} className="md__h" role="heading" aria-level={Math.min((heading[1]?.length ?? 1) + 2, 6)}>{inline((heading[2] ?? "").trimEnd())}</p>);
    } else if (RULE.test(line)) {
      i++;
      out.push(<hr key={key} />);
    } else if (isTable(lines, i)) {
      const [head = "", , ...rows] = takeWhile((l) => TABLE_LINE.test(l));
      out.push(
        <div key={key} className="md__table" tabIndex={0}>
          <table>
            <thead><tr>{cells(head).map((c, n) => <th key={n} scope="col">{inline(c)}</th>)}</tr></thead>
            <tbody>{rows.map((r, n) => <tr key={n}>{cells(r).map((c, m) => <td key={m}>{inline(c)}</td>)}</tr>)}</tbody>
          </table>
        </div>,
      );
    } else if (QUOTE.test(line)) {
      out.push(<blockquote key={key}>{blocks(takeWhile((l) => QUOTE.test(l)).map((l) => QUOTE.exec(l)?.[1] ?? ""), depth + 1)}</blockquote>);
    } else if (ITEM.test(line)) {
      out.push(<Fragment key={key}>{list(takeWhile((l) => ITEM.test(l) || /^\s{2,}\S/.test(l)), depth)}</Fragment>);
    } else {
      const from = i++;
      while (i < lines.length && (lines[i] ?? "").trim() !== "" && !startsBlock(lines, i)) i++;
      out.push(<p key={key}>{withBreaks(lines.slice(from, i))}</p>);
    }
  }
  return out;
}

/** One list; deeper-indented lines belong to the item above them. */
function list(lines: readonly string[], depth: number): ReactNode {
  const first = ITEM.exec(lines[0] ?? "");
  const indent = first?.[1]?.length ?? 0;
  const items: { head: string; rest: string[] }[] = [];
  for (const line of lines) {
    const m = ITEM.exec(line);
    if (m && (m[1]?.length ?? 0) <= indent) items.push({ head: m[4] ?? "", rest: [] });
    else items.at(-1)?.rest.push(line);
  }
  const children = items.map((item, n) => (
    <li key={n}>
      {inline(item.head)}
      {item.rest.length > 0 && blocks(item.rest, depth + 1)}
    </li>
  ));
  return first?.[3] ? <ol start={Number(first[3])}>{children}</ol> : <ul>{children}</ul>;
}

const withBreaks = (lines: readonly string[]) =>
  lines.map((l, n) => (
    <Fragment key={n}>
      {n > 0 && <br />}
      {inline(l.trim())}
    </Fragment>
  ));

/** The length limits keep unclosed marks from making the search slow. */
const INLINE =
  /(`+)(.{1,2000}?)\1|\*\*(?=\S)(.{1,2000}?)(?<=\S)\*\*|__(?=\S)(.{1,2000}?)(?<=\S)__|(?<![\w*])\*(?=[^\s*])(.{1,2000}?)(?<=[^\s*])\*(?![\w*])|!?\[([^\][]{1,500})\]\(([^\s)]{1,2000})\)/g;

function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    if (m.index > last) out.push(text.slice(last, m.index));
    last = m.index + m[0].length;
    const strong = m[3] ?? m[4];
    if (m[2] !== undefined) out.push(<code key={m.index}>{m[2]}</code>);
    else if (strong !== undefined) out.push(<strong key={m.index}>{inline(strong)}</strong>);
    else if (m[5] !== undefined) out.push(<em key={m.index}>{inline(m[5])}</em>);
    else out.push(m[6] === m[7] ? (m[7] ?? "") : `${m[6]} (${m[7]})`);
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}
