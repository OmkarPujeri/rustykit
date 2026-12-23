import {
  DXF_FILTER,
  IMAGE_FILTER,
  PDF_FILTER,
  PHOTO_FILTER,
  area,
  chk,
  clr,
  date,
  fileContract,
  fileContract as file,
  items,
  multiFileContract,
  num,
  pw,
  rng,
  seg,
  sel,
  txt,
  type FieldSpec,
  type ToolContract,
} from "../toolContract";

const OFFICE_FILTER_PDF = [
  { name: "Office documents", extensions: ["docx", "pptx", "doc", "ppt"] },
];
const FMT = ["png", "jpg", "webp", "bmp", "gif", "ico", "tiff"];

function img(
  action: string,
  fields: FieldSpec[] = [],
  extra: Partial<ToolContract> = {}
): ToolContract {
  return fileContract(IMAGE_FILTER, action, fields, { resultKind: "image", ...extra });
}

function photo(
  action: string,
  fields: FieldSpec[] = [],
  extra: Partial<ToolContract> = {}
): ToolContract {
  return fileContract(PHOTO_FILTER, action, fields, { resultKind: "image", ...extra });
}

function pdf(
  action: string,
  fields: FieldSpec[] = [],
  extra: Partial<ToolContract> = {}
): ToolContract {
  return fileContract(PDF_FILTER, action, fields, { resultKind: "pdf", outputExt: "pdf", ...extra });
}

function pdfText(
  action: string,
  resultKind: ToolContract["resultKind"],
  outputExt: string,
  extra: Partial<ToolContract> = {}
): ToolContract {
  return fileContract(PDF_FILTER, action, [], { resultKind, outputExt, ...extra });
}

const QUALITY = (def = 82) =>
  rng("quality", "Quality", 1, 100, { defaultValue: def, unit: "%", helper: "Higher keeps more detail; lower makes smaller files." });

const FORMAT_FIELD = (def = "png") =>
  sel("format", "Output format", ["png", "jpg", "webp"], { defaultValue: def });

const KEEP_FORMAT_FIELD = () =>
  sel("format", "Format", [["", "Keep original"], "png", "jpg", "webp"], { defaultValue: "" });

const PDF_RANGE_FIELDS: FieldSpec[] = [
  seg("split_mode", "Split method", [
    ["every", "Every page"],
    ["chunks", "Fixed chunks"],
    ["ranges", "Page ranges"],
  ], { defaultValue: "every" }),
  num("pages_per_file", "Pages per file", {
    defaultValue: 2,
    min: 1,
    showIf: (v) => v.split_mode === "chunks",
  }),
  txt("ranges", "Page ranges", {
    placeholder: "1-3, 5, 7-9",
    helper: "Comma-separated ranges, in order.",
    required: true,
    showIf: (v) => v.split_mode === "ranges",
  }),
];

const BUSINESS_FIELDS = (mode: string): FieldSpec[] => [
  txt("document_number", "Document number", { placeholder: "INV-0001" }),
  date("date", "Issue date"),
  date("due_date", "Due date"),
  txt("from_name", "From", { placeholder: "Your company" }),
  area("from_details", "From details", { placeholder: "Address, email, phone" }),
  txt("to_name", "Bill to", { placeholder: "Client name" }),
  area("to_details", "Client details", { placeholder: "Address, email" }),
  txt("currency", "Currency", { defaultValue: "USD", placeholder: "USD" }),
  txt("reference", "Reference", { placeholder: mode === "purchase-order" ? "PO number" : "Optional" }),
  txt("payment_method", "Payment method", { placeholder: "Bank transfer" }),
  items("items", "Line items"),
  num("tax_rate", "Tax rate", { defaultValue: 0, unit: "%", min: 0, step: 0.01 }),
  num("discount", "Discount", { defaultValue: 0, min: 0, step: 0.01 }),
  num("shipping", "Shipping", { defaultValue: 0, min: 0, step: 0.01 }),
  area("notes", "Notes", { placeholder: "Optional note to the client" }),
  area("terms", "Terms", { placeholder: "Payment terms" }),
];

export const PDF_IMAGE_CONTRACTS: Record<string, ToolContract> = {
  /* ------------------------------- PDF ---------------------------------- */
  "images-to-pdf": multiFileContract(IMAGE_FILTER, "Create PDF", [
    chk("fit_a4", "Fit pages to A4", true),
  ], { resultKind: "pdf", outputExt: "pdf" }),
  "pdf-merge": multiFileContract(PDF_FILTER, "Merge PDFs", [], { resultKind: "pdf", outputExt: "pdf", minFiles: 2 }),
  "pdf-interleave": multiFileContract(PDF_FILTER, "Interleave PDFs", [], { resultKind: "pdf", outputExt: "pdf", minFiles: 2 }),
  "pdf-compare": multiFileContract(PDF_FILTER, "Compare PDFs", [], { resultKind: "keyvalue", minFiles: 2 }),
  "pdf-compress": pdf("Compress PDF", [
    seg("level", "Compression level", [
      ["recommended", "Recommended"],
      ["extreme", "Extreme"],
      ["lossless", "Lossless"],
    ], { defaultValue: "recommended" }),
    chk("strip_metadata", "Remove metadata"),
  ]),
  "pdf-split": pdf("Split PDF", PDF_RANGE_FIELDS, { resultKind: "files" }),
  "pdf-extract": pdf("Extract pages", [
    txt("pages", "Pages to keep", { placeholder: "1-3, 5", required: true }),
  ]),
  "pdf-delete-pages": pdf("Delete pages", [
    txt("pages", "Pages to delete", { placeholder: "1-3, 5", required: true }),
  ]),
  "pdf-reorder": pdf("Reorder pages", [
    txt("order", "New page order", { placeholder: "3, 1, 2", required: true }),
  ]),
  "pdf-organizer": pdf("Reorder pages", [
    txt("order", "New page order", { placeholder: "3, 1, 2", required: true }),
  ]),
  "pdf-rotate": pdf("Rotate PDF", [
    seg("degrees", "Rotation", [
      ["90", "90° clockwise"],
      ["180", "180°"],
      ["270", "270°"],
    ], { defaultValue: "90" }),
    txt("pages", "Pages", { placeholder: "All pages", helper: "Leave blank to rotate every page." }),
  ]),
  "pdf-duplicate": pdf("Duplicate pages", [
    num("copies", "Copies per page", { defaultValue: 2, min: 2, max: 20 }),
  ]),
  "pdf-reverse": pdf("Reverse page order"),
  "pdf-delete-blank": pdf("Delete blank pages", [
    txt("keep_pages", "Only scan these pages", { placeholder: "All pages" }),
  ]),
  "pdf-extract-odd-even": pdf("Extract pages", [
    seg("parity", "Keep", [
      ["odd", "Odd pages"],
      ["even", "Even pages"],
    ], { defaultValue: "odd" }),
  ]),
  "pdf-annotate": pdf("Add annotation", [
    area("text", "Annotation", { placeholder: "Note text", required: true }),
    num("page", "Page", { placeholder: "Last page", min: 1 }),
    num("x", "X position", { placeholder: "Auto" }),
    num("y", "Y position", { placeholder: "Auto" }),
  ]),
  "pdf-sign": pdf("Sign PDF", [
    txt("signature", "Signature", { placeholder: "Signed by…", required: true }),
    num("page", "Page", { placeholder: "Last page", min: 1 }),
  ]),
  "pdf-watermark": pdf("Add watermark", [
    txt("text", "Watermark text", { defaultValue: "CONFIDENTIAL" }),
    num("font_size", "Font size", { defaultValue: 48, min: 8, unit: "pt" }),
  ]),
  "pdf-page-numbers": pdf("Add page numbers", [
    num("start", "Start numbering at", { defaultValue: 1, min: 1 }),
    txt("format", "Format", { placeholder: "Page {page} of {total}" }),
  ]),
  "pdf-header-footer": pdf("Add header and footer", [
    txt("header", "Header", { placeholder: "Optional" }),
    txt("footer", "Footer", { placeholder: "Optional" }),
    txt("date", "Date stamp", { placeholder: "Today" }),
  ]),
  "pdf-add-date": pdf("Stamp date", [
    txt("date", "Date", { placeholder: "Today" }),
    txt("header", "Header", { placeholder: "Optional" }),
    txt("footer", "Footer", { placeholder: "Optional" }),
  ]),
  "pdf-bates": pdf("Apply Bates numbering", [
    txt("prefix", "Prefix", { defaultValue: "BATES-" }),
    num("start", "Start number", { defaultValue: 1, min: 1 }),
    num("digits", "Zero-pad digits", { defaultValue: 6, min: 1, max: 12 }),
    date("date", "Date stamp"),
  ]),
  "pdf-crop": pdf("Crop PDF", [
    num("margin", "Trim from each edge", { defaultValue: 24, min: 0, unit: "pt" }),
    num("left", "Left", { placeholder: "Use margin" }),
    num("right", "Right", { placeholder: "Use margin" }),
    num("top", "Top", { placeholder: "Use margin" }),
    num("bottom", "Bottom", { placeholder: "Use margin" }),
  ]),
  "pdf-margins": pdf("Add margins", [
    num("margin", "Margin", { defaultValue: 40, min: 0, unit: "pt" }),
    num("left", "Left", { placeholder: "Use margin" }),
    num("right", "Right", { placeholder: "Use margin" }),
    num("top", "Top", { placeholder: "Use margin" }),
    num("bottom", "Bottom", { placeholder: "Use margin" }),
  ]),
  "pdf-resize": pdf("Resize PDF", [
    sel("page_size", "Page size", ["A4", "LETTER", "LEGAL", "A3", "A5"], { defaultValue: "A4" }),
  ]),
  "pdf-n-up": pdf("Create N-up PDF", [
    seg("n", "Pages per sheet", [["2", "2-up"], ["4", "4-up"], ["6", "6-up"]], { defaultValue: "2" }),
    chk("landscape", "Landscape", true),
  ]),
  "pdf-booklet": pdf("Create booklet"),
  "pdf-flatten": pdf("Flatten PDF", [
    num("dpi", "Resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI" }),
  ]),
  "pdf-to-images":
    pdf("Render pages", [
      FORMAT_FIELD("png"),
      num("dpi", "Resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI" }),
    ], { resultKind: "images" }),
  "pdf-to-png": pdf("Render PNGs", [
    num("dpi", "Resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI" }),
  ], { resultKind: "images" }),
  "pdf-to-jpg": pdf("Render JPGs", [
    num("dpi", "Resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI" }),
  ], { resultKind: "images" }),
  "pdf-to-webp": pdf("Render WebP pages", [
    num("dpi", "Resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI" }),
  ], { resultKind: "images" }),
  "pdf-screenshot": pdf("Capture pages", [
    num("dpi", "Resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI" }),
    FORMAT_FIELD("png"),
  ], { resultKind: "images" }),
  "pdf-presentation": pdf("Render slides", [
    num("dpi", "Resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI" }),
  ], { resultKind: "images" }),
  "pdf-images": pdf("Extract images", [
    num("limit", "Maximum images", { defaultValue: 100, min: 1, max: 500 }),
  ], { resultKind: "images" }),
  "pdf-to-text": pdfText("Extract text", "text", "txt", { example: undefined }),
  "pdf-to-html": pdfText("Convert to HTML", "code", "html"),
  "pdf-to-markdown": pdfText("Convert to Markdown", "code", "md"),
  "pdf-to-excel": pdfText("Convert to CSV", "table", "csv"),
  "pdf-word-counter": pdfText("Count words", "keyvalue", "txt"),
  "pdf-inspector": pdfText("Inspect PDF", "keyvalue", "txt"),
  "pdf-size-analyzer": pdfText("Analyze size", "keyvalue", "txt"),
  "pdf-structure": pdfText("Inspect structure", "json", "json"),
  "pdf-page-counter": pdfText("Count pages", "keyvalue", "txt"),
  "pdf-page-dimensions": pdfText("Measure pages", "keyvalue", "txt"),
  "pdf-version": pdfText("Read PDF version", "keyvalue", "txt"),
  "pdf-fonts": pdfText("List fonts", "table", "txt"),
  "pdf-attachments": pdfText("List attachments", "table", "txt"),
  "pdf-color-space": pdfText("Inspect color spaces", "table", "txt"),
  "pdf-remove-metadata": pdf("Remove metadata"),
  "pdf-viewer": pdf("Inspect PDF", [
    chk("render_pages", "Render page previews"),
  ], { resultKind: "keyvalue" }),
  "pdf-studio": pdf("Inspect PDF", [], { resultKind: "keyvalue" }),
  "pdf-editor": pdf("Apply edits", [
    num("rotate", "Rotate", { placeholder: "0", unit: "°" }),
    txt("watermark", "Watermark", { placeholder: "Optional" }),
    txt("header", "Header", { placeholder: "Optional" }),
    txt("footer", "Footer", { placeholder: "Optional" }),
    txt("date", "Date stamp", { placeholder: "Optional" }),
    txt("signature", "Signature", { placeholder: "Optional" }),
    txt("text", "Annotation", { placeholder: "Optional" }),
    chk("page_numbers", "Add page numbers"),
  ]),
  "pdf-redact": pdf("Redact PDF", [
    area("regions", "Regions", {
      placeholder: '[{"page":1,"x":50,"y":700,"width":200,"height":24}]',
      helper: "Required JSON array. Use page: 0 for all pages or 1+ for a specific page (points from bottom-left).",
      required: true,
    }),
    chk("vector_only", "Vector only (draw boxes, keep text)"),
    num("dpi", "Raster resolution", { defaultValue: 150, min: 72, max: 600, unit: "DPI", showIf: (v) => !v.vector_only }),
  ], { coerce: { regions: "json" } }),
  "pdf-unlock": pdf("Unlock PDF", [pw("password", "Current password")], { note: "Requires the qpdf sidecar." }),
  "pdf-protect": pdf("Protect PDF", [
    pw("user_password", "Open password"),
    pw("owner_password", "Owner password", { helper: "Defaults to the open password." }),
    chk("allow_print", "Allow printing", true),
    chk("allow_modify", "Allow editing"),
    chk("allow_extract", "Allow copying text", true),
  ], { note: "Requires the qpdf sidecar." }),
  "pdf-restrict": pdf("Restrict PDF", [
    pw("owner_password", "Owner password", { required: true }),
    pw("user_password", "Open password"),
    chk("allow_print", "Allow printing"),
    chk("allow_modify", "Allow editing"),
    chk("allow_extract", "Allow copying text"),
  ], { note: "Requires the qpdf sidecar." }),
  "pdf-change-password": pdf("Change password", [
    pw("current_password", "Current password"),
    pw("new_password", "New password", { required: true }),
    pw("new_owner_password", "New owner password", { helper: "Defaults to the new password." }),
  ], { note: "Requires the qpdf sidecar." }),
  "text-to-pdf": {
    input: "text",
    textParamKey: "text",
    textPlaceholder: "Write or paste the text to turn into a PDF…",
    action: "Generate PDF",
    fields: [txt("title", "Document title", { placeholder: "Untitled" }), num("font_size", "Font size", { defaultValue: 11, min: 8, max: 24, unit: "pt" })],
    resultKind: "pdf",
    outputExt: "pdf",
    example: { label: "Sample note", value: "rustyKit\n\nGenerated offline on this device.\nEverything stays private." },
  },
  "markdown-to-pdf": {
    input: "text",
    textParamKey: "markdown",
    textPlaceholder: "# Document title\n\nWrite Markdown here…",
    action: "Generate PDF",
    fields: [txt("title", "Document title", { placeholder: "Untitled" })],
    resultKind: "pdf",
    outputExt: "pdf",
    example: { label: "Sample document", value: "# Quarterly update\n\n- Shipped offline search\n- Cut export time by 40%\n\n> Built with rustyKit" },
  },
  "html-to-pdf": {
    input: "text",
    textParamKey: "html",
    textPlaceholder: "<h1>Document title</h1><p>Write HTML here…</p>",
    action: "Generate PDF",
    fields: [txt("title", "Document title", { placeholder: "Untitled" })],
    resultKind: "pdf",
    outputExt: "pdf",
    example: { label: "Sample page", value: "<h1>Invoice</h1><p>Thanks for your business.</p><ul><li>Design — $1,200</li><li>Build — $2,800</li></ul>" },
  },
  "docx-to-pdf": file(OFFICE_FILTER_PDF, "Convert to PDF", [], { resultKind: "pdf", outputExt: "pdf", note: "Works offline via pure-Rust office2pdf (Typst engine) with tables, shapes, headers/footers & embedded fonts. Install LibreOffice for pixel-exact Word fidelity." }),
  "pptx-to-pdf": file(OFFICE_FILTER_PDF, "Convert to PDF", [], { resultKind: "pdf", outputExt: "pdf", note: "Works offline via pure-Rust office2pdf (Typst engine) with slide masters, shapes, gradients & embedded fonts. Install LibreOffice for pixel-exact PowerPoint fidelity." }),  "invoice-generator": formBusiness("Generate invoice"),
  "receipt-generator": formBusiness("Generate receipt"),
  "quote-generator": formBusiness("Generate quote"),
  "purchase-order": formBusiness("Generate purchase order"),
  "proforma-invoice": formBusiness("Generate proforma invoice"),
  "bill-generator": formBusiness("Generate bill"),
  "expense-report": formBusiness("Generate expense report"),
  "packing-slip": formBusiness("Generate packing slip"),
  "credit-note": formBusiness("Generate credit note"),

  /* ------------------------------ Image ---------------------------------- */
  "image-compress": img("Compress image", [QUALITY(80), KEEP_FORMAT_FIELD()], { resultKind: "image" }),
  "image-optimizer": img("Optimize image", [
    QUALITY(82),
    num("max_width", "Max width", { placeholder: "Keep original", unit: "px", min: 1 }),
    num("max_height", "Max height", { placeholder: "Keep original", unit: "px", min: 1 }),
    KEEP_FORMAT_FIELD(),
  ]),
  "image-resize": img("Resize image", [
    num("width", "Width", { placeholder: "Auto", unit: "px", min: 1 }),
    num("height", "Height", { placeholder: "Auto", unit: "px", min: 1 }),
    num("percent", "Scale", { placeholder: "Optional", unit: "%", min: 1, max: 1000, helper: "Overrides width and height." }),
    chk("keep_aspect", "Keep aspect ratio", true),
    QUALITY(92),
  ]),
  "image-convert": img("Convert image", [
    sel("format", "Target format", FMT, { defaultValue: "png" }),
    QUALITY(85),
  ]),
  "jpg-to-png": img("Convert to PNG", [QUALITY(95)], { outputExt: "png" }),
  "png-to-jpg": img("Convert to JPG", [QUALITY(90)], { outputExt: "jpg" }),
  "jpg-to-webp": img("Convert to WebP", [QUALITY(90)], { outputExt: "webp" }),
  "png-to-webp": img("Convert to WebP", [QUALITY(90)], { outputExt: "webp" }),
  "webp-to-jpg": img("Convert to JPG", [QUALITY(90)], { outputExt: "jpg" }),
  "webp-to-png": img("Convert to PNG", [QUALITY(95)], { outputExt: "png" }),
  "avif-to-jpg": img("Convert to JPG", [QUALITY(90)], { outputExt: "jpg" }),
  "avif-to-png": img("Convert to PNG", [QUALITY(95)], { outputExt: "png" }),
  "bmp-to-png": img("Convert to PNG", [QUALITY(95)], { outputExt: "png" }),
  "gif-to-png": img("Convert to PNG", [QUALITY(95)], { outputExt: "png" }),
  "image-crop": img("Crop image", [
    sel("aspect_ratio", "Aspect ratio", [["", "Free crop"], "1:1", "16:9", "4:3", "3:2", "9:16"], { defaultValue: "1:1" }),
    num("x", "X offset", { placeholder: "0", unit: "px", min: 0 }),
    num("y", "Y offset", { placeholder: "0", unit: "px", min: 0 }),
    num("width", "Crop width", { placeholder: "Auto", unit: "px", min: 1 }),
    num("height", "Crop height", { placeholder: "Auto", unit: "px", min: 1 }),
  ]),
  "image-rotate": img("Rotate image", [
    seg("degrees", "Angle", [["90", "90°"], ["180", "180°"], ["270", "270°"]], { defaultValue: "90" }),
  ]),
  "image-flip": img("Flip image", [
    seg("direction", "Direction", [
      ["horizontal", "Horizontal"],
      ["vertical", "Vertical"],
      ["both", "Both"],
    ], { defaultValue: "horizontal" }),
  ]),
  "image-transform": img("Transform image", [
    num("width", "Width", { placeholder: "Auto", unit: "px", min: 1 }),
    num("height", "Height", { placeholder: "Auto", unit: "px", min: 1 }),
    num("percent", "Scale", { placeholder: "Optional", unit: "%" }),
    chk("flip_horizontal", "Flip horizontally"),
    chk("flip_vertical", "Flip vertically"),
  ]),
  "image-border": img("Add border", [
    num("border_width", "Border width", { defaultValue: 12, min: 0, unit: "px" }),
    clr("color", "Border color", { placeholder: "#111827" }),
    num("padding", "Padding", { defaultValue: 0, min: 0, unit: "px" }),
  ]),
  "rounded-corners": img("Round corners", [
    num("radius", "Corner radius", { placeholder: "Auto", min: 0, unit: "px" }),
  ]),
  "circle-crop": img("Circle crop", [
    num("size", "Output size", { placeholder: "Original size", min: 16, unit: "px" }),
  ]),
  "image-metadata": photo("Inspect metadata", [
    chk("include_preview", "Include preview"),
  ], { resultKind: "keyvalue" }),
  "exif-viewer": photo("View EXIF data", [
    chk("include_preview", "Include preview"),
  ], { resultKind: "keyvalue" }),
  "remove-metadata": photo("Strip metadata"),
  "exif-remover": photo("Strip EXIF data"),
  "image-dimensions": photo("Check dimensions", [], { resultKind: "keyvalue" }),
  "image-viewer": photo("Inspect image", [], { resultKind: "image" }),
  "image-compare": multiFileContract(PHOTO_FILTER, "Compare images", [], { resultKind: "keyvalue", minFiles: 2 }),
  "color-extractor": photo("Sample a color", [
    num("x", "X pixel", { placeholder: "Center", min: 0 }),
    num("y", "Y pixel", { placeholder: "Center", min: 0 }),
  ], { resultKind: "keyvalue" }),
  "image-palette": photo("Extract palette", [
    num("count", "Colors", { defaultValue: 6, min: 2, max: 32 }),
  ], { resultKind: "keyvalue" }),
  "image-to-base64": photo("Encode as Base64", [], { resultKind: "text", outputExt: "txt" }),
  "image-to-ascii": photo("Convert to ASCII", [
    num("columns", "Columns", { defaultValue: 120, min: 20, max: 400 }),
    chk("invert", "Invert brightness"),
    txt("ramp", "Character ramp", { placeholder: "Default: .:-=+*#%@" }),
  ], { resultKind: "text", outputExt: "txt" }),
  "image-split": file(IMAGE_FILTER, "Split image", [
    num("rows", "Rows", { defaultValue: 2, min: 1, max: 20 }),
    num("cols", "Columns", { defaultValue: 2, min: 1, max: 20 }),
    KEEP_FORMAT_FIELD(),
  ], { resultKind: "images" }),
  "image-combine": multiFileContract(PHOTO_FILTER, "Combine images", [
    seg("direction", "Layout", [
      ["horizontal", "Side by side"],
      ["vertical", "Stacked"],
      ["grid", "Grid"],
    ], { defaultValue: "horizontal" }),
    num("gap", "Gap", { defaultValue: 0, min: 0, unit: "px" }),
    num("cols", "Grid columns", { defaultValue: 2, min: 1, showIf: (v) => v.direction === "grid" }),
  ], { resultKind: "image" }),
  "screenshot-stitch-vertical": multiFileContract(PHOTO_FILTER, "Stitch vertically", [], { resultKind: "image" }),
  "screenshot-stitch-horizontal": multiFileContract(PHOTO_FILTER, "Stitch horizontally", [], { resultKind: "image" }),
  "contact-sheet": multiFileContract(PHOTO_FILTER, "Build contact sheet", [
    num("columns", "Columns", { defaultValue: 4, min: 1, max: 10 }),
    num("thumb_size", "Thumbnail size", { defaultValue: 240, min: 48, unit: "px" }),
    num("gap", "Gap", { defaultValue: 12, min: 0, unit: "px" }),
    chk("show_labels", "Show file names", true),
  ], { resultKind: "image" }),
  "sprite-sheet-generator": multiFileContract(PHOTO_FILTER, "Build sprite sheet", [
    num("columns", "Columns", { defaultValue: 4, min: 1, max: 20 }),
    num("frame_width", "Frame width", { placeholder: "Auto", unit: "px" }),
    num("frame_height", "Frame height", { placeholder: "Auto", unit: "px" }),
    num("padding", "Padding", { defaultValue: 0, min: 0, unit: "px" }),
  ], { resultKind: "image" }),
  "gif-maker": multiFileContract(PHOTO_FILTER, "Make GIF", [
    num("delay_ms", "Frame delay", { defaultValue: 150, min: 20, max: 5000, unit: "ms" }),
    num("width", "Width", { placeholder: "Auto", unit: "px" }),
  ], { resultKind: "image", outputExt: "gif" }),
  "gif-frames": file(IMAGE_FILTER, "Extract frames", [], { resultKind: "images" }),
  "batch-images": multiFileContract(IMAGE_FILTER, "Process images", [
    num("width", "Resize width", { placeholder: "Keep size", unit: "px" }),
    num("height", "Resize height", { placeholder: "Auto", unit: "px" }),
    QUALITY(82),
    KEEP_FORMAT_FIELD(),
    txt("prefix", "Name prefix", { placeholder: "Optional" }),
  ], { resultKind: "files" }),
  "batch-resize": multiFileContract(IMAGE_FILTER, "Resize batch", [
    num("width", "Width", { defaultValue: 1600, min: 1, unit: "px" }),
    num("height", "Height", { placeholder: "Auto", unit: "px" }),
    QUALITY(92),
    txt("suffix", "Name suffix", { placeholder: "_resized" }),
  ], { resultKind: "files" }),
  "batch-convert": multiFileContract(IMAGE_FILTER, "Convert batch", [
    sel("format", "Target format", ["png", "jpg", "webp"], { defaultValue: "webp" }),
    QUALITY(85),
  ], { resultKind: "files" }),
  "batch-compress": multiFileContract(IMAGE_FILTER, "Compress batch", [QUALITY(78)], { resultKind: "files" }),
  "batch-rotate": multiFileContract(IMAGE_FILTER, "Rotate batch", [
    seg("angle", "Angle", [["90", "90°"], ["180", "180°"], ["270", "270°"]], { defaultValue: "90" }),
  ], { resultKind: "files" }),
  "batch-crop": multiFileContract(IMAGE_FILTER, "Crop batch", [
    sel("aspect_ratio", "Aspect ratio", ["1:1", "16:9", "4:3", "3:2", "9:16"], { defaultValue: "1:1" }),
  ], { resultKind: "files" }),
  "image-watermark": photo("Add watermark", [
    txt("text", "Text", { placeholder: "rustyKit", required: true }),
    sel("position", "Position", ["bottom-right", "bottom-left", "top-right", "top-left", "center"], { defaultValue: "bottom-right" }),
    chk("tile", "Tile across image"),
  ]),
  "add-caption": photo("Add caption", [
    txt("caption", "Caption", { placeholder: "Caption text", required: true }),
    sel("position", "Position", ["bottom", "top", "center"], { defaultValue: "bottom" }),
  ]),
  "add-text-to-image": photo("Add text", [
    txt("text", "Text", { placeholder: "Text overlay", required: true }),
    num("x", "X position", { placeholder: "Auto" }),
    num("y", "Y position", { placeholder: "Auto" }),
    chk("shadow", "Text shadow", true),
  ]),
  "meme-generator": photo("Generate meme", [
    txt("top_text", "Top text", { placeholder: "TOP TEXT" }),
    txt("bottom_text", "Bottom text", { placeholder: "BOTTOM TEXT" }),
  ]),
  "image-redact": photo("Redact image", [    sel("method", "Method", [["black", "Black box"], ["blur", "Blur"], ["pixelate", "Pixelate"]], { defaultValue: "black" }),
    clr("color", "Box color", { placeholder: "#000000", showIf: (v) => v.method === "black" }),
    num("block_size", "Pixel size", { defaultValue: 14, min: 2, max: 80, showIf: (v) => v.method === "pixelate" }),
    num("x", "X", { placeholder: "Auto" }),
    num("y", "Y", { placeholder: "Auto" }),
    num("width", "Width", { placeholder: "Half image" }),
    num("height", "Height", { placeholder: "Half image" }),
  ]),
  "image-pixelate": photo("Pixelate image", [
    num("block_size", "Pixel block", { defaultValue: 12, min: 2, max: 128 }),
    num("x", "X", { placeholder: "0" }),
    num("y", "Y", { placeholder: "0" }),
    num("width", "Width", { placeholder: "Full width" }),
    num("height", "Height", { placeholder: "Full height" }),
  ]),
  "image-filters": photo("Apply filter", [
    sel("preset", "Preset", [["vintage", "Vintage"], ["noir", "Noir"], ["vivid", "Vivid"], ["cool", "Cool"], ["warm", "Warm"]], { defaultValue: "vintage" }),
    rng("brightness", "Brightness", -1, 1, { defaultValue: 0, step: 0.05 }),
    rng("contrast", "Contrast", -0.9, 0.9, { defaultValue: 0, step: 0.05 }),
    rng("saturation", "Saturation", 0, 3, { defaultValue: 1, step: 0.05 }),
  ]),
  "image-effects": photo("Apply effect", [
    sel("effect", "Effect", [["vignette", "Vignette"], ["grain", "Film grain"], ["sketch", "Sketch"], ["emboss", "Emboss"], ["edges", "Edge detection"], ["halftone", "Halftone"], ["solarize", "Solarize"], ["pixelate", "Pixelate"], ["glow", "Glow"]], { defaultValue: "vignette" }),
    rng("strength", "Strength", 0, 1, { defaultValue: 0.7, step: 0.05, showIf: (v) => v.effect === "vignette" }),
    rng("radius", "Radius", 0, 1, { defaultValue: 0.45, step: 0.05, showIf: (v) => v.effect === "vignette" }),
    rng("amount", "Grain amount", 0, 100, { defaultValue: 22, showIf: (v) => v.effect === "grain" }),
    rng("sigma", "Sketch blur", 1, 20, { defaultValue: 4, showIf: (v) => v.effect === "sketch" }),
    num("dot_spacing", "Halftone spacing", { defaultValue: 8, min: 2, max: 64, unit: "px", showIf: (v) => v.effect === "halftone" }),
    rng("threshold", "Threshold", 0, 255, { defaultValue: 128, showIf: (v) => v.effect === "solarize" }),
    num("block_size", "Pixel block", { defaultValue: 12, min: 2, max: 128, showIf: (v) => v.effect === "pixelate" }),
  ]),
  "photo-editor": photo("Apply edits", [
    rng("brightness", "Brightness", -1, 1, { defaultValue: 0, step: 0.05 }),
    rng("contrast", "Contrast", -0.9, 0.9, { defaultValue: 0, step: 0.05 }),
    rng("saturation", "Saturation", 0, 3, { defaultValue: 1, step: 0.05 }),
    rng("gamma", "Gamma", 0.1, 3, { defaultValue: 1, step: 0.01 }),
    num("rotate", "Rotate", { placeholder: "0", unit: "°" }),
    chk("flip_horizontal", "Flip horizontally"),
    chk("flip_vertical", "Flip vertically"),
    sel("filter", "Filter", [["none", "None"], ["grayscale", "Grayscale"], ["sepia", "Sepia"], ["invert", "Invert"], ["sketch", "Sketch"], ["vignette", "Vignette"]], { defaultValue: "none" }),
    txt("text", "Text overlay", { placeholder: "Optional" }),
  ]),
  "photo-to-sketch": photo("Sketch image", [rng("sigma", "Line strength", 1, 20, { defaultValue: 4 })]),
  "sepia-filter": photo("Apply sepia", [rng("intensity", "Intensity", 0, 1, { defaultValue: 1, step: 0.05 })]),
  "grayscale-image": photo("Convert to grayscale"),
  "invert-image": photo("Invert colors"),
  "emboss-image": photo("Emboss image"),
  "edge-detection": photo("Detect edges"),
  "duotone-generator": photo("Apply duotone", [
    clr("shadow_color", "Shadow color", { defaultValue: "#12194a" }),
    clr("highlight_color", "Highlight color", { defaultValue: "#f472b6" }),
  ]),
  "posterize-image": photo("Posterize image", [rng("levels", "Color levels", 2, 32, { defaultValue: 4 })]),
  "threshold-image": photo("Threshold image", [rng("threshold", "Cutoff", 0, 255, { defaultValue: 128 })]),
  "halftone-generator": photo("Halftone image", [
    num("dot_spacing", "Dot spacing", { defaultValue: 8, min: 2, max: 64, unit: "px" }),
    clr("dot_color", "Dot color", { placeholder: "#0f172a" }),
    clr("bg_color", "Background", { placeholder: "#ffffff" }),
  ]),
  "pixel-art-maker": photo("Make pixel art", [
    num("pixel_size", "Pixel size", { defaultValue: 8, min: 2, max: 128 }),
    rng("levels", "Palette levels", 2, 32, { defaultValue: 6 }),
  ]),
  "colorize-image": photo("Colorize image", [
    clr("color", "Tint color", { placeholder: "#3b82f6" }),
    rng("strength", "Strength", 0, 1, { defaultValue: 0.75, step: 0.05 }),
  ]),
  "vignette-effect": photo("Add vignette", [
    rng("strength", "Strength", 0, 1, { defaultValue: 0.7, step: 0.05 }),
    rng("radius", "Radius", 0, 1, { defaultValue: 0.45, step: 0.05 }),
  ]),
  "film-grain": photo("Add film grain", [
    rng("amount", "Grain amount", 0, 100, { defaultValue: 22 }),
    chk("monochrome", "Monochrome grain", true),
  ]),
  "blur-image": photo("Blur image", [rng("sigma", "Blur radius", 0.1, 60, { defaultValue: 3, step: 0.1 })]),
  "sharpen-image": photo("Sharpen image", [
    rng("sigma", "Sharpen amount", 0.3, 10, { defaultValue: 1.5, step: 0.1 }),
    num("threshold", "Detail threshold", { defaultValue: 5, min: 0, max: 255 }),
  ]),
  "gamma-correction": photo("Correct gamma", [rng("gamma", "Gamma", 0.1, 3, { defaultValue: 1.4, step: 0.01 })]),
  "hue-shift": photo("Shift hue", [rng("degrees", "Hue shift", 0, 360, { defaultValue: 90, unit: "°" })]),
  "solarize-image": photo("Solarize image", [rng("threshold", "Threshold", 0, 255, { defaultValue: 128 })]),
  "image-color-blindness": photo("Simulate color blindness", [
    sel("type", "Type", ["protanopia", "deuteranopia", "tritanopia", "achromatopsia"], { defaultValue: "deuteranopia" }),
  ]),
  "color-blindness-simulator": photo("Compare color blindness", [
    sel("type", "Type", [["", "All four"], "protanopia", "deuteranopia", "tritanopia", "achromatopsia"], { defaultValue: "" }),
  ]),
  "remove-background": photo("Remove background", [
    clr("target_color", "Key color", { placeholder: "Auto (corner sample)" }),
    clr("bg_color", "Replacement background", { placeholder: "Transparent" }),
  ]),
  "remove-white-background": photo("Remove white background"),
  "signature-extractor": photo("Extract signature", [
    clr("ink_color", "Ink color", { placeholder: "#000000" }),
    num("color", "Color tolerance", { placeholder: "Default" }),
  ]),
  "green-screen-remover": photo("Remove green screen", [
    clr("key_color", "Key color", { placeholder: "#00ff00" }),
    num("screen", "Tolerance", { placeholder: "Default" }),
  ]),
  "screenshot-studio": photo("Frame screenshot", [
    num("padding", "Padding", { defaultValue: 64, min: 0, max: 300, unit: "px" }),
    num("radius", "Corner radius", { defaultValue: 16, min: 0, max: 80, unit: "px" }),
    clr("color1", "Background start", { placeholder: "#6366f1" }),
    clr("color2", "Background end", { placeholder: "#ec4899" }),
  ]),
  "browser-mockup": photo("Browser mockup", mockupFields("https://rustykit.dev")),
  "macos-window-frame": photo("macOS window", mockupFields("RustyKit")),
  "windows-window-frame": photo("Windows window", mockupFields("RustyKit")),
  "phone-mockup": photo("Phone mockup", mockupFields("RustyKit")),
  "laptop-mockup": photo("Laptop mockup", mockupFields("RustyKit")),
  "og-image-maker": file(PHOTO_FILTER, "Create OG image", socialFields("1200x630"), { resultKind: "image", inputOptional: true }),
  "social-image-maker": file(PHOTO_FILTER, "Create social image", socialFields("1200x630"), { resultKind: "image", inputOptional: true }),
  "youtube-thumbnail-image": file(PHOTO_FILTER, "Create thumbnail", socialFields("1280x720"), { resultKind: "image", inputOptional: true }),
  "social-image-resizer": photo("Resize for social", socialFields("1080x1080")),
  "instagram-post-image": file(PHOTO_FILTER, "Create post", socialFields("1080x1080"), { resultKind: "image", inputOptional: true }),
  "instagram-story-image": file(PHOTO_FILTER, "Create story", socialFields("1080x1920"), { resultKind: "image", inputOptional: true }),
  "x-post-image": file(PHOTO_FILTER, "Create post image", socialFields("1200x675"), { resultKind: "image", inputOptional: true }),
  "x-header-image": file(PHOTO_FILTER, "Create header", socialFields("1500x500"), { resultKind: "image", inputOptional: true }),
  "linkedin-post-image": file(PHOTO_FILTER, "Create post", socialFields("1200x627"), { resultKind: "image", inputOptional: true }),
  "linkedin-banner-image": file(PHOTO_FILTER, "Create banner", socialFields("1584x396"), { resultKind: "image", inputOptional: true }),
  "youtube-banner-image": file(PHOTO_FILTER, "Create banner", socialFields("2560x1440"), { resultKind: "image", inputOptional: true }),
  "profile-picture-maker": file(PHOTO_FILTER, "Create avatar", [
    txt("initials", "Initials", { placeholder: "RK", helper: "Used when no photo is selected." }),
    num("size", "Size", { defaultValue: 800, min: 64, max: 2048, unit: "px" }),
    clr("color1", "Gradient start", { placeholder: "#3b82f6" }),
    clr("color2", "Gradient end", { placeholder: "#8b5cf6" }),
  ], { resultKind: "image", inputOptional: true, inputLabel: "Photo (optional)" }),
  "favicon-generator": photo("Generate favicons", [
    txt("app_name", "App name", { placeholder: "rustyKit" }),
  ], { resultKind: "files" }),
  "app-icon-generator": photo("Generate app icons", [], { resultKind: "files" }),
  "image-to-ico": photo("Convert to ICO", [], { outputExt: "ico" }),
  "text-favicon": {
    input: "none",
    action: "Generate favicon",
    fields: [
      txt("text", "Letters", { defaultValue: "RK" }),
      num("size", "Size", { defaultValue: 256, min: 16, max: 1024, unit: "px" }),
      clr("color", "Background", { placeholder: "#e85d2a" }),
      sel("shape", "Shape", ["rounded", "circle", "square"], { defaultValue: "rounded" }),
    ],
    resultKind: "image",
    outputExt: "png",
  },
  "placeholder-image": {
    input: "none",
    action: "Generate placeholder",
    fields: [
      num("width", "Width", { defaultValue: 800, min: 16, max: 4096, unit: "px" }),
      num("height", "Height", { defaultValue: 600, min: 16, max: 4096, unit: "px" }),
      txt("text", "Label", { placeholder: "800x600" }),
      clr("bg_color", "Background", { placeholder: "#cbd5e1" }),
      clr("text_color", "Text color", { placeholder: "#334155" }),
      sel("format", "Format", ["png", "svg"], { defaultValue: "png" }),
    ],
    resultKind: "image",
  },
  "background-generator": {
    input: "none",
    action: "Generate background",
    fields: [
      num("width", "Width", { defaultValue: 1920, min: 16, max: 4096 }),
      num("height", "Height", { defaultValue: 1080, min: 16, max: 4096 }),
      sel("type", "Style", [["linear", "Linear gradient"], ["radial", "Radial glow"], ["solid", "Solid"]], { defaultValue: "linear" }),
      clr("color1", "Color one", { placeholder: "#0f172a" }),
      clr("color2", "Color two", { placeholder: "#4f46e5" }),
    ],
    resultKind: "image",
  },
  "mesh-gradient-generator": {
    input: "none",
    action: "Generate mesh gradient",
    fields: [
      num("width", "Width", { defaultValue: 1600, min: 16, max: 4096 }),
      num("height", "Height", { defaultValue: 900, min: 16, max: 4096 }),
    ],
    resultKind: "image",
  },
  "pattern-generator": patternContract("Generate pattern"),
  "css-pattern-generator": patternContract("Generate CSS pattern"),
  "noise-texture-generator": {
    input: "none",
    action: "Generate noise",
    fields: [
      num("width", "Width", { defaultValue: 1600, min: 16, max: 4096 }),
      num("height", "Height", { defaultValue: 900, min: 16, max: 4096 }),
      chk("monochrome", "Monochrome", true),
    ],
    resultKind: "image",
  },
  "code-to-image": {
    input: "text",
    textParamKey: "code",
    textPlaceholder: 'fn main() {\n    println!("Hello rustyKit");\n}',
    action: "Render code",
    fields: [
      txt("title", "File name", { defaultValue: "snippet.rs" }),
      sel("theme", "Theme", [["dracula", "Dracula"], ["github-light", "GitHub light"]], { defaultValue: "dracula" }),
      num("padding", "Padding", { defaultValue: 48, min: 0, unit: "px" }),
      chk("line_numbers", "Line numbers", true),
    ],
    resultKind: "image",
    example: { label: "Rust sample", value: 'fn main() {\n    let kit = "rustyKit";\n    println!("{kit} runs offline");\n}' },
  },
  "svg-to-png": {
    input: "text",
    textParamKey: "svg",
    textPlaceholder: '<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128"><circle cx="64" cy="64" r="60" fill="#E85D2A"/></svg>',
    action: "Render PNG",
    fields: [
      num("width", "Width", { defaultValue: 512, min: 1, max: 8192, unit: "px" }),
      num("height", "Height", { defaultValue: 512, min: 1, max: 8192, unit: "px" }),
      clr("bg_color", "Background", { placeholder: "Transparent" }),
    ],
    resultKind: "image",
    example: { label: "Orange dot", value: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><rect width="128" height="128" rx="24" fill="#141416"/><circle cx="64" cy="64" r="34" fill="#E85D2A"/></svg>' },
  },

  /* ---------------------------- Barcodes --------------------------------- */
  "qr-generator": {
    input: "text",
    textParamKey: "data",
    textPlaceholder: "URL or text to encode…",
    action: "Generate QR code",
    fields: [],
    resultKind: "image",
    example: { label: "rustyKit URL", value: "https://rustykit.dev" },
  },
  "barcode-generator": {
    input: "text",
    textParamKey: "data",
    textPlaceholder: "Enter the value to encode…",
    action: "Generate barcode",
    fields: [sel("format", "Symbology", ["code128", "code39", "itf"], { defaultValue: "code128" })],
    resultKind: "image",
    example: { label: "Sample code", value: "RUSTYKIT-2026" },
  },
  "ean-barcode": {
    input: "text",
    textParamKey: "data",
    textPlaceholder: "12 or 13 digits",
    action: "Generate EAN",
    fields: [],
    resultKind: "image",
    example: { label: "Sample EAN", value: "5901234123457" },
  },
  "upc-barcode": {
    input: "text",
    textParamKey: "data",
    textPlaceholder: "11 or 12 digits",
    action: "Generate UPC",
    fields: [],
    resultKind: "image",
    example: { label: "Sample UPC", value: "036000291452" },
  },
  "qr-scanner": file(IMAGE_FILTER, "Scan QR code", [], { resultKind: "keyvalue" }),
  "wifi-qr": {
    input: "none",
    action: "Generate Wi-Fi QR",
    fields: [
      txt("ssid", "Network name", { placeholder: "MyWiFi", required: true }),
      pw("password", "Password", { placeholder: "Optional" }),
      sel("encryption", "Security", ["WPA", "WEP", "nopass"], { defaultValue: "WPA" }),
      chk("hidden", "Hidden network"),
    ],
    resultKind: "image",
  },
  "vcard-qr": {
    input: "none",
    action: "Generate contact QR",
    fields: [
      txt("full_name", "Full name", { placeholder: "Ada Lovelace", required: true }),
      txt("phone", "Phone", { placeholder: "+1 555 0100" }),
      txt("email", "Email", { placeholder: "ada@example.com" }),
      txt("company", "Company", { placeholder: "Optional" }),
      txt("title", "Job title", { placeholder: "Optional" }),
      txt("website", "Website", { placeholder: "https://example.com" }),
    ],
    resultKind: "image",
  },

  /* ------------------------------ CAD ------------------------------------ */
  "dxf-viewer": file(DXF_FILTER, "Render DXF", [
    num("width", "Width", { defaultValue: 1600, min: 64, unit: "px" }),
    num("height", "Height", { defaultValue: 1200, min: 64, unit: "px" }),
    clr("background", "Background", { placeholder: "#ffffff" }),
  ], { resultKind: "image" }),
  "dxf-to-pdf": file(DXF_FILTER, "Convert DXF to PDF", [
    sel("page_size", "Page size", ["A4", "LETTER", "A3"], { defaultValue: "A4" }),
    num("margin_pt", "Margin", { defaultValue: 24, min: 0, unit: "pt" }),
  ], { resultKind: "pdf", outputExt: "pdf" }),
};

function formBusiness(action: string): ToolContract {
  const mode = action.toLowerCase().replace(/^generate /, "").replace(/ /g, "-");
  return {
    input: "none",
    action,
    fields: BUSINESS_FIELDS(mode),
    resultKind: "pdf",
    outputExt: "pdf",
    note: "Line items are required for a useful document; an empty one is added otherwise.",
  };
}

function mockupFields(title: string): FieldSpec[] {
  return [
    txt("title", "Window title", { defaultValue: title }),
    num("padding", "Backdrop padding", { defaultValue: 56, min: 0, max: 300, unit: "px" }),
    chk("dark", "Dark chrome", true),
    clr("color1", "Backdrop start", { placeholder: "#0f172a" }),
    clr("color2", "Backdrop end", { placeholder: "#312e81" }),
  ];
}

function socialFields(size: string): FieldSpec[] {
  return [
    txt("title", "Headline", { placeholder: "Shipping offline tools", required: true }),
    txt("subtitle", "Subtitle", { placeholder: "547 utilities in one app" }),
    txt("description", "Supporting line", { placeholder: "Optional" }),
    txt("initials", "Initials", { placeholder: "RK" }),
    txt("size", "Size", { defaultValue: size, placeholder: `${size}`, helper: "WidthxHeight. Empty uses the platform preset." }),
    clr("color1", "Background start", { placeholder: "#0f172a" }),
    clr("color2", "Background end", { placeholder: "#4f46e5" }),
  ];
}

function patternContract(action: string): ToolContract {
  return {
    input: "none",
    action,
    fields: [
      sel("pattern", "Pattern", [["dots", "Dots"], ["grid", "Grid"], ["stripes", "Stripes"], ["waves", "Waves"]], { defaultValue: "dots" }),
      num("width", "Width", { defaultValue: 1600, min: 16, max: 4096 }),
      num("height", "Height", { defaultValue: 900, min: 16, max: 4096 }),
      num("size", "Pattern size", { defaultValue: 24, min: 2, max: 200, unit: "px" }),
      num("spacing", "Spacing", { defaultValue: 24, min: 0, max: 200, unit: "px" }),
    ],
    resultKind: "image",
  };
}
