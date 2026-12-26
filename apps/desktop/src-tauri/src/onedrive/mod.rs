//! Public-client Entra authorization and immutable Graph AppFolder storage.
mod oauth;
mod store;
pub(crate) use oauth::OAuth;
pub(crate) use store::DeltaEntry;
pub(crate) use store::OneDriveStore;
pub(crate) use store::Upload;
pub(crate) fn valid_client_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
        && id.bytes().any(|b| b.is_ascii_hexdigit() && b != b'0')
}
#[cfg(test)]
pub(crate) mod tests;
