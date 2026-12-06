//! HMAC-SHA256 with `aws-lc-rs` (constant-time comparison).

use aws_lc_rs::hmac;

fn message(timestamp: &str, body: &[u8]) -> Vec<u8> {
    let mut msg = Vec::with_capacity(timestamp.len().saturating_add(1).saturating_add(body.len()));
    msg.extend_from_slice(timestamp.as_bytes());
    msg.push(b':');
    msg.extend_from_slice(body);
    msg
}

pub(super) fn valid(secret: &[u8], timestamp: &str, body: &[u8], signature: &[u8; 32]) -> bool {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
    hmac::verify(&key, &message(timestamp, body), signature).is_ok()
}

#[cfg(test)]
pub(super) fn sign_hex(secret: &[u8], timestamp: &str, body: &[u8]) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
    super::hex::encode(hmac::sign(&key, &message(timestamp, body)).as_ref())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rfc4231_case_2() {
        // HMAC-SHA256("Jefe", "what do ya want for nothing?")
        let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, b"Jefe");
        let tag = aws_lc_rs::hmac::sign(&key, b"what do ya want for nothing?");
        assert_eq!(
            super::super::hex::encode(tag.as_ref()),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
