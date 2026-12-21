// Mirrors the Rust types in src-tauri/core/src/compare.rs.
export interface Report {
  verdict: string;
  name: string;
  slots: string[];
  lines: { text: string; kind: string }[];
  text: string;
}

/** Creates an element. Text is never parsed as HTML: it comes from the clipboard. */
export function el(tag: string, className = "", text = ""): HTMLElement {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = text;
  return node;
}

export function reportCard(report: Report): HTMLElement {
  const card = el("article", `card ${report.verdict}`);
  card.append(
    el("strong", "verdict", report.verdict.replaceAll("-", " ")),
    el("div", "name", report.name),
    ...report.lines.map((line) => el("div", line.kind, line.text)),
  );
  return card;
}
