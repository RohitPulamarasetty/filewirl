import assert from "node:assert/strict";
import JSZip from "../apps/studio/node_modules/jszip/lib/index.js";
import { validateOfficePackage } from "../apps/studio/src/officePackage.ts";

const packageFor = async (part) => {
  const zip = new JSZip();
  zip.file("[Content_Types].xml", "<Types/>");
  zip.file(part, "<document/>");
  const bytes = await zip.generateAsync({ type: "arraybuffer" });
  return bytes;
};

await validateOfficePackage(await packageFor("word/document.xml"), "docx");
await validateOfficePackage(await packageFor("ppt/presentation.xml"), "pptx");
await assert.rejects(validateOfficePackage(new ArrayBuffer(5), "docx"), /does not contain a readable Office document/);
await assert.rejects(validateOfficePackage(await packageFor("word/document.xml"), "pptx"), /does not contain a readable Office document/);
console.log("Office package preview validation passed");
