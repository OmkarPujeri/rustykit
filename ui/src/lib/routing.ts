import type { Category } from "../types/rustykit";

export type Route =
  | { kind: "home" }
  | { kind: "tool"; slug: string }
  | { kind: "category"; category: Category }
  | { kind: "pipeline" };

const CATEGORY_SET = new Set<string>([
  "Images", "Pdf", "Data", "Developer", "Text", "Design", "Files",
  "Utilities", "Business", "Social", "Security", "Media",
]);

export function parseRoute(hash: string): Route {
  const clean = hash.replace(/^#\/?/, "");
  const parts = clean.split("/").filter(Boolean);

  if (parts.length === 0) return { kind: "home" };
  if (parts[0] === "pipeline") return { kind: "pipeline" };
  if (parts[0] === "tool" && parts[1]) {
    return { kind: "tool", slug: decodeURIComponent(parts[1]) };
  }
  if (parts[0] === "cat" && parts[1]) {
    const category = decodeURIComponent(parts[1]);
    if (CATEGORY_SET.has(category)) {
      return { kind: "category", category: category as Category };
    }
  }
  return { kind: "home" };
}

export function routeHash(route: Route): string {
  switch (route.kind) {
    case "tool":
      return `#/tool/${encodeURIComponent(route.slug)}`;
    case "category":
      return `#/cat/${encodeURIComponent(route.category)}`;
    case "pipeline":
      return "#/pipeline";
    default:
      return "#/";
  }
}

export function navigate(route: Route) {
  const next = routeHash(route);
  if (window.location.hash !== next) {
    window.location.hash = next;
  }
}
