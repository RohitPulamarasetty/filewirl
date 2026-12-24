/**
 * The family a tool is listed under. The registry's own `category` also decides
 * which workspace runs a tool, and several PDF tools share the document
 * workspace; people still look for them under PDF.
 */
import registry from "./toolRegistry.json";
type Listed = { id: string; category?: string };
export const shelfOf = (tool: Listed): string => (tool.id.startsWith("pdf-") || tool.id === "ocr" ? "pdf" : tool.category ?? "images");
const shelves = new Map(registry.map((tool) => [tool.id, shelfOf(tool)]));
/** By operation id, for History and other places that only keep the id. */
export const shelfOfId = (id: string): string => shelves.get(id) ?? "images";
