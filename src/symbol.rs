//! One symbol per folded scalar. The same encoding is used during the
//! build and by the runtime normalizer for sequences spanning scalars.
use unicode_general_category::{get_general_category, GeneralCategory::*};

pub const JOIN: u8 = 255;
pub const EXPAND: u8 = 254;
pub const DOUBLE_S: u8 = 253;

// ASCII letters and digits affect the rolling hash. Other word characters
// contribute only their UTF-8 width (1..=4). Zero is a word boundary.
pub fn encode(c: char) -> u8 {
    if c.is_ascii_alphanumeric() {
        c as u8
    } else if c == '_'
        || matches!(
            get_general_category(c),
            UppercaseLetter
                | LowercaseLetter
                | TitlecaseLetter
                | ModifierLetter
                | OtherLetter
                | DecimalNumber
                | LetterNumber
                | OtherNumber
        )
    {
        c.len_utf8() as u8
    } else {
        0
    }
}
