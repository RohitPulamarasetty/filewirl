// A small static server that behaves like the production hosting for the
// built site: vercel.json headers on every response, cleanUrls (a ".html" path
// answers 308 to the clean path), and 404.html with status 404 for unknown
// paths. Responses are Brotli-compressed when the client accepts it, as on
// production. Used by the audit scripts; the only thing it cannot reproduce is
// the hosting platform itself, so the 404 route is also checked on a preview.
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { brotliCompressSync } from "node:zlib";
import { extname, join, resolve, sep } from "node:path";

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".webp": "image/webp",
  ".woff2": "font/woff2",
  ".ico": "image/x-icon",
  ".webmanifest": "application/manifest+json",
  ".txt": "text/plain; charset=utf-8",
  ".xml": "application/xml; charset=utf-8",
  ".pdf": "application/pdf",
  ".sh": "text/plain; charset=utf-8",
};

export async function serveBuild(root, webRoot, { compress = true } = {}) {
  const vercel = JSON.parse(await readFile(join(webRoot, "vercel.json"), "utf8"));
  const headersFor = (pathname) => {
    const out = {};
    for (const rule of vercel.headers) {
      const re = new RegExp(`^${rule.source}$`);
      if (re.test(pathname)) for (const h of rule.headers) out[h.key] = h.value;
    }
    return out;
  };
  const sendFile = async (req, res, file, status, pathname) => {
    let body = await readFile(file);
    const type = types[extname(file)] || "application/octet-stream";
    const headers = { ...headersFor(pathname), "Content-Type": type };
    if (compress && /^(text|application\/(json|xml)|image\/svg)/.test(type) && /\bbr\b/.test(req.headers["accept-encoding"] || "")) {
      body = brotliCompressSync(body);
      headers["Content-Encoding"] = "br";
      headers.Vary = "Accept-Encoding";
    }
    headers["Content-Length"] = body.length;
    res.writeHead(status, headers);
    res.end(req.method === "HEAD" ? undefined : body);
  };
  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url, "http://x");
      let pathname;
      try {
        pathname = decodeURIComponent(url.pathname);
      } catch {
        return await sendFile(req, res, join(root, "404.html"), 404, "/404"); // malformed %-encoding
      }
      if (/\.html$/.test(pathname)) {
        res.writeHead(308, { Location: (pathname === "/index.html" ? "/" : pathname.slice(0, -5)) + url.search });
        return res.end();
      }
      if (pathname.length > 1 && pathname.endsWith("/")) {
        res.writeHead(308, { Location: pathname.slice(0, -1) + url.search });
        return res.end();
      }
      const file = resolve(root, "." + (pathname === "/" ? "/index.html" : extname(pathname) ? pathname : `${pathname}.html`));
      let ok = file.startsWith(root + sep) && pathname !== "/404";
      if (ok) ok = await stat(file).then((s) => s.isFile(), () => false);
      if (ok) return await sendFile(req, res, file, 200, pathname);
      return await sendFile(req, res, join(root, "404.html"), 404, pathname);
    } catch (e) {
      res.writeHead(500);
      res.end(String(e));
    }
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { server, base: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}
