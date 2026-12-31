/** What the engine accepts (crates/core/src/types.rs). A check there fails if they differ. */
export const MAX_SIDE = 65_535;
export const MAX_BORDER = 32_767;
/** On any computer. With more memory the engine takes more, and says so in `selection`. */
export const MIN_PIXEL_LIMIT = 268_435_456;
/** One PDF page saved as a picture (crates/core/src/pdf_render.rs). */
export const MAX_PAGE_SIDE = 30_000;
export const MAX_PAGE_PIXELS = 200_000_000;
