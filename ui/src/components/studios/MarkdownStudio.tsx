import { useMemo, type ReactNode } from "react";
import { Badge, Panel, PanelHeader } from "../ui";

export const MARKDOWN_STUDIO_MODES = new Set([
  "markdown-preview",
  "markdown-editor",
  "markdown-to-html",
  "markdown-formatter",
  "markdown-to-pdf",
]);

function renderInline(line: string, keyPrefix: string): ReactNode[] {
  const re = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*|\[([^\]]+)\]\((https?:\/\/[^)]+)\))/g;
  const out: ReactNode[] = [];
  let last = 0;
  let m: RegExpExecArray | null;
  let idx = 0;
  while ((m = re.exec(line)) !== null) {
    if (m.index > last) out.push(line.slice(last, m.index));
    const tok = m[0];
    const k = `${keyPrefix}-${idx++}`;
    if (tok.startsWith("`")) out.push(<code key={k}>{tok.slice(1, -1)}</code>);
    else if (tok.startsWith("**")) out.push(<strong key={k}>{tok.slice(2, -2)}</strong>);
    else if (tok.startsWith("*")) out.push(<em key={k}>{tok.slice(1, -1)}</em>);
    else if (tok.startsWith("[") && m[2] && m[3]) {
      out.push(
        <a key={k} href={m[3]} target="_blank" rel="noreferrer noopener">
          {m[2]}
        </a>
      );
    }
    last = re.lastIndex;
  }
  if (last < line.length) out.push(line.slice(last));
  return out;
}

function parseMarkdown(src: string): ReactNode[] {
  const lines = src.split(/\r?\n/);
  const blocks: ReactNode[] = [];
  let i = 0;
  let key = 0;

  while (i < lines.length) {
    const line = lines[i];

    if (line.trim().startsWith("```")) {
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      i++;
      blocks.push(
        <pre key={`b-${key++}`}>
          <code>{codeLines.join("\n")}</code>
        </pre>
      );
      continue;
    }

    if (/^---+$/.test(line.trim()) || /^\*\*\*+$/.test(line.trim())) {
      blocks.push(<hr key={`b-${key++}`} />);
      i++;
      continue;
    }

    const heading = line.match(/^(#{1,3})\s+(.*)$/);
    if (heading) {
      const level = heading[1].length;
      const content = renderInline(heading[2], `h-${key}`);
      if (level === 1) blocks.push(<h1 key={`b-${key++}`}>{content}</h1>);
      else if (level === 2) blocks.push(<h2 key={`b-${key++}`}>{content}</h2>);
      else blocks.push(<h3 key={`b-${key++}`}>{content}</h3>);
      i++;
      continue;
    }

    if (line.trim().startsWith("> ")) {
      const quoteLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith("> ")) {
        quoteLines.push(lines[i].trim().slice(2));
        i++;
      }
      blocks.push(
        <blockquote key={`b-${key++}`}>
          {renderInline(quoteLines.join(" "), `q-${key}`)}
        </blockquote>
      );
      continue;
    }

    if (/^[-*+]\s+/.test(line.trim())) {
      const items: ReactNode[] = [];
      while (i < lines.length && /^[-*+]\s+/.test(lines[i].trim())) {
        items.push(<li key={i}>{renderInline(lines[i].trim().replace(/^[-*+]\s+/, ""), `li-${i}`)}</li>);
        i++;
      }
      blocks.push(<ul key={`b-${key++}`}>{items}</ul>);
      continue;
    }

    if (/^\d+\.\s+/.test(line.trim())) {
      const items: ReactNode[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(<li key={i}>{renderInline(lines[i].trim().replace(/^\d+\.\s+/, ""), `ol-${i}`)}</li>);
        i++;
      }
      blocks.push(<ol key={`b-${key++}`}>{items}</ol>);
      continue;
    }

    if (line.trim() === "") {
      i++;
      continue;
    }

    const paraLines: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() !== "" &&
      !lines[i].trim().startsWith("#") &&
      !lines[i].trim().startsWith("```") &&
      !lines[i].trim().startsWith("> ") &&
      !/^[-*+]\s+/.test(lines[i].trim()) &&
      !/^\d+\.\s+/.test(lines[i].trim())
    ) {
      paraLines.push(lines[i]);
      i++;
    }
    blocks.push(
      <p key={`b-${key++}`}>{renderInline(paraLines.join(" "), `p-${key}`)}</p>
    );
  }
  return blocks;
}

export function MarkdownStudio({ markdown }: { markdown: string }) {
  const words = useMemo(
    () => (markdown.trim() ? markdown.trim().split(/\s+/).length : 0),
    [markdown]
  );
  const rendered = useMemo(() => parseMarkdown(markdown), [markdown]);

  return (
    <Panel className="overflow-hidden">
      <PanelHeader
        title="Rendered preview"
        subtitle="Safe, live Markdown"
        actions={<Badge>{words} words</Badge>}
      />
      <div className="rk-md max-h-[480px] overflow-y-auto p-5">
        {markdown.trim() ? (
          rendered
        ) : (
          <div className="flex h-48 items-center justify-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            Start typing Markdown on the left to preview headings, lists, links, and code blocks live.
          </div>
        )}
      </div>
    </Panel>
  );
}
