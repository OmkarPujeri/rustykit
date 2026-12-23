// Lightweight mode lookup so ToolWorkspace can decide whether a live studio
// applies without statically pulling in the (lazily loaded) studio components.
export const COLOR_STUDIO_MODES = new Set([
  "contrast-checker",
  "color-tools",
  "palette-generator",
]);

export const CSS_STUDIO_MODES = new Set([
  "gradient-generator",
  "css-shadow",
  "border-radius",
  "text-shadow-generator",
  "glassmorphism-generator",
  "neumorphism-generator",
  "neo-brutalism-generator",
  "css-button-generator",
  "css-blob-generator",
  "css-noise-generator",
  "font-pairing",
  "font-inspector",
]);

export const DIFF_STUDIO_MODES = new Set([
  "text-diff",
  "diff-checker",
  "markdown-diff",
  "json-diff",
]);

export const JWT_STUDIO_MODES = new Set(["jwt-decoder", "jwt-inspect"]);

export const MARKDOWN_STUDIO_MODES = new Set([
  "markdown-preview",
  "markdown-editor",
  "markdown-to-html",
  "markdown-formatter",
  "markdown-to-pdf",
]);

export const REGEX_STUDIO_MODES = new Set([
  "regex-tester",
  "regex-match-extractor",
  "regex-splitter",
]);
