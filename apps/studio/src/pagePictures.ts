import { invoke } from "@tauri-apps/api/core";

/** Pictures of document pages: drawn on request, newest needs first, and kept
 *  only while they fit a fixed amount of memory. */
export type PageRef = { id: string; page: number };
type Picture = { page: number; picture: string };
export type Draw = (id: string, pages: number[], maxEdge: number, password: string) => Promise<Picture[]>;

/** The sizes pages are drawn at. A few fixed steps let views share pictures. */
export const edges = [240, 480, 900, 1400, 2048] as const;
/** The smallest step that covers `pixels`. */
export const edgeFor = (pixels: number) => edges.find((e) => e >= pixels * 0.9) ?? edges[edges.length - 1];

/** Characters of picture kept across all views, about as many bytes. */
export const cacheLimit = 48 * 1024 * 1024;
/** The app draws two requests at once; each asks for a few pages. */
const lanes = 2;
const perRequest = 4;

const draw: Draw = (id, pages, maxEdge, password) => invoke("document_pages", { id, pages, maxEdge, password: password || null });

export class PageStore {
  /** `id:page` to its pictures by size; an empty string is a page that failed. */
  #kept = new Map<string, { edge: number; picture: string }>();
  #size = 0;
  #views = new Set<PageView>();
  #busy = 0;
  #drawing = new Set<string>();
  constructor(private readonly draw: Draw, private readonly limit = cacheLimit, private readonly pause = 120) {}

  static key = (id: string, page: number) => `${id}:${page}`;
  get size() { return this.#size; }
  peek(id: string, page: number) { return this.#kept.get(PageStore.key(id, page)); }

  keep(id: string, page: number, edge: number, picture: string) {
    const key = PageStore.key(id, page), old = this.#kept.get(key);
    if (old) { this.#size -= old.picture.length; this.#kept.delete(key); }
    this.#kept.set(key, { edge, picture });
    this.#size += picture.length;
    if (this.#size <= this.limit) return;
    // Pages on show stay, whatever they weigh.
    const shown = new Set([...this.#views].flatMap((v) => v.shown.map((p) => PageStore.key(p.id, p.page))));
    for (const [other, entry] of this.#kept) {
      if (this.#size <= this.limit) break;
      if (other === key || shown.has(other)) continue;
      this.#kept.delete(other);
      this.#size -= entry.picture.length;
    }
  }
  /** Marks a picture as used, so it is dropped later than the others. */
  touch(id: string, page: number) {
    const key = PageStore.key(id, page), entry = this.#kept.get(key);
    if (entry) { this.#kept.delete(key); this.#kept.set(key, entry); }
  }
  forget(id: string, page?: number) {
    for (const [key, entry] of this.#kept)
      if (page === undefined ? key.startsWith(`${id}:`) : key === PageStore.key(id, page)) {
        this.#kept.delete(key);
        this.#size -= entry.picture.length;
      }
  }
  add(view: PageView) { this.#views.add(view); }
  remove(view: PageView) { this.#views.delete(view); }

  /** The next few pages of one document and size that a view still needs. */
  #next() {
    for (const view of this.#views) {
      const missing = view.wanted.filter((p) => {
        const got = this.peek(p.id, p.page);
        return !this.#drawing.has(PageStore.key(p.id, p.page)) && (!got || (got.picture !== "" && got.edge < p.edge));
      });
      const first = missing[0];
      if (first) return { view, id: first.id, edge: first.edge, pages: [...new Set(missing.filter((p) => p.id === first.id && p.edge === first.edge).map((p) => p.page))].slice(0, perRequest) };
    }
    return null;
  }
  run() {
    while (this.#busy < lanes) {
      const next = this.#next();
      if (!next) return;
      this.#busy++;
      void this.#fetch(next).finally(() => { this.#busy--; this.run(); });
    }
  }
  async #fetch({ view, id, edge, pages }: { view: PageView; id: string; edge: number; pages: number[] }) {
    const keys = pages.map((p) => PageStore.key(id, p));
    keys.forEach((k) => this.#drawing.add(k));
    const tell = () => this.#views.forEach((v) => v.changed());
    // A short reply is normal. One with none of these pages is a failure: asking
    // again at once would never end and would freeze the window.
    const ask = async (list: number[]) => {
      const drawn = ((await this.draw(id, list, edge, view.password(id))) ?? []).filter((p) => list.includes(p.page));
      if (!drawn.length) throw new Error("No page was drawn.");
      return drawn;
    };
    try {
      const drawn = await ask(pages);
      for (const { page, picture } of drawn) this.keep(id, page, edge, picture);
    } catch (e) {
      if (String(e).includes("still drawing")) await new Promise((r) => setTimeout(r, this.pause));
      else if (pages.length > 1) {
        // One bad page must not blank the others.
        for (const page of pages) {
          if (!view.wanted.some((w) => w.id === id && w.page === page)) continue;
          const one = await ask([page]).catch((e) => (String(e).includes("still drawing") ? null : []));
          if (one) this.keep(id, page, edge, one[0]?.picture ?? this.peek(id, page)?.picture ?? "");
        }
      } else this.keep(id, pages[0], edge, this.peek(id, pages[0])?.picture ?? "");
    } finally {
      keys.forEach((k) => this.#drawing.delete(k));
      tell();
    }
  }
}

/** What one view shows and needs next. Asking again replaces what it asked for,
 *  so pages scrolled past are never drawn. */
export class PageView {
  wanted: (PageRef & { edge: number })[] = [];
  shown: PageRef[] = [];
  constructor(private readonly store: PageStore, readonly changed: () => void, readonly password: (id: string) => string = () => "") { store.add(this); }
  want(shown: PageRef[], pages: (PageRef & { edge: number })[]) {
    this.shown = shown;
    this.wanted = pages.filter((p) => p.id);
    for (const p of shown) this.store.touch(p.id, p.page);
    this.store.run();
  }
  picture(id: string, page: number) { return this.store.peek(id, page)?.picture; }
  retry(id: string, page: number) { this.store.forget(id, page); this.store.run(); }
  close() { this.wanted = []; this.shown = []; this.store.remove(this); }
}

export const pageStore = new PageStore(draw);
