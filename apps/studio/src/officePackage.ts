import JSZip from "jszip";

/** Check the package before handing it to a layout renderer with opaque ZIP errors. */
export async function validateOfficePackage(bytes: ArrayBuffer, format: string): Promise<void> {
  const part = format === "docx" || format === "docm" ? "word/document.xml" : "ppt/presentation.xml";
  try {
    const zip = await JSZip.loadAsync(bytes, { checkCRC32: true });
    if (!zip.file("[Content_Types].xml") || !zip.file(part)) throw new Error("missing Office parts");
  } catch {
    throw new Error(`This ${format.toUpperCase()} file does not contain a readable Office document. The file may be damaged or have the wrong extension.`);
  }
}
