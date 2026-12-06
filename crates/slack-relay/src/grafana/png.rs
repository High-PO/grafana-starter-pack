//! Just enough PNG parsing to prove the bytes are a PNG of the requested size: the 8-byte
//! signature followed by an IHDR chunk whose width and height match.

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

fn be_u32(bytes: &[u8]) -> Option<u32> {
    let array: [u8; 4] = bytes.try_into().ok()?;
    Some(u32::from_be_bytes(array))
}

/// `(width, height)` from the IHDR chunk.
pub(super) fn dimensions(data: &[u8]) -> Option<(u32, u32)> {
    let rest = data.strip_prefix(SIGNATURE)?;
    let length = be_u32(rest.get(0..4)?)?;
    if length != 13 || rest.get(4..8)? != b"IHDR" {
        return None;
    }
    Some((be_u32(rest.get(8..12)?)?, be_u32(rest.get(12..16)?)?))
}

#[cfg(test)]
pub(crate) fn fake(width: u32, height: u32) -> Vec<u8> {
    let mut v = SIGNATURE.to_vec();
    v.extend_from_slice(&13_u32.to_be_bytes());
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&width.to_be_bytes());
    v.extend_from_slice(&height.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ihdr() {
        assert_eq!(dimensions(&fake(1000, 450)), Some((1000, 450)));
        assert_eq!(dimensions(b"\x89PNG"), None);
        assert_eq!(dimensions(b"GIF89a.................."), None);
        let mut wrong = fake(1, 1);
        wrong[12..16].copy_from_slice(b"IDAT");
        assert_eq!(dimensions(&wrong), None);
    }
}
