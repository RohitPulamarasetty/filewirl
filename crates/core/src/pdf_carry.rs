//! Carries bookmarks, form fields, tags and layers into a document rebuilt
//! from chosen pages (merge, split and extract). Only what belongs to the
//! kept pages comes along, and what can't be carried is named in the notes.
use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat, dictionary};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const MAX_DEPTH: usize = 128;
const MAX_NODES: usize = 200_000;

/// One source that contributes pages, in output order.
pub(crate) struct Part<'a> {
    pub doc: &'a Document,
    pub name: String,
    /// Source page to the first output copy of it, in output order.
    pub pages: Vec<(ObjectId, ObjectId)>,
    /// Every source object already copied, by source id.
    pub map: HashMap<ObjectId, ObjectId>,
}

#[derive(Default)]
pub(crate) struct Choices {
    pub bookmarks: bool,
    pub bookmark_per_file: bool,
}

fn deref<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Object> {
    doc.dereference(object).ok().map(|(_, o)| o)
}
fn value<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    deref(doc, dict.get(key).ok()?)
}
fn dict<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
    value(doc, dict, key)?.as_dict().ok()
}
fn array<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> &'a [Object] {
    value(doc, dict, key)
        .and_then(|o| o.as_array().ok())
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// Copies a value and what it refers to. Pages not kept become null.
fn copy(dest: &mut Document, part: &mut Part, object: &Object, depth: usize) -> Object {
    if depth > MAX_DEPTH {
        return Object::Null;
    }
    let entries = |dest: &mut Document, part: &mut Part, source: &Dictionary| {
        let mut out = Dictionary::new();
        for (key, value) in source.iter() {
            out.set(key.clone(), copy(dest, part, value, depth + 1));
        }
        out
    };
    match object {
        Object::Reference(id) => {
            if let Some(&new) = part.map.get(id) {
                return Object::Reference(new);
            }
            let doc = part.doc;
            let Ok(target) = doc.get_object(*id) else {
                return Object::Null;
            };
            if matches!(target.type_name(), Ok(b"Catalog" | b"Pages" | b"Page")) {
                return Object::Null;
            }
            let new = dest.new_object_id();
            part.map.insert(*id, new);
            let copied = copy(dest, part, target, depth + 1);
            dest.objects.insert(new, copied);
            Object::Reference(new)
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|o| copy(dest, part, o, depth + 1))
                .collect(),
        ),
        Object::Dictionary(d) => Object::Dictionary(entries(dest, part, d)),
        Object::Stream(s) => {
            let mut out = s.clone();
            out.dict = entries(dest, part, &s.dict);
            Object::Stream(out)
        }
        other => other.clone(),
    }
}

/// Entries of a name tree, or the number tree's when `key` is `Nums`.
fn tree<'a>(
    doc: &'a Document,
    node: &'a Dictionary,
    key: &[u8],
    out: &mut Vec<(&'a Object, &'a Object)>,
    depth: usize,
) {
    if depth > 32 || out.len() > MAX_NODES {
        return;
    }
    for pair in array(doc, node, key).as_chunks::<2>().0 {
        out.push((&pair[0], &pair[1]));
    }
    for kid in array(doc, node, b"Kids") {
        if let Some(kid) = deref(doc, kid).and_then(|o| o.as_dict().ok()) {
            tree(doc, kid, key, out, depth + 1);
        }
    }
}

fn named_destinations(doc: &Document) -> HashMap<Vec<u8>, &Object> {
    let mut out = HashMap::new();
    let Ok(catalog) = doc.catalog() else {
        return out;
    };
    if let Some(dests) = dict(doc, catalog, b"Dests") {
        for (name, target) in dests.iter() {
            out.insert(name.clone(), target);
        }
    }
    if let Some(root) = dict(doc, catalog, b"Names").and_then(|n| dict(doc, n, b"Dests")) {
        let mut entries = Vec::new();
        tree(doc, root, b"Names", &mut entries, 0);
        for (name, target) in entries {
            if let Ok(name) = name.as_str() {
                out.insert(name.to_vec(), target);
            }
        }
    }
    out
}

/// An explicit destination into a kept page, rewritten for the output.
fn destination(
    part: &Part,
    names: &HashMap<Vec<u8>, &Object>,
    target: &Object,
) -> Option<Vec<Object>> {
    let doc = part.doc;
    let mut target = deref(doc, target)?;
    let name = match target {
        Object::Name(name) => Some(name.as_slice()),
        Object::String(name, _) => Some(name.as_slice()),
        _ => None,
    };
    if let Some(name) = name {
        target = deref(doc, names.get(name)?)?;
    }
    if let Ok(wrapper) = target.as_dict() {
        target = value(doc, wrapper, b"D")?;
    }
    let items = target.as_array().ok()?;
    let page = items.first()?.as_reference().ok()?;
    let new = part.pages.iter().find(|p| p.0 == page)?.1;
    let mut out = vec![Object::Reference(new)];
    out.extend(
        items[1..]
            .iter()
            .take(5)
            .map(|o| deref(doc, o).cloned().unwrap_or(Object::Null)),
    );
    Some(out)
}

/// Where the document's chapters start: the title and 0-based page of each
/// top-level bookmark, in page order. A lone bookmark around the whole book
/// gives way to the ones inside it.
pub(crate) fn chapters(doc: &Document, pages: &[ObjectId]) -> Vec<(String, usize)> {
    let Some(first) = doc
        .catalog()
        .ok()
        .and_then(|c| dict(doc, c, b"Outlines"))
        .and_then(|o| o.get(b"First").ok())
    else {
        return Vec::new();
    };
    let part = Part {
        doc,
        name: String::new(),
        pages: pages.iter().map(|&id| (id, id)).collect(),
        map: HashMap::new(),
    };
    let names = named_destinations(doc);
    let mut top = marks(&part, &names, Some(first), &mut HashSet::new(), 0, &mut 0);
    if let [only] = &mut top[..]
        && !only.children.is_empty()
    {
        top = std::mem::take(&mut only.children);
    }
    let index: HashMap<ObjectId, usize> =
        pages.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut found: Vec<(String, usize)> = top
        .iter()
        .filter_map(|mark| {
            let page = mark.dest.as_ref()?.first()?.as_reference().ok()?;
            let title = lopdf::decode_text_string(&mark.title).unwrap_or_default();
            let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
            Some((title, *index.get(&page)?))
        })
        .collect();
    found.sort_by_key(|c| c.1);
    found.dedup_by_key(|c| c.1);
    found
}

struct Mark {
    title: Object,
    dest: Option<Vec<Object>>,
    action: Option<Dictionary>,
    style: Vec<(&'static str, Object)>,
    open: bool,
    children: Vec<Mark>,
}

fn marks(
    part: &Part,
    names: &HashMap<Vec<u8>, &Object>,
    first: Option<&Object>,
    seen: &mut HashSet<ObjectId>,
    depth: usize,
    skipped: &mut usize,
) -> Vec<Mark> {
    let doc = part.doc;
    let mut out = Vec::new();
    let mut next = first.and_then(|o| o.as_reference().ok());
    while let Some(id) = next
        && depth < 32
        && seen.len() < MAX_NODES
        && seen.insert(id)
    {
        let Ok(item) = doc.get_dictionary(id) else {
            break;
        };
        let children = marks(
            part,
            names,
            item.get(b"First").ok(),
            seen,
            depth + 1,
            skipped,
        );
        let mut dest = item
            .get(b"Dest")
            .ok()
            .and_then(|d| destination(part, names, d));
        let mut action = None;
        if let Some(a) = dict(doc, item, b"A") {
            match a.get(b"S").and_then(Object::as_name) {
                Ok(b"GoTo") => {
                    dest = a.get(b"D").ok().and_then(|d| destination(part, names, d));
                }
                Ok(b"URI") => {
                    if let Some(uri) = value(doc, a, b"URI") {
                        action = Some(dictionary! { "S" => "URI", "URI" => uri.clone() });
                    }
                }
                _ => *skipped += 1,
            }
        }
        if dest.is_none() && action.is_none() {
            dest = children.iter().find_map(|c| c.dest.clone());
        }
        if (dest.is_some() || action.is_some() || !children.is_empty())
            && let Some(title) = value(doc, item, b"Title")
        {
            out.push(Mark {
                title: title.clone(),
                dest,
                action,
                style: ["C", "F"]
                    .into_iter()
                    .filter_map(|k| Some((k, value(doc, item, k.as_bytes())?.clone())))
                    .collect(),
                open: item.get(b"Count").and_then(Object::as_i64).unwrap_or(0) > 0,
                children,
            });
        }
        next = item.get(b"Next").and_then(Object::as_reference).ok();
    }
    out
}

/// Writes one level of bookmarks; returns first, last and the visible count.
fn write_marks(
    dest: &mut Document,
    marks: Vec<Mark>,
    parent: ObjectId,
) -> Option<(ObjectId, ObjectId, i64)> {
    let ids: Vec<ObjectId> = marks.iter().map(|_| dest.new_object_id()).collect();
    let mut visible = 0;
    for (i, mark) in marks.into_iter().enumerate() {
        visible += 1;
        let mut item = dictionary! { "Title" => mark.title, "Parent" => parent };
        if let Some(target) = mark.dest {
            item.set("Dest", target);
        }
        if let Some(action) = mark.action {
            item.set("A", action);
        }
        for (key, value) in mark.style {
            item.set(key, value);
        }
        if i > 0 {
            item.set("Prev", ids[i - 1]);
        }
        if i + 1 < ids.len() {
            item.set("Next", ids[i + 1]);
        }
        if let Some((first, last, count)) = write_marks(dest, mark.children, ids[i]) {
            item.set("First", first);
            item.set("Last", last);
            item.set("Count", if mark.open { count } else { -count });
            if mark.open {
                visible += count;
            }
        }
        dest.objects.insert(ids[i], Object::Dictionary(item));
    }
    Some((*ids.first()?, *ids.last()?, visible))
}

fn set(dest: &mut Document, id: ObjectId, key: &str, new: impl Into<Object>) {
    if let Ok(d) = dest.get_object_mut(id).and_then(Object::as_dict_mut) {
        d.set(key, new.into());
    }
}

fn source_annotations(doc: &Document, page: ObjectId) -> &[Object] {
    doc.get_dictionary(page)
        .map(|d| array(doc, d, b"Annots"))
        .unwrap_or_default()
}

/// Link annotations keep working when their target page is kept.
fn links(dest: &mut Document, part: &Part, names: &HashMap<Vec<u8>, &Object>, broken: &mut usize) {
    let doc = part.doc;
    for &(page, _) in &part.pages {
        for entry in source_annotations(doc, page) {
            let Ok(id) = entry.as_reference() else {
                continue;
            };
            let (Some(&new), Ok(annotation)) = (part.map.get(&id), doc.get_dictionary(id)) else {
                continue;
            };
            let action = dict(doc, annotation, b"A")
                .filter(|a| a.get(b"S").and_then(Object::as_name).ok() == Some(b"GoTo"));
            let target = annotation
                .get(b"Dest")
                .ok()
                .or_else(|| action.and_then(|a| a.get(b"D").ok()));
            let Some(target) = target else { continue };
            let found = destination(part, names, target);
            if let Ok(d) = dest.get_object_mut(new).and_then(Object::as_dict_mut) {
                d.remove(b"A");
                d.remove(b"Dest");
                match found {
                    Some(target) => d.set("Dest", target),
                    None => *broken += 1,
                }
            }
        }
    }
}

#[derive(Default)]
struct Form {
    fields: Vec<Object>,
    fonts: Dictionary,
    names: HashSet<String>,
    need_appearances: bool,
}

/// Drops kids of a copied field that aren't on a kept page.
fn prune(dest: &mut Document, id: ObjectId, widgets: &HashSet<ObjectId>, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    let Ok(field) = dest.get_dictionary(id) else {
        return false;
    };
    let Ok(kids) = field
        .get(b"Kids")
        .and_then(|o| dest.dereference(o))
        .and_then(|(_, o)| o.as_array())
        .cloned()
    else {
        return widgets.contains(&id);
    };
    let kept: Vec<Object> = kids
        .into_iter()
        .filter(|k| {
            k.as_reference()
                .is_ok_and(|k| prune(dest, k, widgets, depth + 1))
        })
        .collect();
    let any = !kept.is_empty();
    set(dest, id, "Kids", kept);
    any
}

/// Renames a font in the default appearance of a field and its kids.
fn rename_font(dest: &mut Document, id: ObjectId, from: &[u8], to: &[u8], depth: usize) {
    if depth > 32 {
        return;
    }
    let Ok(field) = dest.get_dictionary(id) else {
        return;
    };
    let kids: Vec<ObjectId> = field
        .get(b"Kids")
        .and_then(Object::as_array)
        .map(|k| k.iter().filter_map(|k| k.as_reference().ok()).collect())
        .unwrap_or_default();
    if let Ok(da) = field.get(b"DA").and_then(Object::as_str) {
        let renamed: Vec<u8> = da
            .split(|b| b.is_ascii_whitespace())
            .map(|token| {
                if token.first() == Some(&b'/') && &token[1..] == from {
                    [b"/", to].concat()
                } else {
                    token.to_vec()
                }
            })
            .collect::<Vec<_>>()
            .join(&b' ');
        set(
            dest,
            id,
            "DA",
            Object::String(renamed, StringFormat::Literal),
        );
    }
    for kid in kids {
        rename_font(dest, kid, from, to, depth + 1);
    }
}

fn fields(dest: &mut Document, part: &mut Part, form: &mut Form, notes: &mut BTreeSet<String>) {
    let doc = part.doc;
    let Some(source) = doc.catalog().ok().and_then(|c| dict(doc, c, b"AcroForm")) else {
        return;
    };
    if source.has(b"XFA") {
        notes.insert("XFA form data".into());
    }
    if source.has(b"CO") {
        notes.insert("form calculations".into());
    }
    let listed: HashSet<ObjectId> = array(doc, source, b"Fields")
        .iter()
        .filter_map(|o| o.as_reference().ok())
        .collect();
    let mut widgets = HashSet::new();
    let mut tops = Vec::new();
    for &(page, _) in &part.pages {
        for entry in source_annotations(doc, page) {
            let Ok(id) = entry.as_reference() else {
                continue;
            };
            let Some(&new) = part.map.get(&id) else {
                continue;
            };
            let mut top = id;
            let mut seen = HashSet::new();
            while seen.insert(top)
                && !listed.contains(&top)
                && let Ok(parent) = doc
                    .get_dictionary(top)
                    .and_then(|d| d.get(b"Parent"))
                    .and_then(Object::as_reference)
            {
                top = parent;
            }
            if listed.contains(&top) {
                widgets.insert(new);
                if !tops.contains(&top) {
                    tops.push(top);
                }
            }
        }
    }
    if tops.is_empty() {
        return;
    }
    let mut kept = Vec::new();
    let mut added = HashSet::new();
    for top in tops {
        let Object::Reference(new) = copy(dest, part, &Object::Reference(top), 0) else {
            continue;
        };
        if !prune(dest, new, &widgets, 0) {
            continue;
        }
        // Form-wide defaults now travel with each field.
        for key in [&b"DA"[..], b"Q"] {
            if let Ok(value) = source.get(key)
                && dest.get_dictionary(new).is_ok_and(|d| !d.has(key))
            {
                let value = copy(dest, part, value, 0);
                set(dest, new, &String::from_utf8_lossy(key), value);
            }
        }
        if let Ok(field) = dest.get_dictionary(new)
            && field.get(b"FT").and_then(Object::as_name).ok() == Some(b"Sig")
            && field.has(b"V")
        {
            if let Ok(d) = dest.get_object_mut(new).and_then(Object::as_dict_mut) {
                d.remove(b"V");
            }
            notes.insert("digital signatures (they can't stay valid in a rebuilt file)".into());
        }
        let name = dest
            .get_dictionary(new)
            .ok()
            .and_then(|d| d.get(b"T").ok())
            .and_then(|t| lopdf::decode_text_string(t).ok());
        if let Some(name) = name {
            if form.names.contains(&name) {
                let mut n = 2;
                while form.names.contains(&format!("{name}_{n}")) {
                    n += 1;
                }
                let renamed = format!("{name}_{n}");
                set(dest, new, "T", crate::image_pdf::text(&renamed));
                added.insert(renamed);
                notes.insert("shared field names (clashing fields were renamed)".into());
            } else {
                added.insert(name);
            }
        }
        kept.push(new);
    }
    form.names.extend(added);
    let fonts = dict(doc, source, b"DR").and_then(|dr| dict(doc, dr, b"Font"));
    for (name, font) in fonts.into_iter().flat_map(|f| f.iter()) {
        let copied = copy(dest, part, font, 0);
        let kind = |d: &Document, o: &Object| {
            d.dereference(o)
                .ok()
                .and_then(|(_, o)| o.as_dict().ok())
                .map(|f| {
                    [&b"Subtype"[..], b"BaseFont"]
                        .map(|k| f.get(k).and_then(Object::as_name).ok().map(<[u8]>::to_vec))
                })
        };
        let mut target = name.clone();
        let mut n = 2;
        while let Ok(existing) = form.fonts.get(&target)
            && kind(dest, existing) != kind(dest, &copied)
        {
            target = [name.as_slice(), format!("_{n}").as_bytes()].concat();
            n += 1;
        }
        if target != *name {
            for &field in &kept {
                rename_font(dest, field, name, &target, 0);
            }
        }
        form.fonts.set(target, copied);
    }
    form.need_appearances |=
        value(doc, source, b"NeedAppearances").is_some_and(|o| o.as_bool().unwrap_or(false));
    form.fields.extend(kept.into_iter().map(Object::Reference));
}

#[derive(Default)]
struct Tags {
    kids: Vec<Object>,
    parents: Vec<Object>,
    next: i64,
    roles: Dictionary,
    classes: Dictionary,
}

struct Walk<'a, 'b> {
    part: &'a mut Part<'b>,
    pages: HashMap<ObjectId, ObjectId>,
    annotations: HashSet<ObjectId>,
    elements: HashMap<ObjectId, ObjectId>,
    seen: HashSet<ObjectId>,
}

impl Walk<'_, '_> {
    /// Copies a structure element if any of it is on a kept page.
    fn element(
        &mut self,
        dest: &mut Document,
        id: ObjectId,
        parent: ObjectId,
        page: Option<ObjectId>,
        depth: usize,
    ) -> Option<ObjectId> {
        if depth > MAX_DEPTH || self.seen.len() > MAX_NODES || !self.seen.insert(id) {
            return None;
        }
        let doc = self.part.doc;
        let source = doc.get_dictionary(id).ok()?;
        let own = source.get(b"Pg").and_then(Object::as_reference).ok();
        let page = own.or(page);
        let kids = match source
            .get(b"K")
            .ok()
            .and_then(|k| deref(doc, k).map(|v| (k, v)))
        {
            Some((_, Object::Array(items))) => items.clone(),
            Some((k, _)) => vec![k.clone()],
            None => Vec::new(),
        };
        let new = dest.new_object_id();
        let mut kept = Vec::new();
        for kid in kids {
            if let Ok(mcid) = kid.as_i64() {
                if page.is_some_and(|p| self.pages.contains_key(&p)) {
                    kept.push(Object::Integer(mcid));
                }
                continue;
            }
            let Some(inner) = deref(doc, &kid).and_then(|o| o.as_dict().ok()) else {
                continue;
            };
            let kind = inner.get(b"Type").and_then(Object::as_name).ok();
            if matches!(kind, Some(b"MCR" | b"OBJR")) {
                let at = inner.get(b"Pg").and_then(Object::as_reference).ok();
                let Some(&mapped) = at.or(page).and_then(|p| self.pages.get(&p)) else {
                    continue;
                };
                let mut out = inner.clone();
                if at.is_some() {
                    out.set("Pg", mapped);
                }
                if kind == Some(b"OBJR") {
                    let object = inner.get(b"Obj").and_then(Object::as_reference).ok();
                    let Some(&object) = object
                        .filter(|o| self.annotations.contains(o))
                        .and_then(|o| self.part.map.get(&o))
                    else {
                        continue;
                    };
                    out.set("Obj", object);
                } else {
                    out.remove(b"Stm");
                    out.remove(b"StmOwn");
                }
                kept.push(Object::Dictionary(out));
            } else if let Ok(child) = kid.as_reference()
                && let Some(child) = self.element(dest, child, new, page, depth + 1)
            {
                kept.push(Object::Reference(child));
            }
        }
        if kept.is_empty() {
            return None;
        }
        let mut out = Dictionary::new();
        for (key, value) in source.iter() {
            if !matches!(key.as_slice(), b"P" | b"K" | b"Pg" | b"Ref") {
                let value = copy(dest, self.part, value, 0);
                out.set(key.clone(), value);
            }
        }
        out.set("P", parent);
        out.set("K", kept);
        if let Some(&mapped) = own.and_then(|p| self.pages.get(&p)) {
            out.set("Pg", mapped);
        }
        dest.objects.insert(new, Object::Dictionary(out));
        self.elements.insert(id, new);
        Some(new)
    }
}

fn tags(dest: &mut Document, part: &mut Part, root: ObjectId, tags: &mut Tags) -> bool {
    let doc = part.doc;
    let Some(source) = doc
        .catalog()
        .ok()
        .and_then(|c| dict(doc, c, b"StructTreeRoot"))
    else {
        return false;
    };
    let pages: HashMap<ObjectId, ObjectId> = part.pages.iter().copied().collect();
    let chosen = part.pages.clone();
    let annotations: HashSet<ObjectId> = chosen
        .iter()
        .flat_map(|p| source_annotations(doc, p.0))
        .filter_map(|o| o.as_reference().ok())
        .collect();
    let mut walk = Walk {
        part,
        pages,
        annotations,
        elements: HashMap::new(),
        seen: HashSet::new(),
    };
    let top = match source
        .get(b"K")
        .ok()
        .and_then(|k| deref(doc, k).map(|v| (k, v)))
    {
        Some((_, Object::Array(items))) => items.clone(),
        Some((k, _)) => vec![k.clone()],
        None => Vec::new(),
    };
    for kid in top {
        if let Ok(id) = kid.as_reference()
            && let Some(new) = walk.element(dest, id, root, None, 0)
        {
            tags.kids.push(new.into());
        }
    }
    let mut entries = Vec::new();
    if let Some(parents) = dict(doc, source, b"ParentTree") {
        tree(doc, parents, b"Nums", &mut entries, 0);
    }
    let entries: BTreeMap<i64, &Object> = entries
        .into_iter()
        .filter_map(|(k, v)| Some((k.as_i64().ok()?, v)))
        .collect();
    let mapped = |walk: &Walk, o: &Object| {
        o.as_reference()
            .ok()
            .and_then(|id| walk.elements.get(&id))
            .map_or(Object::Null, |&id| Object::Reference(id))
    };
    for &(page, new) in &chosen {
        let Some(list) = doc
            .get_dictionary(page)
            .ok()
            .and_then(|d| d.get(b"StructParents").and_then(Object::as_i64).ok())
            .and_then(|k| entries.get(&k))
            .and_then(|v| deref(doc, v))
            .and_then(|v| v.as_array().ok())
        else {
            continue;
        };
        let list: Vec<Object> = list.iter().map(|o| mapped(&walk, o)).collect();
        tags.parents.extend([tags.next.into(), Object::Array(list)]);
        set(dest, new, "StructParents", tags.next);
        tags.next += 1;
    }
    for id in walk.annotations.clone() {
        let (Some(&new), Some(entry)) = (
            walk.part.map.get(&id),
            doc.get_dictionary(id)
                .ok()
                .and_then(|d| d.get(b"StructParent").and_then(Object::as_i64).ok())
                .and_then(|k| entries.get(&k)),
        ) else {
            continue;
        };
        let element = mapped(&walk, entry);
        tags.parents.extend([tags.next.into(), element]);
        set(dest, new, "StructParent", tags.next);
        tags.next += 1;
    }
    for (key, into) in [
        (&b"RoleMap"[..], &mut tags.roles),
        (b"ClassMap", &mut tags.classes),
    ] {
        for (name, value) in dict(doc, source, key).into_iter().flat_map(|d| d.iter()) {
            if !into.has(name) {
                let value = copy(dest, walk.part, value, 0);
                into.set(name.clone(), value);
            }
        }
    }
    true
}

/// Layer settings, so hidden layers stay hidden.
fn layers(dest: &mut Document, part: &mut Part, all: &mut [Vec<Object>; 4]) {
    let doc = part.doc;
    let Some(source) = doc
        .catalog()
        .ok()
        .and_then(|c| dict(doc, c, b"OCProperties"))
    else {
        return;
    };
    let default = dict(doc, source, b"D");
    let lists = [
        array(doc, source, b"OCGs"),
        default.map(|d| array(doc, d, b"OFF")).unwrap_or_default(),
        default.map(|d| array(doc, d, b"ON")).unwrap_or_default(),
        default.map(|d| array(doc, d, b"Order")).unwrap_or_default(),
    ];
    for (list, into) in lists.into_iter().zip(all) {
        for item in list {
            let item = copy(dest, part, item, 0);
            into.push(item);
        }
    }
}

/// Adds everything carried to the assembled document.
pub(crate) fn carry(dest: &mut Document, parts: &mut [Part], choices: &Choices) -> Vec<String> {
    let mut notes = BTreeSet::new();
    let mut outline = Vec::new();
    let mut form = Form::default();
    let mut structure = Tags::default();
    let structure_root = dest.new_object_id();
    let mut layer_lists: [Vec<Object>; 4] = Default::default();
    let (mut tagged, mut broken, mut skipped) = (0, 0, 0);
    let mut language = None;
    for part in parts.iter_mut() {
        let doc = part.doc;
        let Ok(catalog) = doc.catalog() else {
            continue;
        };
        let names = named_destinations(doc);
        if choices.bookmarks {
            let first = dict(doc, catalog, b"Outlines").and_then(|o| o.get(b"First").ok());
            let mut items = marks(part, &names, first, &mut HashSet::new(), 0, &mut skipped);
            if choices.bookmark_per_file
                && let Some(&(_, page)) = part.pages.first()
            {
                items = vec![Mark {
                    title: crate::image_pdf::text(&part.name),
                    dest: Some(vec![page.into(), "Fit".into()]),
                    action: None,
                    style: Vec::new(),
                    open: false,
                    children: items,
                }];
            }
            outline.extend(items);
        }
        links(dest, part, &names, &mut broken);
        fields(dest, part, &mut form, &mut notes);
        if tags(dest, part, structure_root, &mut structure) {
            tagged += 1;
        } else {
            for &(_, page) in &part.pages {
                if let Ok(d) = dest.get_object_mut(page).and_then(Object::as_dict_mut) {
                    d.remove(b"StructParents");
                }
            }
        }
        layers(dest, part, &mut layer_lists);
        language = language.or_else(|| value(doc, catalog, b"Lang").cloned());
        let tree_names = dict(doc, catalog, b"Names");
        for (present, what) in [
            (
                tree_names.is_some_and(|n| n.has(b"EmbeddedFiles")),
                "attachments",
            ),
            (
                tree_names.is_some_and(|n| n.has(b"JavaScript")),
                "document scripts",
            ),
            (
                !names.is_empty(),
                "named destinations used from outside the file",
            ),
        ] {
            if present {
                notes.insert(what.into());
            }
        }
    }
    let catalog = dest.trailer.get(b"Root").and_then(Object::as_reference);
    let Ok(catalog) = catalog else {
        return Vec::new();
    };
    if !outline.is_empty() {
        let root = dest.new_object_id();
        if let Some((first, last, count)) = write_marks(dest, outline, root) {
            dest.objects.insert(
                root,
                Object::Dictionary(dictionary! {
                    "Type" => "Outlines", "First" => first, "Last" => last, "Count" => count,
                }),
            );
            set(dest, catalog, "Outlines", root);
        }
    }
    if !form.fields.is_empty() {
        let mut acroform = dictionary! { "Fields" => form.fields };
        if !form.fonts.is_empty() {
            acroform.set("DR", dictionary! { "Font" => form.fonts });
        }
        if form.need_appearances {
            acroform.set("NeedAppearances", true);
        }
        set(dest, catalog, "AcroForm", acroform);
    }
    if tagged > 0 {
        if tagged < parts.len() {
            notes.insert("tags for pages from untagged files (they stay untagged)".into());
        }
        let mut root = dictionary! {
            "Type" => "StructTreeRoot",
            "K" => structure.kids,
            "ParentTree" => dictionary! { "Nums" => structure.parents },
            "ParentTreeNextKey" => structure.next,
        };
        if !structure.roles.is_empty() {
            root.set("RoleMap", structure.roles);
        }
        if !structure.classes.is_empty() {
            root.set("ClassMap", structure.classes);
        }
        dest.objects
            .insert(structure_root, Object::Dictionary(root));
        set(dest, catalog, "StructTreeRoot", structure_root);
        set(dest, catalog, "MarkInfo", dictionary! { "Marked" => true });
    }
    let [groups, off, on, order] = layer_lists;
    if !groups.is_empty() {
        set(
            dest,
            catalog,
            "OCProperties",
            dictionary! {
                "OCGs" => groups,
                "D" => dictionary! { "OFF" => off, "ON" => on, "Order" => order },
            },
        );
    }
    if let Some(language) = language {
        set(dest, catalog, "Lang", language);
    }
    if broken > 0 {
        notes.insert("links to pages that aren't in this file".into());
    }
    if skipped > 0 {
        notes.insert("bookmarks that open other files or run actions".into());
    }
    // Widgets and values that belonged to pages left behind go with them.
    dest.prune_objects();
    notes.into_iter().collect()
}
