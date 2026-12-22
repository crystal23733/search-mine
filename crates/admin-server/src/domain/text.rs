use super::AdminError;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

pub fn display_name(value: &str) -> Result<String, AdminError> {
    bounded(value, 2, 32)
}

pub fn passkey_label(value: &str) -> Result<String, AdminError> {
    bounded(value, 1, 32)
}

/// The start of a player's name. One letter would match too many people to be a search.
pub fn nickname_prefix(value: &str) -> Result<String, AdminError> {
    bounded(value, 2, 16)
}

fn bounded(value: &str, min: usize, max: usize) -> Result<String, AdminError> {
    if value.len() > 1024 {
        return Err(AdminError::Invalid);
    }
    let value: String = value.trim().nfc().collect();
    let length = value.graphemes(true).count();
    if !(min..=max).contains(&length) || value.len() > 512 || value.chars().any(hidden) {
        return Err(AdminError::Invalid);
    }
    Ok(value)
}

/// Control, zero-width and direction characters could make one operator look like another.
fn hidden(value: char) -> bool {
    value.is_control()
        || matches!(value, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}
