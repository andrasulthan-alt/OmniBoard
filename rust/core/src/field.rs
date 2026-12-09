//! What kind of text field the keyboard is typing into.
//!
//! Android describes a field with two numbers, `EditorInfo.inputType` and
//! `EditorInfo.imeOptions`. The constants below are copied from the Android SDK
//! so this module needs no Android code and can be tested anywhere.

use serde::Serialize;

// InputType
const TYPE_MASK_CLASS: i32 = 0x0000_000f;
const TYPE_MASK_VARIATION: i32 = 0x0000_0ff0;
const TYPE_CLASS_TEXT: i32 = 1;
const TYPE_CLASS_NUMBER: i32 = 2;
const TYPE_CLASS_PHONE: i32 = 3;
const TYPE_CLASS_DATETIME: i32 = 4;
const TYPE_TEXT_FLAG_MULTI_LINE: i32 = 0x0002_0000;
const TYPE_TEXT_FLAG_IME_MULTI_LINE: i32 = 0x0004_0000;
const TYPE_TEXT_VARIATION_PASSWORD: i32 = 0x0000_0080;
const TYPE_TEXT_VARIATION_VISIBLE_PASSWORD: i32 = 0x0000_0090;
const TYPE_TEXT_VARIATION_WEB_PASSWORD: i32 = 0x0000_00e0;
const TYPE_NUMBER_VARIATION_PASSWORD: i32 = 0x0000_0010;

// EditorInfo.imeOptions
const IME_MASK_ACTION: i32 = 0x0000_00ff;
const IME_ACTION_UNSPECIFIED: i32 = 0;
const IME_ACTION_NONE: i32 = 1;
const IME_ACTION_GO: i32 = 2;
const IME_ACTION_SEARCH: i32 = 3;
const IME_ACTION_SEND: i32 = 4;
const IME_ACTION_NEXT: i32 = 5;
const IME_ACTION_DONE: i32 = 6;
const IME_ACTION_PREVIOUS: i32 = 7;
const IME_FLAG_NO_PERSONALIZED_LEARNING: i32 = 0x0100_0000;
const IME_FLAG_NO_ENTER_ACTION: i32 = 0x4000_0000;

/// Icon drawn on the enter key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EnterIcon {
    Return,
    Search,
    Go,
    Send,
    Next,
    Previous,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct FieldInfo {
    /// Password field, or the app asked the keyboard not to learn from it.
    /// Nothing is remembered here and the space bar shows a hollow dot.
    pub private: bool,
    /// Numbers, phone numbers and dates open on the symbols page.
    pub numeric: bool,
    /// The field holds several lines: up/down moves the cursor between lines.
    pub multi_line: bool,
    /// `performEditorAction` code for the enter key, or `None` for a new line.
    pub enter_action: Option<i32>,
    pub enter_icon: EnterIcon,
}

impl Default for FieldInfo {
    fn default() -> Self {
        info(TYPE_CLASS_TEXT, 0)
    }
}

pub fn info(input_type: i32, ime_options: i32) -> FieldInfo {
    let class = input_type & TYPE_MASK_CLASS;
    let variation = input_type & TYPE_MASK_VARIATION;
    let password = (class == TYPE_CLASS_TEXT
        && (variation == TYPE_TEXT_VARIATION_PASSWORD
            || variation == TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            || variation == TYPE_TEXT_VARIATION_WEB_PASSWORD))
        || (class == TYPE_CLASS_NUMBER && variation == TYPE_NUMBER_VARIATION_PASSWORD);
    let no_learning = ime_options & IME_FLAG_NO_PERSONALIZED_LEARNING != 0;
    let numeric = matches!(
        class,
        TYPE_CLASS_NUMBER | TYPE_CLASS_PHONE | TYPE_CLASS_DATETIME
    );
    let multi_line = class == TYPE_CLASS_TEXT
        && input_type & (TYPE_TEXT_FLAG_MULTI_LINE | TYPE_TEXT_FLAG_IME_MULTI_LINE) != 0;
    let enter_action = enter_action(ime_options);
    FieldInfo {
        private: password || no_learning,
        numeric,
        multi_line,
        enter_action,
        enter_icon: enter_icon(enter_action),
    }
}

fn enter_action(ime_options: i32) -> Option<i32> {
    if ime_options & IME_FLAG_NO_ENTER_ACTION != 0 {
        return None;
    }
    match ime_options & IME_MASK_ACTION {
        IME_ACTION_UNSPECIFIED | IME_ACTION_NONE => None,
        action => Some(action),
    }
}

fn enter_icon(action: Option<i32>) -> EnterIcon {
    match action {
        Some(IME_ACTION_SEARCH) => EnterIcon::Search,
        Some(IME_ACTION_GO) => EnterIcon::Go,
        Some(IME_ACTION_SEND) => EnterIcon::Send,
        Some(IME_ACTION_NEXT) => EnterIcon::Next,
        Some(IME_ACTION_PREVIOUS) => EnterIcon::Previous,
        Some(IME_ACTION_DONE) => EnterIcon::Done,
        _ => EnterIcon::Return,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT_CAP_SENTENCES: i32 = 0x4000;

    #[test]
    fn plain_text_is_not_private() {
        let f = info(TYPE_CLASS_TEXT | TEXT_CAP_SENTENCES, 0);
        assert!(!f.private);
        assert!(!f.numeric);
        assert!(!f.multi_line);
        assert_eq!(f.enter_action, None);
        assert_eq!(f.enter_icon, EnterIcon::Return);
    }

    #[test]
    fn passwords_are_private() {
        for v in [
            TYPE_TEXT_VARIATION_PASSWORD,
            TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
            TYPE_TEXT_VARIATION_WEB_PASSWORD,
        ] {
            assert!(info(TYPE_CLASS_TEXT | v, 0).private, "variation {v:#x}");
        }
        let pin = info(TYPE_CLASS_NUMBER | TYPE_NUMBER_VARIATION_PASSWORD, 0);
        assert!(pin.private);
        assert!(pin.numeric);
    }

    #[test]
    fn email_is_not_a_password() {
        // TYPE_TEXT_VARIATION_EMAIL_ADDRESS = 0x20 shares no bits that matter.
        assert!(!info(TYPE_CLASS_TEXT | 0x20, 0).private);
    }

    #[test]
    fn no_learning_flag_is_private() {
        assert!(info(TYPE_CLASS_TEXT, IME_FLAG_NO_PERSONALIZED_LEARNING).private);
    }

    #[test]
    fn numbers_phone_and_dates_open_symbols() {
        assert!(info(TYPE_CLASS_NUMBER, 0).numeric);
        assert!(info(TYPE_CLASS_PHONE, 0).numeric);
        assert!(info(TYPE_CLASS_DATETIME, 0).numeric);
        assert!(!info(TYPE_CLASS_TEXT, 0).numeric);
    }

    #[test]
    fn multi_line_only_for_text() {
        assert!(info(TYPE_CLASS_TEXT | TYPE_TEXT_FLAG_MULTI_LINE, 0).multi_line);
        assert!(info(TYPE_CLASS_TEXT | TYPE_TEXT_FLAG_IME_MULTI_LINE, 0).multi_line);
        assert!(!info(TYPE_CLASS_NUMBER | TYPE_TEXT_FLAG_MULTI_LINE, 0).multi_line);
    }

    #[test]
    fn enter_actions() {
        let f = info(TYPE_CLASS_TEXT, IME_ACTION_SEARCH);
        assert_eq!(f.enter_action, Some(IME_ACTION_SEARCH));
        assert_eq!(f.enter_icon, EnterIcon::Search);
        assert_eq!(
            info(TYPE_CLASS_TEXT, IME_ACTION_SEND).enter_icon,
            EnterIcon::Send
        );
        assert_eq!(
            info(TYPE_CLASS_TEXT, IME_ACTION_GO).enter_icon,
            EnterIcon::Go
        );
        assert_eq!(
            info(TYPE_CLASS_TEXT, IME_ACTION_NEXT).enter_icon,
            EnterIcon::Next
        );
        assert_eq!(
            info(TYPE_CLASS_TEXT, IME_ACTION_PREVIOUS).enter_icon,
            EnterIcon::Previous
        );
        assert_eq!(
            info(TYPE_CLASS_TEXT, IME_ACTION_DONE).enter_icon,
            EnterIcon::Done
        );
        assert_eq!(info(TYPE_CLASS_TEXT, IME_ACTION_NONE).enter_action, None);
    }

    #[test]
    fn no_enter_action_flag_means_new_line() {
        let f = info(TYPE_CLASS_TEXT, IME_ACTION_SEND | IME_FLAG_NO_ENTER_ACTION);
        assert_eq!(f.enter_action, None);
        assert_eq!(f.enter_icon, EnterIcon::Return);
    }
}
