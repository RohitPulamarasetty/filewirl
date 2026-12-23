// Pictures prepared in the page: read, scaled, trimmed and cleaned as the
// engine would clean them.
const MAX_EDGE = 1600;
const MAX_DATA = 1_500_000;

function canvasOf(width: number, height: number) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

/** A PNG, JPEG or WebP file as a data URL small enough to send. */
export async function readPicture(file: File): Promise<string> {
  if (!["image/png", "image/jpeg", "image/webp"].includes(file.type)) throw Error("Choose a PNG, JPEG or WebP picture.");
  if (file.size > 30 * 1024 * 1024) throw Error("Choose a picture under 30 MB.");
  const url = URL.createObjectURL(file);
  try {
    const image = new Image();
    await new Promise((done, failed) => {
      image.onload = done;
      image.onerror = () => failed(Error("This picture couldn't be read."));
      // The content policy allows data URLs, not blob URLs.
      const reader = new FileReader();
      reader.onload = () => (image.src = String(reader.result));
      reader.onerror = () => failed(Error("This picture couldn't be read."));
      reader.readAsDataURL(file);
    });
    for (let edge = MAX_EDGE; ; edge = Math.round(edge / 2)) {
      const scale = Math.min(1, edge / Math.max(image.naturalWidth, image.naturalHeight));
      const canvas = canvasOf(Math.max(1, Math.round(image.naturalWidth * scale)), Math.max(1, Math.round(image.naturalHeight * scale)));
      canvas.getContext("2d")!.drawImage(image, 0, 0, canvas.width, canvas.height);
      let data = canvas.toDataURL("image/png");
      // A photograph is far smaller as JPEG; it has no transparency to lose.
      if (data.length > MAX_DATA && file.type === "image/jpeg") data = canvas.toDataURL("image/jpeg", 0.9);
      if (data.length <= MAX_DATA || edge <= 200) return data;
    }
  } finally {
    URL.revokeObjectURL(url);
  }
}

/** The inked part of a canvas as a PNG, or null when it is blank. */
export function trimmed(canvas: HTMLCanvasElement): string | null {
  const { width, height } = canvas;
  const data = canvas.getContext("2d")!.getImageData(0, 0, width, height).data;
  let left = width, top = height, right = -1, bottom = -1;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++)
      if (data[(y * width + x) * 4 + 3] > 8) {
        left = Math.min(left, x);
        right = Math.max(right, x);
        top = Math.min(top, y);
        bottom = Math.max(bottom, y);
      }
  if (right < 0) return null;
  const cut = canvasOf(right - left + 9, bottom - top + 9);
  cut.getContext("2d")!.drawImage(canvas, 4 - left, 4 - top);
  return cut.toDataURL("image/png");
}

export function pictureSize(url: string): Promise<{ width: number; height: number }> {
  return new Promise((done) => {
    const image = new Image();
    image.onload = () => done({ width: image.naturalWidth, height: image.naturalHeight });
    image.onerror = () => done({ width: 3, height: 1 });
    image.src = url;
  });
}

/** Shows what the engine will do with "remove white" and an ink colour. */
export async function cleaned(url: string, removeWhite: boolean, ink: string | null): Promise<string> {
  if (!removeWhite && !ink) return url;
  const size = await pictureSize(url);
  const canvas = canvasOf(size.width, size.height);
  const ctx = canvas.getContext("2d")!;
  const image = new Image();
  image.src = url;
  await image.decode();
  ctx.drawImage(image, 0, 0);
  const pixels = ctx.getImageData(0, 0, canvas.width, canvas.height);
  const d = pixels.data;
  const rgb = ink ? [1, 3, 5].map((i) => parseInt(ink.slice(i, i + 2), 16)) : null;
  for (let i = 0; i < d.length; i += 4) {
    if (removeWhite) {
      const darkest = Math.min(d[i], d[i + 1], d[i + 2]);
      if (darkest >= 200) d[i + 3] = (d[i + 3] * Math.max(0, 235 - darkest)) / 35;
    }
    if (rgb) [d[i], d[i + 1], d[i + 2]] = rgb;
  }
  ctx.putImageData(pixels, 0, 0);
  return canvas.toDataURL("image/png");
}
