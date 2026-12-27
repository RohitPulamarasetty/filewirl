//! Lossless packing of a finished PDF: identical streams are kept once, and
//! deflated ones are deflated again where that makes them smaller. What a
//! stream decodes to never changes, so neither does any page.
use crate::{Cancellation, Error};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use lopdf::{Document, Object, ObjectId};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};

/// Streams that inflate to more than this are left as they are.
const MAX_INFLATED: u64 = 256 << 20;
/// Smaller streams have nothing to give.
const MIN_BYTES: usize = 128;

pub(crate) fn repack(doc: &mut Document, cancel: &Cancellation) -> Result<(), Error> {
    // Merging one kind of stream can make the ones that refer to it identical.
    for _ in 0..4 {
        if merge(doc, cancel)? == 0 {
            break;
        }
    }
    for object in doc.objects.values_mut() {
        cancel.check()?;
        let Object::Stream(stream) = object else {
            continue;
        };
        if !outer_is_flate(&stream.dict) || stream.content.len() < MIN_BYTES {
            continue;
        }
        if let Some(smaller) = deflate_again(&stream.content) {
            // Only the outer container changes: predictors and any filter
            // below it still read exactly the same bytes.
            stream.set_content(smaller);
        }
    }
    Ok(())
}

/// Whether the filter applied last when writing was Flate.
fn outer_is_flate(dict: &lopdf::Dictionary) -> bool {
    let first = match dict.get(b"Filter") {
        Ok(Object::Array(filters)) => filters.first(),
        Ok(filter) => Some(filter),
        Err(_) => None,
    };
    first.and_then(|f| f.as_name().ok()) == Some(b"FlateDecode")
}

fn deflate_again(content: &[u8]) -> Option<Vec<u8>> {
    let mut plain = Vec::new();
    // An error means a damaged stream, which viewers may still show in part.
    ZlibDecoder::new(content)
        .take(MAX_INFLATED + 1)
        .read_to_end(&mut plain)
        .ok()?;
    if plain.len() as u64 > MAX_INFLATED {
        return None;
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&plain).ok()?;
    let packed = encoder.finish().ok()?;
    (packed.len() < content.len()).then_some(packed)
}

/// Points every reference to a repeated stream at its first copy and drops
/// the others. Returns how many were dropped.
fn merge(doc: &mut Document, cancel: &Cancellation) -> Result<usize, Error> {
    let mut seen: HashMap<(usize, u64), Vec<ObjectId>> = HashMap::new();
    let mut same: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    for (&id, object) in &doc.objects {
        cancel.check()?;
        let Object::Stream(stream) = object else {
            continue;
        };
        let key = (stream.content.len(), fingerprint(&stream.content));
        let copies = seen.entry(key).or_default();
        let first = copies.iter().copied().find(|first| {
            // A fingerprint only suggests: the bytes themselves decide.
            doc.objects.get(first).is_some_and(|other| {
                matches!(other, Object::Stream(other)
                    if other.content == stream.content && other.dict == stream.dict)
            })
        });
        match first {
            Some(first) => {
                same.insert(id, first);
            }
            None => copies.push(id),
        }
    }
    if same.is_empty() {
        return Ok(0);
    }
    for id in same.keys() {
        doc.objects.remove(id);
    }
    for object in doc.objects.values_mut() {
        redirect(object, &same);
    }
    for (_, value) in doc.trailer.iter_mut() {
        redirect(value, &same);
    }
    Ok(same.len())
}

fn fingerprint(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

fn redirect(object: &mut Object, same: &BTreeMap<ObjectId, ObjectId>) {
    match object {
        Object::Reference(id) => {
            if let Some(first) = same.get(id) {
                *id = *first;
            }
        }
        Object::Array(items) => items.iter_mut().for_each(|item| redirect(item, same)),
        Object::Dictionary(dict) => dict.iter_mut().for_each(|(_, v)| redirect(v, same)),
        Object::Stream(stream) => stream.dict.iter_mut().for_each(|(_, v)| redirect(v, same)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Stream, dictionary};

    fn weak(plain: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(plain).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn repeats_are_kept_once_and_every_stream_still_reads_the_same() {
        let plain: Vec<u8> = (0..60_000u32)
            .flat_map(|n| format!("{} ", n % 977).into_bytes())
            .collect();
        let mut doc = Document::with_version("1.7");
        let picture = |doc: &mut Document, mask: ObjectId| {
            let dict =
                dictionary! { "Filter" => "FlateDecode", "SMask" => Object::Reference(mask) };
            doc.add_object(Stream::new(dict, weak(&plain)))
        };
        let mask = |doc: &mut Document| doc.add_object(Stream::new(dictionary! {}, vec![7u8; 300]));
        let (m1, m2) = (mask(&mut doc), mask(&mut doc));
        let (a, b) = (picture(&mut doc, m1), picture(&mut doc, m2));
        // The same bytes with another meaning stay apart.
        let other = doc.add_object(Stream::new(
            dictionary! { "Filter" => "FlateDecode", "Width" => 4 },
            weak(&plain),
        ));
        let damaged = doc.add_object(Stream::new(
            dictionary! { "Filter" => "FlateDecode" },
            vec![1u8; 400],
        ));
        let root = doc.add_object(vec![
            Object::Reference(a),
            Object::Reference(b),
            Object::Reference(other),
            Object::Reference(damaged),
        ]);
        doc.trailer.set("Root", root);
        repack(&mut doc, &Cancellation::default()).unwrap();
        let refs = doc.get_object(root).unwrap().as_array().unwrap().clone();
        assert_eq!(refs[0], refs[1], "one copy, although each had its own mask");
        assert_ne!(refs[0], refs[2]);
        assert_eq!(doc.objects.len(), 5);
        for reference in [&refs[0], &refs[2]] {
            let id = reference.as_reference().unwrap();
            let stream = doc.get_object(id).unwrap().as_stream().unwrap();
            assert!(stream.content.len() < weak(&plain).len());
            assert_eq!(stream.decompressed_content().unwrap(), plain);
        }
        let damaged = doc.get_object(damaged).unwrap().as_stream().unwrap();
        assert_eq!(damaged.content, vec![1u8; 400]);
    }
}
