//! Strict lower-case hex decoding of a SHA-256 digest (exactly 64 characters).

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => c.checked_sub(b'0'),
        b'a'..=b'f' => c.checked_sub(b'a').and_then(|v| v.checked_add(10)),
        _ => None,
    }
}

pub(super) fn decode_32(raw: &str) -> Option<[u8; 32]> {
    let bytes = raw.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0_u8; 32];
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    for (slot, [hi, lo]) in out.iter_mut().zip(pairs) {
        *slot = nibble(*hi)?.checked_mul(16)?.checked_add(nibble(*lo)?)?;
    }
    Some(out)
}

#[cfg(test)]
pub(super) fn encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let bytes: [u8; 32] = core::array::from_fn(|i| u8::try_from(i * 7).unwrap());
        assert_eq!(decode_32(&encode(&bytes)).unwrap(), bytes);
    }

    #[test]
    fn rejects() {
        assert!(decode_32("").is_none());
        assert!(decode_32(&"0".repeat(63)).is_none());
        assert!(decode_32(&"A".repeat(64)).is_none());
        assert!(decode_32(&"g".repeat(64)).is_none());
    }
}
