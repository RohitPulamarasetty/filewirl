export const minPreviewZoom = 1;
export const maxPreviewZoom = 800;

export function clampPreviewZoom(percent: number) {
  return Math.round(Math.max(minPreviewZoom, Math.min(maxPreviewZoom, percent)));
}
