//! Machine-readable marker written into generated images.

use std::io::Write;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::paths::AppPaths;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const MARK_KEY: &[u8] = b"Storyloom-AI-Generated";
const OLD_MARK_KEY: &[u8] = b"DRPH-AI-Generated";
const XMP_KEY: &[u8] = b"XML:com.adobe.xmp";
const JPEG_XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const JPEG_MARK: &[u8] = b"Storyloom-AI-Generated:";
const OLD_JPEG_MARK: &[u8] = b"DRPH-AI-Generated:";
// Keep the four-byte chunk ID stable across versions.
const WEBP_MARK: &[u8] = b"DRPH";
const WEBP_XMP: &[u8] = b"XMP ";
const WEBP_XMP_FLAG: u8 = 0x04;
const WEBP_ALPHA_FLAG: u8 = 0x10;

/// IPTC Digital Source Type for media made by a generative AI model.
pub const DIGITAL_SOURCE_TYPE: &str =
    "http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageMark {
    pub ai_generated: bool,
    pub generator: String,
    pub digital_source_type: String,
    /// True when the image was made from a photo the user supplied.
    #[serde(default = "unknown_source")]
    pub from_reference_photo: bool,
}

fn unknown_source() -> bool {
    true
}

/// What this app remembers about an image it generated.
#[derive(Debug, Serialize, Deserialize)]
struct GeneratedImage {
    sha256: String,
    #[serde(default = "unknown_source")]
    from_reference_photo: bool,
}

fn new_mark(from_reference_photo: bool) -> ImageMark {
    ImageMark {
        ai_generated: true,
        generator: "Storyloom".into(),
        digital_source_type: DIGITAL_SOURCE_TYPE.into(),
        from_reference_photo,
    }
}

/// Adds the source type to an existing XMP packet without dropping its other fields.
fn merged_xmp(packet: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(packet).ok()?;
    if source_label(packet) == Some(true) {
        return None;
    }
    let end = text.rfind("</rdf:RDF>")?;
    let start = text.find("<rdf:RDF")?;
    let open = start + text[start..].find('>')?;
    if start > end || text.as_bytes()[open - 1] == b'/' {
        return None;
    }
    Some(
        format!(
            "{}<rdf:Description rdf:about=\"\" xmlns:Iptc4xmpExt=\"http://iptc.org/std/Iptc4xmpExt/2008-02-29/\" \
Iptc4xmpExt:DigitalSourceType=\"{DIGITAL_SOURCE_TYPE}\"/>{}",
            &text[..end],
            &text[end..]
        )
        .into_bytes(),
    )
}

fn xmp() -> String {
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:Iptc4xmpExt=\"http://iptc.org/std/Iptc4xmpExt/2008-02-29/\" \
xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
Iptc4xmpExt:DigitalSourceType=\"{DIGITAL_SOURCE_TYPE}\" xmp:CreatorTool=\"Storyloom\">\
<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">AI-generated image</rdf:li></rdf:Alt></dc:description>\
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    )
}

struct Chunk<'a> {
    kind: &'a [u8],
    data: &'a [u8],
    raw: &'a [u8],
}

impl Chunk<'_> {
    fn key(&self) -> Option<&[u8]> {
        if !matches!(self.kind, b"tEXt" | b"iTXt" | b"zTXt") {
            return None;
        }
        self.data
            .iter()
            .position(|byte| *byte == 0)
            .map(|end| &self.data[..end])
    }
}

/// The PNG chunks, or None when the bytes are not a complete PNG.
fn png_chunks(bytes: &[u8]) -> Option<Vec<Chunk<'_>>> {
    let mut rest = bytes.strip_prefix(PNG)?;
    let mut chunks = Vec::new();
    loop {
        let length = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let raw = rest.get(..length.checked_add(12)?)?;
        let chunk = Chunk {
            kind: &raw[4..8],
            data: &raw[8..8 + length],
            raw,
        };
        let last = chunk.kind == b"IEND";
        chunks.push(chunk);
        if last {
            return Some(chunks);
        }
        rest = &rest[raw.len()..];
    }
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
    let mut crc = flate2::Crc::new();
    crc.update(kind);
    crc.update(data);
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    out.extend(crc.sum().to_be_bytes());
}

/// JPEG header segments before the image data, with the offset where that data starts.
fn jpeg_segments(bytes: &[u8]) -> Option<(Vec<(u8, &[u8])>, usize)> {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    let mut segments = Vec::new();
    loop {
        let header = bytes.get(at..at + 2)?;
        if header[0] != 0xff {
            return None;
        }
        if header[1] == 0xda {
            return Some((segments, at));
        }
        let length = usize::from(u16::from_be_bytes(
            bytes.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        let end = at + 2 + length;
        let raw = bytes.get(at..end).filter(|_| length >= 2)?;
        segments.push((header[1], raw));
        at = end;
    }
}

fn write_segment(out: &mut Vec<u8>, marker: u8, data: &[u8]) {
    out.extend([0xff, marker]);
    out.extend(((data.len() + 2) as u16).to_be_bytes());
    out.extend(data);
}

/// The chunks of a WebP image as (kind, data).
fn webp_chunks(bytes: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    let mut chunks = Vec::new();
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let data = bytes.get(at + 8..(at + 8).checked_add(size)?)?;
        chunks.push((&bytes[at..at + 4], data));
        at += 8 + size + size % 2;
    }
    Some(chunks)
}

fn webp_chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
    out.extend(kind);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// The extended WebP header that announces XMP metadata, built from the image's first chunk.
fn webp_header(kind: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let (flags, width, height) = match kind {
        b"VP8X" if data.len() >= 10 => {
            let mut header = data.to_vec();
            header[0] |= WEBP_XMP_FLAG;
            return Some(header);
        }
        b"VP8L" if data.len() >= 5 && data[0] == 0x2f => {
            let bits = u32::from_le_bytes(data[1..5].try_into().ok()?);
            let alpha = if bits & (1 << 28) != 0 {
                WEBP_ALPHA_FLAG
            } else {
                0
            };
            (alpha, (bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1)
        }
        b"VP8 " if data.len() >= 10 && data[3..6] == [0x9d, 0x01, 0x2a] => {
            let side = |at: usize| u32::from(u16::from_le_bytes([data[at], data[at + 1]]) & 0x3fff);
            (0, side(6), side(8))
        }
        _ => return None,
    };
    if width == 0 || height == 0 {
        return None;
    }
    let mut header = vec![flags | WEBP_XMP_FLAG, 0, 0, 0];
    header.extend(&(width - 1).to_le_bytes()[..3]);
    header.extend(&(height - 1).to_le_bytes()[..3]);
    Some(header)
}

/// Reads the marker this app wrote, if any.
pub fn read(bytes: &[u8]) -> Option<ImageMark> {
    let found = if let Some(chunks) = webp_chunks(bytes) {
        chunks
            .iter()
            .find(|(kind, _)| *kind == WEBP_MARK)
            .map(|(_, data)| *data)
    } else if let Some(chunks) = png_chunks(bytes) {
        chunks
            .iter()
            .filter(|chunk| chunk.kind == b"tEXt")
            .find_map(|chunk| {
                let key = chunk.key()?;
                [MARK_KEY, OLD_MARK_KEY]
                    .contains(&key)
                    .then(|| &chunk.data[key.len() + 1..])
            })
    } else {
        let (segments, _) = jpeg_segments(bytes)?;
        segments
            .iter()
            .filter(|(marker, _)| *marker == 0xfe)
            .find_map(|(_, raw)| {
                raw[4..]
                    .strip_prefix(JPEG_MARK)
                    .or_else(|| raw[4..].strip_prefix(OLD_JPEG_MARK))
            })
    }?;
    serde_json::from_slice::<ImageMark>(found)
        .ok()
        .filter(|mark| mark.ai_generated)
}

/// Returns the image with the marker added. Existing chunks, such as prompt metadata, stay as they are.
/// None when the bytes are not PNG, JPEG, or WebP.
pub fn marked(bytes: &[u8], from_reference_photo: bool) -> Result<Option<Vec<u8>>> {
    let earlier = read(bytes).is_some_and(|mark| mark.from_reference_photo);
    let json = serde_json::to_vec(&new_mark(from_reference_photo || earlier))?;
    if let Some(chunks) = webp_chunks(bytes) {
        let Some(header) = chunks
            .first()
            .and_then(|(kind, data)| webp_header(kind, data))
        else {
            return Ok(None);
        };
        let mut out = bytes[..12].to_vec();
        webp_chunk(&mut out, b"VP8X", &header);
        let has_xmp = chunks.iter().any(|(kind, _)| *kind == WEBP_XMP);
        for (kind, data) in chunks
            .iter()
            .filter(|(kind, _)| *kind != WEBP_MARK && *kind != b"VP8X")
        {
            match merged_xmp(data).filter(|_| *kind == WEBP_XMP) {
                Some(packet) => webp_chunk(&mut out, kind, &packet),
                None => webp_chunk(&mut out, kind, data),
            }
        }
        if !has_xmp {
            webp_chunk(&mut out, WEBP_XMP, xmp().as_bytes());
        }
        webp_chunk(&mut out, WEBP_MARK, &json);
        let size = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&size.to_le_bytes());
        return Ok(Some(out));
    }
    if let Some(chunks) = png_chunks(bytes) {
        let has_xmp = chunks.iter().any(|chunk| chunk.key() == Some(XMP_KEY));
        let mut out = PNG.to_vec();
        for chunk in &chunks {
            if matches!(chunk.key(), Some(MARK_KEY | OLD_MARK_KEY)) {
                continue;
            }
            let prefix = [XMP_KEY, b"\0\0\0\0\0"].concat();
            if chunk.kind == b"iTXt" {
                if let Some(packet) = chunk
                    .data
                    .strip_prefix(prefix.as_slice())
                    .and_then(merged_xmp)
                {
                    write_chunk(&mut out, b"iTXt", &[prefix.as_slice(), &packet].concat());
                    continue;
                }
            }
            if chunk.kind == b"IEND" {
                write_chunk(&mut out, b"tEXt", &[MARK_KEY, b"\0", &json].concat());
                if !has_xmp {
                    let packet = xmp();
                    write_chunk(
                        &mut out,
                        b"iTXt",
                        &[XMP_KEY, b"\0\0\0\0\0", packet.as_bytes()].concat(),
                    );
                }
            }
            out.extend(chunk.raw);
        }
        return Ok(Some(out));
    }
    let Some((segments, body)) = jpeg_segments(bytes) else {
        return Ok(None);
    };
    let has_xmp = segments
        .iter()
        .any(|(marker, raw)| *marker == 0xe1 && raw[4..].starts_with(JPEG_XMP));
    let mut out = vec![0xff, 0xd8];
    for (marker, raw) in &segments {
        if *marker == 0xfe
            && (raw[4..].starts_with(JPEG_MARK) || raw[4..].starts_with(OLD_JPEG_MARK))
        {
            continue;
        }
        if *marker == 0xe1 {
            if let Some(packet) = raw[4..].strip_prefix(JPEG_XMP).and_then(merged_xmp) {
                if JPEG_XMP.len() + packet.len() + 2 > u16::MAX as usize {
                    return Ok(None);
                }
                write_segment(&mut out, 0xe1, &[JPEG_XMP, &packet].concat());
                continue;
            }
        }
        out.extend(*raw);
    }
    if !has_xmp {
        write_segment(&mut out, 0xe1, &[JPEG_XMP, xmp().as_bytes()].concat());
    }
    write_segment(&mut out, 0xfe, &[JPEG_MARK, &json].concat());
    out.extend(&bytes[body..]);
    Ok(Some(out))
}

/// Check the actual XMP property, not occurrences of the URI in prompt text.
fn source_label(packet: &[u8]) -> Option<bool> {
    let xml = roxmltree::Document::parse(std::str::from_utf8(packet).ok()?).ok()?;
    let key = (
        "http://iptc.org/std/Iptc4xmpExt/2008-02-29/",
        "DigitalSourceType",
    );
    let mut found = false;
    for node in xml.descendants().filter(|n| n.is_element()) {
        let value = if node.has_tag_name(key) {
            Some(node.text()?)
        } else {
            node.attribute(key)
        };
        if let Some(value) = value {
            if value != DIGITAL_SOURCE_TYPE {
                return None;
            }
            found = true;
        }
    }
    Some(found)
}

fn verified_xmp(bytes: &[u8]) -> bool {
    let packets: Vec<&[u8]> = if let Some(chunks) = png_chunks(bytes) {
        let prefix = [XMP_KEY, b"\0\0\0\0\0"].concat();
        chunks
            .iter()
            .filter(|chunk| chunk.key() == Some(XMP_KEY))
            .map(|chunk| {
                if chunk.kind == b"iTXt" {
                    chunk
                        .data
                        .strip_prefix(prefix.as_slice())
                        .unwrap_or_default()
                } else {
                    &[]
                }
            })
            .collect()
    } else if let Some((segments, _)) = jpeg_segments(bytes) {
        segments
            .iter()
            .filter(|(kind, _)| *kind == 0xe1)
            .filter_map(|(_, raw)| raw[4..].strip_prefix(JPEG_XMP))
            .collect()
    } else if let Some(chunks) = webp_chunks(bytes) {
        chunks
            .iter()
            .filter(|(kind, _)| *kind == WEBP_XMP)
            .map(|(_, data)| *data)
            .collect()
    } else {
        return false;
    };
    matches!(packets.as_slice(), [packet] if source_label(packet) == Some(true))
}

/// Only verified bytes enter outputs. Staging and the final rename share a filesystem.
pub(crate) fn publish(paths: &AppPaths, path: &Path, bytes: &[u8], derived: bool) -> Result<()> {
    if path.parent() != Some(paths.outputs_dir().as_path()) || path.exists() {
        return Err(Error::msg(
            "a generated image needs a new file in the outputs folder",
        ));
    }
    let invalid = || Error::msg("could not verify both AI labels on the generated image");
    let out = marked(bytes, derived)?.ok_or_else(invalid)?;
    let mut staged = tempfile::NamedTempFile::new_in(&paths.home)?;
    staged.write_all(&out)?;
    staged.flush()?;
    let saved = std::fs::read(staged.path())?;
    let mark = read(&saved).ok_or_else(invalid)?;
    if saved != out
        || mark != new_mark(derived || read(bytes).is_some_and(|m| m.from_reference_photo))
        || !verified_xmp(&saved)
    {
        return Err(invalid());
    }
    let record = GeneratedImage {
        sha256: digest(&saved),
        from_reference_photo: mark.from_reference_photo,
    };
    std::fs::create_dir_all(paths.generated_images_dir())?;
    let record_path = record_name(paths, path).ok_or_else(invalid)?;
    let mut metadata = tempfile::NamedTempFile::new_in(&paths.home)?;
    serde_json::to_writer(&mut metadata, &record)?;
    metadata.flush()?;
    metadata
        .persist_noclobber(&record_path)
        .map_err(|e| e.error)?;
    if let Err(e) = staged.persist_noclobber(path) {
        let _ = std::fs::remove_file(record_path);
        return Err(e.error.into());
    }
    Ok(())
}

/// Drops the record of a generated image that is being deleted.
pub(crate) fn forget(paths: &AppPaths, path: &Path) {
    if let Some(record) = record_path(paths, path) {
        let _ = std::fs::remove_file(record);
    }
}

fn digest(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(Sha256::digest(bytes))
}

/// Records belong to one file in the outputs folder, so a copy elsewhere is never trusted.
fn record_path(paths: &AppPaths, path: &Path) -> Option<PathBuf> {
    let outputs = paths.outputs_dir().canonicalize().ok()?;
    let file = path.canonicalize().ok()?;
    if file.parent() != Some(outputs.as_path()) {
        return None;
    }
    record_name(paths, &file)
}

fn record_name(paths: &AppPaths, file: &Path) -> Option<PathBuf> {
    let mut name = file.file_name()?.to_os_string();
    name.push(".json");
    Some(paths.generated_images_dir().join(name))
}

/// Whether an input image may be a photo of a real person. Only images this app generated
/// without any such photo, and recorded itself, count as synthetic.
pub fn may_be_real_photo(paths: &AppPaths, path: &Path) -> bool {
    !recorded_synthetic(paths, path).unwrap_or(false)
}

fn recorded_synthetic(paths: &AppPaths, path: &Path) -> Option<bool> {
    let record: GeneratedImage =
        serde_json::from_slice(&std::fs::read(record_path(paths, path)?).ok()?).ok()?;
    if record.from_reference_photo {
        return Some(false);
    }
    let bytes = std::fs::read(path).ok()?;
    let mark = read(&bytes)?;
    Some(!mark.from_reference_photo && digest(&bytes) == record.sha256)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(extra: &[(&[u8], &[u8])]) -> Vec<u8> {
        let mut out = PNG.to_vec();
        write_chunk(&mut out, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
        for (kind, data) in extra {
            write_chunk(&mut out, kind, data);
        }
        write_chunk(&mut out, b"IEND", b"");
        out
    }

    #[test]
    fn marks_webp() {
        let webp = |chunks: &[(&[u8], &[u8])]| {
            let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
            for (kind, data) in chunks {
                webp_chunk(&mut out, kind, data);
            }
            out
        };
        let lossless = [&[0x2f][..], &(63u32 | 31 << 14 | 1 << 28).to_le_bytes()].concat();
        let source = webp(&[(b"VP8L", &lossless)]);
        assert_eq!(read(&source), None);
        let once = marked(&source, true).unwrap().unwrap();
        let twice = marked(&once, false).unwrap().unwrap();
        assert_eq!(once, twice);
        assert!(verified_xmp(&twice));
        assert!(read(&twice).unwrap().from_reference_photo);
        let chunks = webp_chunks(&twice).unwrap();
        assert_eq!(
            chunks[0],
            (&b"VP8X"[..], &[0x14, 0, 0, 0, 63, 0, 0, 31, 0, 0][..])
        );
        assert_eq!(chunks[1], (&b"VP8L"[..], lossless.as_slice()));
        assert_eq!(chunks[2].0, WEBP_XMP);
        assert!(String::from_utf8_lossy(chunks[2].1).contains(DIGITAL_SOURCE_TYPE));
        assert_eq!(chunks.len(), 4);

        let lossy = [0, 0, 0, 0x9d, 0x01, 0x2a, 64, 0, 32, 0];
        assert_eq!(
            webp_header(b"VP8 ", &lossy).unwrap(),
            [0x04, 0, 0, 0, 63, 0, 0, 31, 0, 0]
        );
        assert_eq!(
            webp_header(b"VP8L", &[0x2f, 0, 0, 0, 0]).unwrap()[0],
            WEBP_XMP_FLAG
        );
        let own = b"<rdf:RDF xmlns:rdf=\"r\"><rdf:Description keep=\"1\"/></rdf:RDF>";
        let kept = marked(
            &webp(&[
                (b"VP8X", &[0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
                (WEBP_XMP, own),
            ]),
            false,
        )
        .unwrap()
        .unwrap();
        let chunks = webp_chunks(&kept).unwrap();
        assert_eq!((chunks[0].1[0], chunks.len()), (0x0c, 3));
        let text = String::from_utf8_lossy(chunks[1].1);
        assert!(text.contains("keep=\"1\"") && text.contains(DIGITAL_SOURCE_TYPE));

        for broken in [
            webp(&[]),
            webp(&[(b"VP8L", b"abc")]),
            webp(&[(b"VP8 ", &[0, 0, 0, 0x9d, 0x01, 0x2a, 0, 0, 0, 0])]),
        ] {
            assert_eq!(marked(&broken, false).unwrap(), None);
        }
    }

    #[test]
    fn marks_png_and_keeps_prompt_metadata() {
        let source = png(&[(b"tEXt", b"parameters\0a harbor"), (b"tEXt", b"nokey")]);
        assert_eq!(read(&source), None);
        let out = marked(&source, false).unwrap().unwrap();
        let mark = read(&out).unwrap();
        assert!(mark.ai_generated && !mark.from_reference_photo);
        let chunks = png_chunks(&out).unwrap();
        assert_eq!(chunks[1].data, b"parameters\0a harbor");
        assert!(chunks.iter().any(|chunk| chunk.key() == Some(XMP_KEY)));
        for chunk in &chunks {
            let mut crc = flate2::Crc::new();
            crc.update(&chunk.raw[4..chunk.raw.len() - 4]);
            assert_eq!(chunk.raw[chunk.raw.len() - 4..], crc.sum().to_be_bytes());
        }
        let again = marked(&out, true).unwrap().unwrap();
        assert!(read(&again).unwrap().from_reference_photo);
        assert_eq!(read(&again).unwrap().generator, "Storyloom");
        let third = marked(&again, false).unwrap().unwrap();
        assert_eq!(third, again);

        let own = "<rdf:RDF xmlns:rdf=\"r\"><rdf:Description keep=\"1\"/></rdf:RDF>";
        let kept = png(&[(b"iTXt", &[XMP_KEY, b"\0\0\0\0\0", own.as_bytes()].concat())]);
        let kept = marked(&kept, false).unwrap().unwrap();
        let text = String::from_utf8_lossy(&kept);
        assert!(text.contains("keep=\"1\"") && text.contains(DIGITAL_SOURCE_TYPE));
        assert_eq!(marked(&kept, false).unwrap().unwrap(), kept);
        assert_eq!(merged_xmp(b"<rdf:RDF/> </rdf:RDF>"), None);
        assert_eq!(merged_xmp(b"nothing"), None);

        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let path = paths.outputs_dir().join("image-1.png");
        std::fs::write(&path, &source).unwrap();
        assert!(may_be_real_photo(&paths, &path));
        std::fs::remove_file(&path).unwrap();
        publish(&paths, &path, &source, false).unwrap();
        assert!(!may_be_real_photo(&paths, &path));
        let copy = paths.outputs_dir().join("gallery-1.png");
        std::fs::copy(&path, &copy).unwrap();
        assert!(may_be_real_photo(&paths, &copy));
        let outside = paths.avatars_dir().join("image-1.png");
        std::fs::copy(&path, &outside).unwrap();
        assert!(may_be_real_photo(&paths, &outside));
        assert!(publish(&paths, &outside, &source, false).is_err());

        let original = std::fs::read(&path).unwrap();
        std::fs::write(&path, [original.as_slice(), b"x"].concat()).unwrap();
        assert!(may_be_real_photo(&paths, &path), "changed bytes lose trust");
        std::fs::write(&path, &original).unwrap();
        assert!(!may_be_real_photo(&paths, &path));
        let record = record_path(&paths, &path).unwrap();
        let partial = serde_json::json!({ "sha256": digest(&original) });
        std::fs::write(&record, partial.to_string()).unwrap();
        assert!(
            may_be_real_photo(&paths, &path),
            "a record without its source is not trusted"
        );
        std::fs::write(&record, b"{").unwrap();
        assert!(may_be_real_photo(&paths, &path));

        let mut bytes = original;
        for derived in [true, false] {
            forget(&paths, &path);
            std::fs::remove_file(&path).unwrap();
            publish(&paths, &path, &bytes, derived).unwrap();
            assert!(may_be_real_photo(&paths, &path));
            bytes = std::fs::read(&path).unwrap();
        }
        forget(&paths, &path);
        assert!(!record.exists());
        assert!(may_be_real_photo(
            &paths,
            &paths.outputs_dir().join("missing.png")
        ));
    }

    #[test]
    fn a_missing_source_field_counts_as_a_possible_real_photo() {
        let json = br#"{"ai_generated":true,"generator":"x","digital_source_type":"y"}"#;
        let data = [OLD_MARK_KEY, b"\0", json].concat();
        let source = png(&[(b"tEXt", &data)]);
        assert!(read(&source).unwrap().from_reference_photo);
        let again = marked(&source, false).unwrap().unwrap();
        assert!(read(&again).unwrap().from_reference_photo);
        assert_eq!(read(&again).unwrap().generator, "Storyloom");

        let mut jpeg = vec![0xff, 0xd8];
        write_segment(&mut jpeg, 0xfe, &[OLD_JPEG_MARK, json].concat());
        jpeg.extend([0xff, 0xda, 0, 2, 0xff, 0xd9]);
        assert!(read(&jpeg).unwrap().from_reference_photo);

        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let path = paths.outputs_dir().join("image-2.png");
        std::fs::write(&path, &source).unwrap();
        std::fs::create_dir_all(paths.generated_images_dir()).unwrap();
        let record =
            serde_json::json!({ "sha256": digest(&source), "from_reference_photo": false });
        std::fs::write(record_path(&paths, &path).unwrap(), record.to_string()).unwrap();
        assert!(may_be_real_photo(&paths, &path));
    }

    #[test]
    fn jpeg_keeps_existing_xmp_and_record_failure_publishes_nothing() {
        let mut jpeg = vec![0xff, 0xd8];
        let packet = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description keep="yes"/></rdf:RDF>"#;
        write_segment(&mut jpeg, 0xe1, &[JPEG_XMP, packet].concat());
        jpeg.extend([0xff, 0xda, 0, 2, 0xff, 0xd9]);
        let out = marked(&jpeg, false).unwrap().unwrap();
        assert!(verified_xmp(&out));
        assert!(String::from_utf8_lossy(&out).contains("keep=\"yes\""));
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        std::fs::create_dir_all(paths.generated_images_dir()).unwrap();
        let destination = paths.outputs_dir().join("blocked.jpg");
        let record = record_name(&paths, &destination).unwrap();
        std::fs::write(&record, b"existing").unwrap();
        assert!(publish(&paths, &destination, &jpeg, false).is_err());
        assert!(!destination.exists());
        assert_eq!(std::fs::read(&record).unwrap(), b"existing");
    }

    #[test]
    fn marks_jpeg_and_leaves_unknown_bytes() {
        let mut source = vec![0xff, 0xd8];
        write_segment(&mut source, 0xfe, b"parameters: harbor");
        source.extend([0xff, 0xda, 0, 2, 0xff, 0xd9]);
        assert_eq!(read(&source), None);
        let out = marked(&source, false).unwrap().unwrap();
        assert!(read(&out).unwrap().ai_generated);
        assert!(verified_xmp(&out));
        assert_eq!(marked(&out, false).unwrap().unwrap(), out);
        let (segments, _) = jpeg_segments(&out).unwrap();
        assert_eq!(&segments[0].1[4..], b"parameters: harbor");

        for bytes in [
            &b"png"[..],
            PNG,
            b"\xff\xd8\x00\x00",
            b"\xff\xd8\xff\xe0\x00\x01",
        ] {
            assert_eq!(marked(bytes, false).unwrap(), None);
        }
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let path = paths.outputs_dir().join("fake.png");
        for bad in [
            b"png".to_vec(),
            png(&[(
                b"iTXt",
                &[XMP_KEY, b"\0\0\0\0\0", DIGITAL_SOURCE_TYPE.as_bytes()].concat(),
            )]),
        ] {
            assert!(publish(&paths, &path, &bad, false).is_err());
            assert!(!path.exists());
            assert!(!record_name(&paths, &path).unwrap().exists());
        }
    }
}
