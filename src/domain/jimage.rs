//! A JDK's `lib/modules`: its classes, in the `jimage` format of JDK 9 and
//! later. A header, a hash table of the entries' places, their attributes,
//! the strings those name, then the contents, each as it is or compressed
//! by `jlink`. The numbers are in the byte order of the machine it is for.

use std::io::{Read, Seek, SeekFrom};

const MAGIC: u32 = 0xCAFE_DADA;
const HEADER: usize = 28;
/// Of a compressed content, before each layer.
const LAYER_MAGIC: u32 = 0xCAFE_FAFA;
const LAYER: usize = 29;
/// No class is larger: a damaged file's lengths aren't believed.
const MAX_CONTENT: u64 = 64 << 20;

pub struct Image<R> {
    file: R,
    big: bool,
    strings: Vec<u8>,
    contents: u64,
    pub entries: Vec<Entry>,
}

/// `/java.base/java/lang/String.class`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub module: String,
    /// `java/lang/String.class`.
    pub path: String,
    offset: u64,
    /// Zero when it isn't compressed.
    compressed: u64,
    size: u64,
}

fn number(bytes: &[u8], big: bool) -> u64 {
    let add = |n: u64, b: &u8| n << 8 | u64::from(*b);
    if big { bytes.iter().fold(0, add) } else { bytes.iter().rev().fold(0, add) }
}

impl<R: Read + Seek> Image<R> {
    /// The image in `file`; None when it isn't one.
    pub fn open(mut file: R) -> Option<Self> {
        let length = file.seek(SeekFrom::End(0)).ok()?;
        file.seek(SeekFrom::Start(0)).ok()?;
        let mut header = [0; HEADER];
        file.read_exact(&mut header).ok()?;
        let big = number(&header[..4], true) as u32 == MAGIC;
        if !big && number(&header[..4], false) as u32 != MAGIC {
            return None;
        }
        // Magic, version, flags, resources, table length, attributes, strings.
        let field = |i: usize| number(&header[i * 4..i * 4 + 4], big);
        let (table, attributes, strings) = (field(4), field(5), field(6));
        let index = table * 8 + attributes + strings;
        if HEADER as u64 + index > length {
            return None;
        }
        let mut bytes = vec![0; index as usize];
        file.read_exact(&mut bytes).ok()?;
        // The hash table's first half is for lookups by name.
        let (places, rest) = bytes[table as usize * 4..].split_at(table as usize * 4);
        let (attributes, strings) = rest.split_at(attributes as usize);
        let entries = places.chunks_exact(4).filter_map(|at| entry(attributes, number(at, big) as usize, strings)).collect();
        let strings = strings.to_vec();
        Some(Self { file, big, strings, contents: HEADER as u64 + index, entries })
    }

    pub fn read(&mut self, entry: &Entry) -> Option<Vec<u8>> {
        let stored = if entry.compressed > 0 { entry.compressed } else { entry.size };
        if stored.max(entry.size) > MAX_CONTENT {
            return None;
        }
        self.file.seek(SeekFrom::Start(self.contents.checked_add(entry.offset)?)).ok()?;
        let mut bytes = vec![0; stored as usize];
        self.file.read_exact(&mut bytes).ok()?;
        // `jlink` may compress what it has compressed.
        while entry.compressed > 0 && bytes.len() > LAYER && number(&bytes[..4], self.big) as u32 == LAYER_MAGIC {
            let size = number(&bytes[12..20], self.big);
            if string(&self.strings, number(&bytes[20..24], self.big) as usize)? != "zip" || size > MAX_CONTENT {
                return None;
            }
            let mut out = Vec::with_capacity(size as usize);
            flate2::read::ZlibDecoder::new(&bytes[LAYER..]).take(MAX_CONTENT).read_to_end(&mut out).ok()?;
            bytes = out;
        }
        Some(bytes)
    }
}

fn string(strings: &[u8], at: usize) -> Option<&str> {
    let rest = strings.get(at..)?;
    std::str::from_utf8(&rest[..rest.iter().position(|b| *b == 0)?]).ok()
}

/// The entry whose attributes start at `at`: each a byte with its kind and
/// length, then its value, the highest byte first.
fn entry(attributes: &[u8], mut at: usize, strings: &[u8]) -> Option<Entry> {
    let mut values = [0u64; 8];
    loop {
        let head = *attributes.get(at)?;
        let (kind, length) = ((head >> 3) as usize, (head & 7) as usize + 1);
        if kind == 0 {
            break;
        }
        *values.get_mut(kind)? = number(attributes.get(at + 1..at + 1 + length)?, true);
        at += 1 + length;
    }
    let [_, module, parent, base, extension, offset, compressed, size] = values;
    let text = |at: u64| string(strings, at as usize);
    let (module, parent, base, extension) = (text(module)?, text(parent)?, text(base)?, text(extension)?);
    let mut path = String::new();
    if !parent.is_empty() {
        path = format!("{parent}/");
    }
    path.push_str(base);
    if !extension.is_empty() {
        path.push('.');
        path.push_str(extension);
    }
    Some(Entry { module: module.to_owned(), path, offset, compressed, size })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    /// An image of `/java.base/java/lang/String.class` and `/java.base/release`,
    /// the first in `layers` of compression.
    fn image(big: bool, layers: usize) -> Vec<u8> {
        let word = |n: u64, size: usize| {
            let bytes = n.to_be_bytes()[8 - size..].to_vec();
            if big { bytes } else { bytes.into_iter().rev().collect() }
        };
        let strings = b"\0java.base\0java/lang\0String\0class\0release\0zip\0".to_vec();
        let at = |s: &str| strings.windows(s.len() + 1).position(|w| w[..s.len()] == *s.as_bytes() && w[s.len()] == 0).unwrap() as u8;
        let mut content = b"the class".to_vec();
        for _ in 0..layers {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(&content).unwrap();
            let packed = z.finish().unwrap();
            let layer = [word(LAYER_MAGIC.into(), 4), word(packed.len() as u64, 8), word(content.len() as u64, 8), word(at("zip").into(), 4), word(0, 4), vec![1]];
            content = [layer.concat(), packed].concat();
        }
        let compressed = if layers > 0 { content.len() as u8 } else { 0 };
        let mut attributes = vec![1 << 3, at("java.base"), 2 << 3, at("java/lang"), 3 << 3, at("String"), 4 << 3, at("class"), 6 << 3, compressed, 7 << 3, 9, 0];
        let second = attributes.len() as u64;
        // An offset of two bytes.
        attributes.extend([1 << 3, at("java.base"), 3 << 3, at("release"), 5 << 3 | 1, 0, content.len() as u8, 7 << 3, 2, 0]);
        let header = [MAGIC.into(), 1 << 16, 0, 2, 2, attributes.len() as u64, strings.len() as u64].map(|n| word(n, 4)).concat();
        [header, vec![0; 8], word(0, 4), word(second, 4), attributes, strings, content, b"21".to_vec()].concat()
    }

    #[test]
    fn reads_the_classes_of_an_image() {
        for (big, layers) in [(false, 0), (true, 0), (false, 1), (true, 2)] {
            let mut image = Image::open(Cursor::new(image(big, layers))).unwrap();
            let entries = image.entries.clone();
            assert_eq!(entries.iter().map(|e| (e.module.as_str(), e.path.as_str())).collect::<Vec<_>>(), [("java.base", "java/lang/String.class"), ("java.base", "release")]);
            assert_eq!(image.read(&entries[0]).unwrap(), b"the class", "{big} {layers}");
            assert_eq!(image.read(&entries[1]).unwrap(), b"21");
        }
    }

    #[test]
    fn a_damaged_image_is_read_as_far_as_it_goes() {
        let whole = image(false, 1);
        for end in 0..whole.len() {
            if let Some(mut image) = Image::open(Cursor::new(whole[..end].to_vec())) {
                for e in image.entries.clone() {
                    image.read(&e);
                }
            }
        }
        for i in 0..whole.len() {
            let mut bytes = whole.clone();
            bytes[i] ^= 0xff;
            if let Some(mut image) = Image::open(Cursor::new(bytes)) {
                for e in image.entries.clone() {
                    image.read(&e);
                }
            }
        }
    }
}
