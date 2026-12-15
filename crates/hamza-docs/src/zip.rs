//! A small read-only ZIP reader for Office files (XLSX, PPTX): central directory, stored and
//! deflate entries only. Entries are inflated in memory with hard size limits (zip bombs are
//! refused, not cut), nothing is written to disk, and encrypted or ZIP64 archives are refused.

use std::io::Read;

use crate::DocError;

/// Largest single entry after inflating.
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
/// Most entries in one archive.
const MAX_ENTRIES: usize = 20_000;

#[derive(Debug, Clone)]
struct Entry {
    name: String,
    method: u16,
    flags: u16,
    compressed: u64,
    size: u64,
    local_offset: u64,
}

#[derive(Debug)]
pub struct Zip {
    data: Vec<u8>,
    entries: Vec<Entry>,
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn bad(what: &str) -> DocError {
    DocError::Failed(format!("not a valid Office file ({what})"))
}

impl Zip {
    pub fn open(data: Vec<u8>) -> Result<Self, DocError> {
        // End of central directory: the last 22+ bytes (a comment may follow, up to 64 KiB).
        let start = data.len().saturating_sub(22 + 65_535);
        let eocd = (start..data.len().saturating_sub(21))
            .rev()
            .find(|&i| u32_at(&data, i) == Some(0x0605_4b50))
            .ok_or_else(|| bad("no zip directory"))?;
        let count = usize::from(u16_at(&data, eocd + 10).ok_or_else(|| bad("directory"))?);
        let cd_offset = u32_at(&data, eocd + 16).ok_or_else(|| bad("directory"))?;
        if count == 0xFFFF || cd_offset == 0xFFFF_FFFF {
            return Err(DocError::Failed(
                "ZIP64 Office files are not supported".into(),
            ));
        }
        if count > MAX_ENTRIES {
            return Err(bad("too many entries"));
        }
        let mut entries = Vec::with_capacity(count);
        let mut at = cd_offset as usize;
        for _ in 0..count {
            if u32_at(&data, at) != Some(0x0201_4b50) {
                return Err(bad("directory entry"));
            }
            let field = |off: usize| u16_at(&data, at + off).ok_or_else(|| bad("directory entry"));
            let word = |off: usize| u32_at(&data, at + off).ok_or_else(|| bad("directory entry"));
            let flags = field(8)?;
            let method = field(10)?;
            let compressed = u64::from(word(20)?);
            let size = u64::from(word(24)?);
            let name_len = usize::from(field(28)?);
            let extra_len = usize::from(field(30)?);
            let comment_len = usize::from(field(32)?);
            let local_offset = u64::from(word(42)?);
            let name = data
                .get(at + 46..at + 46 + name_len)
                .ok_or_else(|| bad("entry name"))?;
            entries.push(Entry {
                name: String::from_utf8_lossy(name).into_owned(),
                method,
                flags,
                compressed,
                size,
                local_offset,
            });
            at += 46 + name_len + extra_len + comment_len;
        }
        Ok(Self { data, entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.name.as_str())
    }

    /// The inflated bytes of `name`; `Ok(None)` when the archive has no such entry.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, DocError> {
        let Some(e) = self.entries.iter().find(|e| e.name == name) else {
            return Ok(None);
        };
        if e.flags & 1 != 0 {
            return Err(DocError::Locked);
        }
        if e.size > MAX_ENTRY_BYTES {
            return Err(DocError::TooLarge(MAX_ENTRY_BYTES / (1024 * 1024)));
        }
        let at = e.local_offset as usize;
        if u32_at(&self.data, at) != Some(0x0403_4b50) {
            return Err(bad("local header"));
        }
        let name_len = usize::from(u16_at(&self.data, at + 26).ok_or_else(|| bad("local header"))?);
        let extra_len =
            usize::from(u16_at(&self.data, at + 28).ok_or_else(|| bad("local header"))?);
        let begin = at + 30 + name_len + extra_len;
        let end = begin
            .checked_add(usize::try_from(e.compressed).map_err(|_| bad("entry size"))?)
            .ok_or_else(|| bad("entry size"))?;
        let raw = self.data.get(begin..end).ok_or_else(|| bad("entry data"))?;
        let mut out = Vec::new();
        match e.method {
            0 => out.extend_from_slice(raw),
            8 => {
                // The declared size can lie: never inflate past the limit.
                flate2::read::DeflateDecoder::new(raw)
                    .take(MAX_ENTRY_BYTES + 1)
                    .read_to_end(&mut out)
                    .map_err(|_| bad("compressed data"))?;
            }
            m => return Err(DocError::Failed(format!("unsupported zip method {m}"))),
        }
        if out.len() as u64 > MAX_ENTRY_BYTES {
            return Err(DocError::TooLarge(MAX_ENTRY_BYTES / (1024 * 1024)));
        }
        Ok(Some(out))
    }
}

/// Test helper: a ZIP with the given entries (deflated when `deflate`), CRC left at 0
/// (this reader does not check it).
#[cfg(test)]
pub(crate) fn make_zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, body) in entries {
        let data = if deflate {
            let mut enc =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(body).unwrap();
            enc.finish().unwrap()
        } else {
            body.to_vec()
        };
        let method: u16 = if deflate { 8 } else { 0 };
        let offset = out.len() as u32;
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend([20, 0, 0, 0]);
        out.extend(method.to_le_bytes());
        out.extend([0; 8]); // time, date, crc
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((body.len() as u32).to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(&data);

        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend([20, 0, 20, 0, 0, 0]);
        central.extend(method.to_le_bytes());
        central.extend([0; 8]);
        central.extend((data.len() as u32).to_le_bytes());
        central.extend((body.len() as u32).to_le_bytes());
        central.extend((name.len() as u16).to_le_bytes());
        central.extend([0; 12]); // extra, comment, disk, internal attr, external attr
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(cd_offset.to_le_bytes());
    out.extend([0; 2]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_stored_and_deflated_entries() {
        for deflate in [false, true] {
            let z = Zip::open(make_zip(
                &[("a.xml", b"<a>salom</a>"), ("b/c.txt", b"x")],
                deflate,
            ))
            .unwrap();
            assert_eq!(z.names().collect::<Vec<_>>(), ["a.xml", "b/c.txt"]);
            assert_eq!(z.read("a.xml").unwrap().unwrap(), b"<a>salom</a>");
            assert!(z.read("missing").unwrap().is_none());
        }
    }

    #[test]
    fn refuses_garbage_and_bombs() {
        assert!(Zip::open(b"not a zip at all".to_vec()).is_err());
        // An entry that inflates far past its limit is refused, whatever it declares.
        let big = vec![0u8; (MAX_ENTRY_BYTES + 10) as usize];
        let mut zip = make_zip(&[("big.xml", &big)], true);
        // Lie about the size in the central directory (it would pass the declared check).
        let cd = zip
            .windows(4)
            .rposition(|w| w == 0x0201_4b50u32.to_le_bytes())
            .unwrap();
        zip[cd + 24..cd + 28].copy_from_slice(&10u32.to_le_bytes());
        let z = Zip::open(zip).unwrap();
        assert_eq!(z.read("big.xml").unwrap_err().code(), "document_too_large");
    }
}
