//! `multipart/form-data` with one file part. The boundary is checked against the data so the
//! body can never be ambiguous.

const BASE_BOUNDARY: &str = "starter-pack-relay-boundary";

fn boundary_for(data: &[u8]) -> Option<String> {
    (0_u8..16).map(|n| format!("{BASE_BOUNDARY}-{n}")).find(|b| {
        let marker = format!("--{b}");
        !data.windows(marker.len()).any(|w| w == marker.as_bytes())
    })
}

/// `(content type, body)`. `file_name` must already be a safe ASCII name.
pub(super) fn single_file(file_name: &str, data: &[u8]) -> Option<(String, Vec<u8>)> {
    if !file_name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
    {
        return None;
    }
    let boundary = boundary_for(data)?;
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: image/png\r\n\r\n"
    );
    let tail = format!("\r\n--{boundary}--\r\n");
    let mut body = Vec::with_capacity(head.len().saturating_add(data.len()).saturating_add(tail.len()));
    body.extend_from_slice(head.as_bytes());
    body.extend_from_slice(data);
    body.extend_from_slice(tail.as_bytes());
    Some((format!("multipart/form-data; boundary={boundary}"), body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avoids_colliding_boundary() {
        let data = format!("xx--{BASE_BOUNDARY}-0yy");
        let (ct, body) = single_file("graph-1.png", data.as_bytes()).unwrap();
        assert!(ct.ends_with("-1"));
        assert!(body.ends_with(format!("--{BASE_BOUNDARY}-1--\r\n").as_bytes()));
    }

    #[test]
    fn rejects_unsafe_names() {
        assert!(single_file("a\"; x=\"y.png", b"d").is_none());
        assert!(single_file("a\r\nb.png", b"d").is_none());
    }
}
