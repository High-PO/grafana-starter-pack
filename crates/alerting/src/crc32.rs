//! CRC-32 (IEEE 802.3, reflected, polynomial 0xEDB88320): the same checksum as Go's
//! `hash/crc32.ChecksumIEEE`, so panel ids stay stable across implementations.

const POLY: u32 = 0xEDB8_8320;

pub(crate) fn ieee(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let lsb_set = crc & 1 == 1;
            crc = crc.wrapping_shr(1);
            if lsb_set {
                crc ^= POLY;
            }
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::ieee;

    #[test]
    fn known_vectors() {
        assert_eq!(ieee(b""), 0);
        assert_eq!(ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(ieee(b"The quick brown fox jumps over the lazy dog"), 0x414F_A339);
    }
}
