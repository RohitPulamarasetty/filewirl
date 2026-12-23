// Lettering for typed signatures. Only fonts this computer has are offered;
// none are bundled, and the result is a picture, so the PDF looks the same
// everywhere.
export type SignatureFont = { id: string; name: string; family: string; style: string };

const candidates: { id: string; name: string; families: string[]; generic: string }[] = [
  { id: "script", name: "Script", families: ["Snell Roundhand", "Segoe Script", "Z003", "URW Chancery L"], generic: "cursive" },
  { id: "hand", name: "Handwritten", families: ["Bradley Hand", "Ink Free", "Purisa"], generic: "cursive" },
  { id: "casual", name: "Casual", families: ["Noteworthy", "Segoe Print", "Comic Neue"], generic: "cursive" },
  { id: "flowing", name: "Flowing", families: ["Savoye LET", "Lucida Handwriting", "Brush Script MT", "Apple Chancery"], generic: "cursive" },
];

export function signatureFonts(): SignatureFont[] {
  const ctx = document.createElement("canvas").getContext("2d")!;
  const width = (family: string) => {
    ctx.font = `72px ${family}`;
    return ctx.measureText("Signature Qgy").width;
  };
  // A missing font measures exactly like the fallback, whichever that is.
  const installed = (name: string) => ["monospace", "serif"].every((fallback) => width(`"${name}", ${fallback}`) !== width(fallback));
  const found = candidates.flatMap(({ id, name, families, generic }) => {
    const family = families.find(installed);
    return family ? [{ id, name, family: `"${family}", ${generic}`, style: "normal" }] : [];
  });
  return [...found, { id: "formal", name: "Formal italic", family: "Georgia, serif", style: "italic" }];
}
