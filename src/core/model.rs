#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelView {
    pub offset: usize,
    pub units: usize,
}
pub fn validate_model(data: &[u8]) -> Option<ModelView> {
    let header = data.get(..44)?;
    let format = &header[..32];
    if !format.starts_with(b"Rime::Grammar/") || !format.contains(&0) {
        return None;
    }
    let count = u32::from_ne_bytes(header[36..40].try_into().ok()?) as usize;
    let rel = i32::from_ne_bytes(header[40..44].try_into().ok()?) as i64;
    let offset = usize::try_from(40i64.checked_add(rel)?).ok()?;
    if rel == 0 || offset < 44 || offset % 4 != 0 || count == 0 {
        return None;
    }
    let end = offset.checked_add(count.checked_mul(4)?)?;
    if end > data.len() {
        return None;
    }
    Some(ModelView {
        offset,
        units: count,
    })
}

/// Check basic model-image shape without reading the whole mapped index.
/// Yada checks node bounds and leaf types during traversal.
pub fn validate_image(data: &[u8]) -> bool {
    data.len() >= 1024 && data.len() % 1024 == 0 && data[3] & 0x80 == 0
}
