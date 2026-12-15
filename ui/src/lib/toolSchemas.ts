import type { ToolDefinition } from "../types/rustykit";

export type FieldType = "text" | "number" | "select" | "checkbox" | "password";

export interface ParamField {
  key: string;
  label: string;
  type: FieldType;
  placeholder?: string;
  options?: { value: string; label: string }[];
  defaultValue?: string | number | boolean;
  helper?: string;
}

export interface ToolUiSpec {
  inputMode: "file" | "multi-file" | "text" | "none";
  fileFilters?: { name: string; extensions: string[] }[];
  textParamKey?: string;
  textLabel?: string;
  textPlaceholder?: string;
  actionLabel: string;
  fields: ParamField[];
  defaultParams?: Record<string, unknown>;
}

const PDF_FILTER = [{ name: "PDF Documents", extensions: ["pdf"] }];
const IMAGE_FILTER = [
  { name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "avif", "svg", "tiff"] },
];
const AUDIO_FILTER = [{ name: "Audio Files", extensions: ["wav", "mp3", "ogg", "flac", "m4a", "aac"] }];
const VIDEO_FILTER = [{ name: "Video Files", extensions: ["mp4", "mov", "mkv", "webm", "avi"] }];
const ZIP_FILTER = [{ name: "ZIP Archives", extensions: ["zip"] }];
const DXF_FILTER = [{ name: "AutoCAD DXF", extensions: ["dxf"] }];

function opts(values: string[]): { value: string; label: string }[] {
  return values.map((v) => ({ value: v, label: v }));
}

export function getToolUiSpec(tool: ToolDefinition): ToolUiSpec {
  const mode = tool.mode;

  // ===================== PDF ENGINE =====================
  if (tool.engine === "Pdf") {
    switch (mode) {
      case "pdf-compress":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Compress PDF",
          fields: [
            {
              key: "level",
              label: "Compression Level",
              type: "select",
              defaultValue: "recommended",
              options: [
                { value: "recommended", label: "Recommended (Good quality, smaller size)" },
                { value: "extreme", label: "Extreme (Smallest size, lower image quality)" },
                { value: "lossless", label: "Lossless (Keep original image quality)" },
              ],
            },
            { key: "strip_metadata", label: "Remove author/title metadata", type: "checkbox", defaultValue: false },
          ],
        };
      case "pdf-split":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Split PDF",
          fields: [
            {
              key: "split_mode",
              label: "How to Split",
              type: "select",
              defaultValue: "every",
              options: [
                { value: "every", label: "Every page into its own PDF" },
                { value: "chunks", label: "Fixed number of pages per PDF" },
                { value: "ranges", label: "Custom page ranges (e.g. 1-2, 3-5)" },
              ],
            },
            { key: "pages_per_file", label: "Pages per file (for fixed chunks)", type: "number", placeholder: "2", defaultValue: 2 },
            { key: "ranges", label: "Custom ranges (for range mode)", type: "text", placeholder: "e.g. 1-2, 3-5" },
          ],
        };
      case "pdf-merge":
      case "pdf-interleave":
        return {
          inputMode: "multi-file",
          fileFilters: PDF_FILTER,
          actionLabel: mode === "pdf-merge" ? "Merge PDFs" : "Interleave PDFs",
          fields: [],
        };
      case "images-to-pdf":
        return {
          inputMode: "multi-file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Create PDF",
          fields: [
            { key: "fit_a4", label: "Fit pages to A4", type: "checkbox", defaultValue: true },
          ],
        };
      case "pdf-rotate":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Rotate PDF",
          fields: [
            {
              key: "degrees",
              label: "Rotation Angle",
              type: "select",
              defaultValue: "90",
              options: [
                { value: "90", label: "90° Clockwise" },
                { value: "180", label: "180°" },
                { value: "270", label: "270° (90° Counter-clockwise)" },
              ],
            },
            { key: "pages", label: "Pages (optional, blank = all)", type: "text", placeholder: "e.g. 1,3-5" },
          ],
        };
      case "pdf-extract":
      case "pdf-delete-pages":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: mode === "pdf-extract" ? "Extract Pages" : "Delete Pages",
          fields: [
            { key: "pages", label: mode === "pdf-extract" ? "Pages to extract" : "Pages to delete", type: "text", placeholder: "e.g. 1-3, 5" },
          ],
        };
      case "pdf-reorder":
      case "pdf-organizer":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Reorder Pages",
          fields: [
            { key: "order", label: "New page order", type: "text", placeholder: "e.g. 3, 1, 2" },
          ],
        };
      case "pdf-extract-odd-even":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Extract Pages",
          fields: [
            {
              key: "parity",
              label: "Keep",
              type: "select",
              defaultValue: "odd",
              options: [
                { value: "odd", label: "Odd pages (1, 3, 5...)" },
                { value: "even", label: "Even pages (2, 4, 6...)" },
              ],
            },
          ],
        };
      case "pdf-duplicate":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Duplicate Pages",
          fields: [
            { key: "copies", label: "Copies per page", type: "number", defaultValue: 2, placeholder: "2" },
          ],
        };
      case "pdf-watermark":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Add Watermark",
          fields: [
            { key: "text", label: "Watermark text", type: "text", defaultValue: "CONFIDENTIAL", placeholder: "CONFIDENTIAL" },
            { key: "font_size", label: "Font size (pt)", type: "number", defaultValue: 48, placeholder: "48" },
          ],
        };
      case "pdf-page-numbers":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Add Page Numbers",
          fields: [
            { key: "start", label: "Start numbering at", type: "number", defaultValue: 1, placeholder: "1" },
            { key: "format", label: "Format (optional)", type: "text", placeholder: "Page {page} of {total}" },
          ],
        };
      case "pdf-header-footer":
      case "pdf-add-date":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: mode === "pdf-add-date" ? "Stamp Date" : "Add Header & Footer",
          fields: [
            { key: "header", label: "Header text", type: "text", placeholder: "Optional header" },
            { key: "footer", label: "Footer text", type: "text", placeholder: "Optional footer" },
            { key: "date", label: "Date stamp", type: "text", placeholder: new Date().toISOString().slice(0, 10) },
          ],
        };
      case "pdf-bates":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Apply Bates Numbering",
          fields: [
            { key: "prefix", label: "Prefix", type: "text", defaultValue: "BATES-", placeholder: "BATES-" },
            { key: "start", label: "Start number", type: "number", defaultValue: 1 },
            { key: "digits", label: "Zero-pad digits", type: "number", defaultValue: 6 },
          ],
        };
      case "pdf-annotate":
      case "pdf-sign":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: mode === "pdf-sign" ? "Sign PDF" : "Add Annotation",
          fields: [
            { key: "text", label: mode === "pdf-sign" ? "Signature text" : "Annotation note", type: "text", placeholder: mode === "pdf-sign" ? "Signed by..." : "Note text" },
            { key: "page", label: "Page (blank = last)", type: "number", placeholder: "1" },
          ],
        };
      case "pdf-protect":
      case "pdf-restrict":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: mode === "pdf-protect" ? "Protect PDF" : "Restrict PDF",
          fields: [
            { key: "password", label: "Password", type: "password", placeholder: "Enter password" },
            { key: "allow_print", label: "Allow printing", type: "checkbox", defaultValue: mode === "pdf-protect" },
            { key: "allow_extract", label: "Allow copying text", type: "checkbox", defaultValue: mode === "pdf-protect" },
          ],
        };
      case "pdf-unlock":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Unlock PDF",
          fields: [
            { key: "password", label: "Current password", type: "password", placeholder: "Enter password" },
          ],
        };
      case "pdf-change-password":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Change Password",
          fields: [
            { key: "current_password", label: "Current password", type: "password" },
            { key: "new_password", label: "New password", type: "password" },
          ],
        };
      case "pdf-to-images":
      case "pdf-to-png":
      case "pdf-to-jpg":
      case "pdf-to-webp":
      case "pdf-screenshot":
      case "pdf-presentation":
      case "pdf-flatten":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: mode === "pdf-flatten" ? "Flatten PDF" : "Render PDF Pages",
          fields: [
            { key: "dpi", label: "Resolution (DPI)", type: "number", defaultValue: 150, placeholder: "150" },
          ],
        };
      case "pdf-crop":
      case "pdf-margins":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: mode === "pdf-crop" ? "Crop PDF" : "Add Margins",
          fields: [
            { key: "margin", label: mode === "pdf-crop" ? "Trim margin (pt)" : "Add margin (pt)", type: "number", defaultValue: 24 },
          ],
        };
      case "pdf-resize":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Resize PDF",
          fields: [
            {
              key: "page_size",
              label: "Target Page Size",
              type: "select",
              defaultValue: "A4",
              options: opts(["A4", "LETTER", "LEGAL", "A3", "A5"]),
            },
          ],
        };
      case "pdf-n-up":
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: "Create N-Up PDF",
          fields: [
            {
              key: "n",
              label: "Pages per sheet",
              type: "select",
              defaultValue: "2",
              options: [
                { value: "2", label: "2-up" },
                { value: "4", label: "4-up" },
                { value: "6", label: "6-up" },
              ],
            },
          ],
        };
      case "pdf-compare":
        return {
          inputMode: "multi-file",
          fileFilters: PDF_FILTER,
          actionLabel: "Compare PDFs",
          fields: [],
        };
      case "text-to-pdf":
      case "markdown-to-pdf":
      case "html-to-pdf":
        return {
          inputMode: "text",
          textParamKey: mode === "markdown-to-pdf" ? "markdown" : mode === "html-to-pdf" ? "html" : "text",
          textPlaceholder:
            mode === "markdown-to-pdf"
              ? "# Document Title\n\nWrite Markdown here..."
              : mode === "html-to-pdf"
                ? "<h1>Document Title</h1><p>Write HTML here...</p>"
                : "Write or paste text to turn into a PDF...",
          actionLabel: "Generate PDF",
          fields: [
            { key: "title", label: "Document title (optional)", type: "text", placeholder: "Untitled" },
          ],
        };
      case "invoice-generator":
      case "receipt-generator":
      case "quote-generator":
      case "purchase-order":
      case "proforma-invoice":
      case "bill-generator":
      case "expense-report":
      case "packing-slip":
      case "credit-note":
        return {
          inputMode: "none",
          actionLabel: `Generate ${tool.title.replace(" Generator", "")}`,
          fields: [
            { key: "title", label: "Document title", type: "text", placeholder: tool.title },
            { key: "company", label: "From (Company / Name)", type: "text", placeholder: "Acme Studio" },
            { key: "client", label: "Bill To / Client", type: "text", placeholder: "Client Inc." },
            { key: "number", label: "Reference #", type: "text", placeholder: "INV-001" },
          ],
        };
      case "docx-to-pdf":
      case "pptx-to-pdf":
        return {
          inputMode: "file",
          fileFilters: [{ name: "Office Files", extensions: ["docx", "pptx", "doc", "ppt"] }],
          actionLabel: "Convert to PDF",
          fields: [],
        };
      default:
        return {
          inputMode: "file",
          fileFilters: PDF_FILTER,
          actionLabel: `Run ${tool.title}`,
          fields: [],
        };
    }
  }

  // ===================== IMAGE ENGINE =====================
  if (tool.engine === "Image") {
    const imgDefaults = { include_preview: true };
    switch (mode) {
      case "image-compress":
      case "image-optimizer":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Compress Image",
          defaultParams: imgDefaults,
          fields: [
            { key: "quality", label: "Quality (1–100)", type: "number", defaultValue: 80, placeholder: "80" },
          ],
        };
      case "image-resize":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Resize Image",
          defaultParams: imgDefaults,
          fields: [
            { key: "width", label: "Width (px)", type: "number", placeholder: "e.g. 1200" },
            { key: "height", label: "Height (px, blank = keep ratio)", type: "number", placeholder: "auto" },
          ],
        };
      case "image-convert":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Convert Image",
          defaultParams: imgDefaults,
          fields: [
            {
              key: "format",
              label: "Target Format",
              type: "select",
              defaultValue: "png",
              options: opts(["png", "jpg", "webp", "bmp", "gif", "ico", "tiff"]),
            },
            { key: "quality", label: "Quality (1–100)", type: "number", defaultValue: 85 },
          ],
        };
      case "image-rotate":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Rotate Image",
          defaultParams: imgDefaults,
          fields: [
            {
              key: "angle",
              label: "Angle",
              type: "select",
              defaultValue: "90",
              options: [
                { value: "90", label: "90° Clockwise" },
                { value: "180", label: "180°" },
                { value: "270", label: "270°" },
              ],
            },
          ],
        };
      case "image-flip":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Flip Image",
          defaultParams: imgDefaults,
          fields: [
            {
              key: "direction",
              label: "Direction",
              type: "select",
              defaultValue: "horizontal",
              options: [
                { value: "horizontal", label: "Horizontal" },
                { value: "vertical", label: "Vertical" },
                { value: "both", label: "Both" },
              ],
            },
          ],
        };
      case "image-crop":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Crop Image",
          defaultParams: imgDefaults,
          fields: [
            {
              key: "aspect_ratio",
              label: "Aspect Ratio",
              type: "select",
              defaultValue: "1:1",
              options: opts(["1:1", "16:9", "4:3", "3:2", "9:16"]),
            },
          ],
        };
      case "image-watermark":
      case "add-caption":
      case "add-text-to-image":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Apply Text",
          defaultParams: imgDefaults,
          fields: [
            {
              key: mode === "add-caption" ? "caption" : mode === "image-watermark" ? "watermark" : "text",
              label: "Text",
              type: "text",
              defaultValue: "rustyKit",
              placeholder: "Enter text...",
            },
          ],
        };
      case "meme-generator":
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: "Generate Meme",
          defaultParams: imgDefaults,
          fields: [
            { key: "top_text", label: "Top text", type: "text", placeholder: "TOP TEXT" },
            { key: "bottom_text", label: "Bottom text", type: "text", placeholder: "BOTTOM TEXT" },
          ],
        };
      case "image-compare":
      case "image-combine":
      case "screenshot-stitch-vertical":
      case "screenshot-stitch-horizontal":
      case "contact-sheet":
      case "sprite-sheet-generator":
      case "gif-maker":
      case "batch-images":
      case "batch-resize":
      case "batch-convert":
      case "batch-compress":
      case "batch-rotate":
      case "batch-crop":
        return {
          inputMode: "multi-file",
          fileFilters: IMAGE_FILTER,
          actionLabel: `Run ${tool.title}`,
          defaultParams: imgDefaults,
          fields:
            mode === "batch-resize"
              ? [
                  { key: "width", label: "Width (px)", type: "number", defaultValue: 800 },
                  { key: "height", label: "Height (px)", type: "number", placeholder: "auto" },
                ]
              : mode === "batch-convert"
                ? [{ key: "format", label: "Target Format", type: "select", defaultValue: "webp", options: opts(["png", "jpg", "webp"]) }]
                : mode === "gif-maker"
                  ? [{ key: "delay_ms", label: "Frame delay (ms)", type: "number", defaultValue: 150 }]
                  : [],
        };
      case "svg-to-png":
        return {
          inputMode: "text",
          textParamKey: "svg",
          textPlaceholder: "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"128\" height=\"128\">...</svg>",
          actionLabel: "Render PNG",
          defaultParams: imgDefaults,
          fields: [
            { key: "width", label: "Width (px)", type: "number", defaultValue: 512 },
            { key: "height", label: "Height (px)", type: "number", defaultValue: 512 },
          ],
        };
      case "code-to-image":
        return {
          inputMode: "text",
          textParamKey: "code",
          textPlaceholder: "fn main() {\n    println!(\"Hello rustyKit\");\n}",
          actionLabel: "Render Code Image",
          defaultParams: imgDefaults,
          fields: [],
        };
      case "placeholder-image":
      case "background-generator":
      case "mesh-gradient-generator":
      case "pattern-generator":
      case "css-pattern-generator":
      case "noise-texture-generator":
      case "text-favicon":
      case "og-image-maker":
      case "social-image-maker":
      case "youtube-thumbnail-image":
      case "instagram-post-image":
      case "instagram-story-image":
      case "x-post-image":
      case "x-header-image":
      case "linkedin-post-image":
      case "linkedin-banner-image":
      case "youtube-banner-image":
      case "profile-picture-maker":
        return {
          inputMode: "none",
          actionLabel: "Generate Image",
          defaultParams: imgDefaults,
          fields: [
            { key: "title", label: "Title / Text", type: "text", defaultValue: "rustyKit", placeholder: "Title" },
            { key: "width", label: "Width (px)", type: "number", placeholder: "Default" },
            { key: "height", label: "Height (px)", type: "number", placeholder: "Default" },
          ],
        };
      default:
        return {
          inputMode: "file",
          fileFilters: IMAGE_FILTER,
          actionLabel: `Run ${tool.title}`,
          defaultParams: imgDefaults,
          fields: [],
        };
    }
  }

  // ===================== BARCODES ENGINE =====================
  if (tool.engine === "Barcodes") {
    if (mode === "qr-scanner") {
      return { inputMode: "file", fileFilters: IMAGE_FILTER, actionLabel: "Scan QR Code", fields: [] };
    }
    if (mode === "wifi-qr") {
      return {
        inputMode: "none",
        actionLabel: "Generate Wi-Fi QR",
        fields: [
          { key: "ssid", label: "Network Name (SSID)", type: "text", placeholder: "MyWiFi" },
          { key: "password", label: "Password", type: "password", placeholder: "Optional" },
          { key: "encryption", label: "Security", type: "select", defaultValue: "WPA", options: opts(["WPA", "WEP", "nopass"]) },
        ],
      };
    }
    if (mode === "vcard-qr") {
      return {
        inputMode: "none",
        actionLabel: "Generate Contact QR",
        fields: [
          { key: "name", label: "Full Name", type: "text", placeholder: "Ada Lovelace" },
          { key: "phone", label: "Phone", type: "text", placeholder: "+1-555-0100" },
          { key: "email", label: "Email", type: "text", placeholder: "ada@example.com" },
          { key: "company", label: "Company", type: "text", placeholder: "Optional" },
        ],
      };
    }
    return {
      inputMode: "text",
      textParamKey: "data",
      textPlaceholder:
        mode === "ean-barcode"
          ? "Enter 12 or 13 digits (e.g. 590123412345)"
          : mode === "upc-barcode"
            ? "Enter 11 or 12 digits (e.g. 03600029145)"
            : "Enter URL, text, or code...",
      actionLabel: "Generate",
      fields:
        mode === "barcode-generator"
          ? [{ key: "format", label: "Symbology", type: "select", defaultValue: "code128", options: opts(["code128", "code39", "itf"]) }]
          : [],
    };
  }

  // ===================== CRYPTO ENGINE =====================
  if (tool.engine === "Crypto") {
    switch (mode) {
      case "encrypt-text":
      case "decrypt-text":
        return {
          inputMode: "text",
          textParamKey: mode === "encrypt-text" ? "text" : "ciphertext",
          textPlaceholder: mode === "encrypt-text" ? "Enter plaintext to encrypt..." : "Paste RKENC1:... ciphertext...",
          actionLabel: mode === "encrypt-text" ? "Encrypt Text" : "Decrypt Text",
          fields: [
            { key: "passphrase", label: "Passphrase", type: "password", placeholder: "Enter secret passphrase" },
          ],
        };
      case "encrypt-file":
      case "decrypt-file":
        return {
          inputMode: "file",
          actionLabel: mode === "encrypt-file" ? "Encrypt File" : "Decrypt File",
          fields: [
            { key: "passphrase", label: "Passphrase", type: "password", placeholder: "Enter secret passphrase" },
          ],
        };
      case "file-hash":
        return {
          inputMode: "file",
          actionLabel: "Hash File",
          fields: [
            { key: "expected", label: "Verify against checksum (optional)", type: "text", placeholder: "Paste expected SHA-256..." },
          ],
        };
      case "hash-generator":
        return {
          inputMode: "text",
          textParamKey: "text",
          textPlaceholder: "Enter text to hash (MD5, SHA-1, SHA-256, SHA-384, SHA-512)...",
          actionLabel: "Generate Hashes",
          fields: [],
        };
      case "totp-generator":
        return {
          inputMode: "none",
          actionLabel: "Generate TOTP Code",
          fields: [
            { key: "secret", label: "Base32 Secret", type: "text", placeholder: "GEZDGNBVGY3TQOJQ..." },
            { key: "digits", label: "Digits", type: "number", defaultValue: 6 },
          ],
        };
      case "password-generator":
        return {
          inputMode: "none",
          actionLabel: "Generate Password",
          fields: [
            { key: "length", label: "Length", type: "number", defaultValue: 20 },
            { key: "symbols", label: "Include symbols", type: "checkbox", defaultValue: true },
          ],
        };
      case "passphrase-generator":
        return {
          inputMode: "none",
          actionLabel: "Generate Passphrase",
          fields: [
            { key: "words", label: "Words", type: "number", defaultValue: 5 },
            { key: "separator", label: "Separator", type: "text", defaultValue: "-" },
          ],
        };
      case "key-pair-generator":
      case "ssh-key-generator":
        return {
          inputMode: "none",
          actionLabel: "Generate Key Pair",
          fields: [
            { key: "algorithm", label: "Algorithm", type: "select", defaultValue: "ed25519", options: opts(["ed25519", "ecdsa"]) },
            { key: "comment", label: "Comment (optional)", type: "text", placeholder: "user@machine" },
          ],
        };
      case "rsa-key-generator":
        return {
          inputMode: "none",
          actionLabel: "Generate RSA Key",
          fields: [
            { key: "bits", label: "Key Size", type: "select", defaultValue: "2048", options: opts(["2048", "3072", "4096"]) },
          ],
        };
      default:
        return {
          inputMode: "none",
          actionLabel: "Generate",
          fields: [
            { key: "length", label: "Length / Bytes", type: "number", defaultValue: 24 },
          ],
        };
    }
  }

  // ===================== ARCHIVE ENGINE =====================
  if (tool.engine === "Archive") {
    switch (mode) {
      case "zip-tool":
      case "zip-browser":
        return {
          inputMode: "file",
          fileFilters: ZIP_FILTER,
          actionLabel: "Inspect ZIP",
          fields: [
            {
              key: "action",
              label: "Action",
              type: "select",
              defaultValue: "list",
              options: [
                { value: "list", label: "List contents" },
                { value: "extract", label: "Extract to folder (set in Advanced)" },
              ],
            },
          ],
        };
      case "zip-create":
        return { inputMode: "multi-file", actionLabel: "Create ZIP", fields: [] };
      case "file-compare":
      case "duplicate-files":
      case "file-size-analyzer":
        return { inputMode: "multi-file", actionLabel: `Run ${tool.title}`, fields: [] };
      case "batch-rename":
        return {
          inputMode: "multi-file",
          actionLabel: "Preview Rename",
          fields: [
            { key: "prefix", label: "Prefix", type: "text", placeholder: "e.g. 2026_" },
            { key: "suffix", label: "Suffix", type: "text", placeholder: "e.g. _final" },
            { key: "find", label: "Find", type: "text", placeholder: "Optional" },
            { key: "replace", label: "Replace with", type: "text", placeholder: "Optional" },
            { key: "apply", label: "Apply rename on disk", type: "checkbox", defaultValue: false },
          ],
        };
      default:
        return {
          inputMode: "file",
          actionLabel: "Inspect Hex",
          fields: [
            { key: "offset", label: "Offset (bytes)", type: "number", defaultValue: 0 },
            { key: "length", label: "Length (bytes)", type: "number", defaultValue: 512 },
          ],
        };
    }
  }

  // ===================== MEDIA ENGINE =====================
  if (tool.engine === "Media") {
    if (["tone-generator", "noise-generator", "frequency-sweep", "binaural-beats", "dtmf-generator", "metronome"].includes(mode)) {
      return {
        inputMode: "none",
        actionLabel: "Generate Audio",
        fields:
          mode === "tone-generator"
            ? [
                { key: "frequency", label: "Frequency (Hz)", type: "number", defaultValue: 440 },
                { key: "duration_secs", label: "Duration (s)", type: "number", defaultValue: 2 },
                { key: "waveform", label: "Waveform", type: "select", defaultValue: "sine", options: opts(["sine", "square", "sawtooth", "triangle"]) },
              ]
            : mode === "metronome"
              ? [
                  { key: "bpm", label: "BPM", type: "number", defaultValue: 120 },
                  { key: "duration_secs", label: "Duration (s)", type: "number", defaultValue: 4 },
                ]
              : [{ key: "duration_secs", label: "Duration (s)", type: "number", defaultValue: 2 }],
      };
    }
    const isVideo = mode.includes("video") || mode === "extract-audio" || mode === "gif-maker-media";
    return {
      inputMode: mode === "audio-joiner" ? "multi-file" : "file",
      fileFilters: isVideo ? VIDEO_FILTER : AUDIO_FILTER,
      actionLabel: `Run ${tool.title}`,
      fields:
        mode === "video-compress"
          ? [{ key: "crf", label: "Quality CRF (18=high, 28=small)", type: "number", defaultValue: 28 }]
          : mode === "video-trim" || mode === "audio-trimmer"
            ? [
                { key: "start_secs", label: "Start (sec)", type: "number", defaultValue: 0 },
                { key: "end_secs", label: "End (sec)", type: "number", placeholder: "e.g. 10" },
              ]
            : mode === "video-resize"
              ? [
                  { key: "width", label: "Width (px)", type: "number", defaultValue: 1280 },
                  { key: "height", label: "Height (px, -2 = auto)", type: "number", defaultValue: -2 },
                ]
              : mode === "audio-converter"
                ? [{ key: "format", label: "Target Format", type: "select", defaultValue: "mp3", options: opts(["mp3", "wav", "ogg", "m4a", "flac"]) }]
                : mode === "video-converter"
                  ? [{ key: "format", label: "Target Format", type: "select", defaultValue: "mp4", options: opts(["mp4", "webm", "mov", "mkv"]) }]
                  : [],
    };
  }

  // ===================== CAD & DETECT =====================
  if (tool.engine === "Cad") {
    return {
      inputMode: "file",
      fileFilters: DXF_FILTER,
      actionLabel: mode === "dxf-to-pdf" ? "Convert DXF to PDF" : "Render DXF",
      fields: [],
    };
  }
  if (tool.engine === "Detect") {
    return {
      inputMode: "file",
      actionLabel: "Inspect File",
      fields: [],
    };
  }

  // ===================== CALC ENGINE =====================
  if (tool.engine === "Calc") {
    if (mode === "scientific-calculator" || mode === "scientific-calculator-pro") {
      return {
        inputMode: "text",
        textParamKey: "expression",
        textLabel: "Expression",
        textPlaceholder: "e.g. (2 + 3) * 4^2 - sqrt(16)",
        actionLabel: "Evaluate",
        fields: [],
      };
    }
    if (mode.endsWith("-converter") && mode !== "timestamp-converter" && mode !== "number-base-converter") {
      return {
        inputMode: "none",
        actionLabel: "Convert",
        fields: [
          { key: "value", label: "Value", type: "number", defaultValue: 1 },
          { key: "from", label: "From Unit", type: "text", placeholder: mode === "temperature-converter" ? "C" : "e.g. km" },
          { key: "to", label: "To Unit", type: "text", placeholder: mode === "temperature-converter" ? "F" : "e.g. mi" },
        ],
      };
    }
    if (mode === "loan-calculator" || mode === "compound-interest" || mode === "simple-interest") {
      return {
        inputMode: "none",
        actionLabel: "Calculate",
        fields: [
          { key: "principal", label: "Principal Amount", type: "number", defaultValue: 10000 },
          { key: "annual_rate", label: "Annual Rate (%)", type: "number", defaultValue: 7.5 },
          { key: "years", label: "Years", type: "number", defaultValue: 5 },
        ],
      };
    }
    if (mode === "percentage-calculator") {
      return {
        inputMode: "none",
        actionLabel: "Calculate",
        fields: [
          { key: "percent", label: "Percentage (%)", type: "number", defaultValue: 20 },
          { key: "of", label: "Of Value", type: "number", defaultValue: 150 },
        ],
      };
    }
    if (mode === "bmi-calculator") {
      return {
        inputMode: "none",
        actionLabel: "Calculate BMI",
        fields: [
          { key: "weight_kg", label: "Weight (kg)", type: "number", defaultValue: 70 },
          { key: "height_cm", label: "Height (cm)", type: "number", defaultValue: 175 },
        ],
      };
    }
    if (mode === "discount-calculator") {
      return {
        inputMode: "none",
        actionLabel: "Calculate",
        fields: [
          { key: "price", label: "Original Price", type: "number", defaultValue: 100 },
          { key: "discount", label: "Discount (%)", type: "number", defaultValue: 25 },
        ],
      };
    }
    if (mode === "random-number") {
      return {
        inputMode: "none",
        actionLabel: "Generate",
        fields: [
          { key: "min", label: "Min", type: "number", defaultValue: 1 },
          { key: "max", label: "Max", type: "number", defaultValue: 100 },
          { key: "count", label: "Count", type: "number", defaultValue: 5 },
        ],
      };
    }
    return {
      inputMode: "text",
      textPlaceholder: "Enter value or parameters (or use Advanced JSON for multi-field calculators)...",
      actionLabel: "Calculate",
      fields: [],
    };
  }

  // ===================== DEV / DATA / TEXT / PLAYGROUND =====================
  if (tool.engine === "Dev") {
    if (mode === "uuid-generator" || mode === "nanoid-generator") {
      return {
        inputMode: "none",
        actionLabel: "Generate IDs",
        fields: [
          { key: "count", label: "Count", type: "number", defaultValue: 5 },
          ...(mode === "uuid-generator"
            ? [{ key: "version", label: "Version", type: "select" as FieldType, defaultValue: "v4", options: opts(["v4", "v7"]) }]
            : [{ key: "length", label: "Length", type: "number" as FieldType, defaultValue: 21 }]),
        ],
      };
    }
    if (mode === "http-client") {
      return {
        inputMode: "none",
        actionLabel: "Send Request",
        fields: [
          { key: "method", label: "Method", type: "select", defaultValue: "GET", options: opts(["GET", "POST", "PUT", "PATCH", "DELETE"]) },
          { key: "url", label: "URL", type: "text", placeholder: "https://api.example.com/v1" },
          { key: "body", label: "Body (optional)", type: "text", placeholder: "{\"hello\":\"world\"}" },
        ],
      };
    }
    if (mode === "regex-tester" || mode === "regex-match-extractor" || mode === "regex-splitter") {
      return {
        inputMode: "text",
        textPlaceholder: "Paste test string here...",
        actionLabel: "Test Regex",
        fields: [
          { key: "pattern", label: "Regex Pattern", type: "text", placeholder: "\\d+" },
        ],
      };
    }
    if (mode === "diff-checker" || mode === "text-diff" || mode === "markdown-diff") {
      return {
        inputMode: "text",
        textParamKey: "left",
        textLabel: "Original Text",
        textPlaceholder: "Paste original text...",
        actionLabel: "Compare Diff",
        fields: [
          { key: "right", label: "Modified Text", type: "text", placeholder: "Paste modified text..." },
        ],
      };
    }
    if (mode === "chmod-calculator") {
      return {
        inputMode: "none",
        actionLabel: "Calculate Permissions",
        fields: [{ key: "mode", label: "Octal Mode", type: "text", defaultValue: "755", placeholder: "755" }],
      };
    }
    if (mode === "cron-helper") {
      return {
        inputMode: "none",
        actionLabel: "Evaluate Cron",
        fields: [{ key: "expression", label: "Cron Expression", type: "text", defaultValue: "*/15 * * * *", placeholder: "*/15 * * * *" }],
      };
    }
    if (mode === "contrast-checker") {
      return {
        inputMode: "none",
        actionLabel: "Check Contrast",
        fields: [
          { key: "fg", label: "Foreground Hex", type: "text", defaultValue: "#F8FAFC" },
          { key: "bg", label: "Background Hex", type: "text", defaultValue: "#090B0F" },
        ],
      };
    }
  }

  if (tool.engine === "Text" && mode === "find-replace") {
    return {
      inputMode: "text",
      textPlaceholder: "Paste text here...",
      actionLabel: "Replace",
      fields: [
        { key: "find", label: "Find", type: "text", placeholder: "Search term" },
        { key: "replace", label: "Replace with", type: "text", placeholder: "Replacement" },
      ],
    };
  }

  if (tool.engine === "Text" && mode === "lorem-ipsum") {
    return {
      inputMode: "none",
      actionLabel: "Generate Text",
      fields: [
        { key: "unit", label: "Unit", type: "select", defaultValue: "paragraphs", options: opts(["paragraphs", "sentences", "words"]) },
        { key: "count", label: "Count", type: "number", defaultValue: 3 },
      ],
    };
  }

  if (tool.engine === "Data" && (mode === "mock-data-generator" || mode === "mock-json" || mode === "mock-csv")) {
    return {
      inputMode: "none",
      actionLabel: "Generate Mock Data",
      fields: [{ key: "count", label: "Rows / Items", type: "number", defaultValue: 10 }],
    };
  }

  // Default clean text workspace (Data, Dev, Text, WebPlayground)
  return {
    inputMode: "text",
    textPlaceholder:
      tool.engine === "Data"
        ? "Paste JSON, CSV, YAML, XML, or SQL here..."
        : tool.engine === "WebPlayground"
          ? "Write HTML/CSS/SVG here..."
          : "Enter or paste text here...",
    actionLabel: tool.engine === "WebPlayground" ? "Run" : "Run Tool",
    fields:
      mode === "json-formatter"
        ? [{ key: "indent", label: "Indent Spaces", type: "number", defaultValue: 2 }]
        : [],
  };
}
