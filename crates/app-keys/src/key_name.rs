use std::fmt;

/// The key of a chord, named the way gpui names keys: `"f"`, `"space"`, `"left"`,
/// `"f11"`, `","`.
///
/// An inline fixed-capacity name rather than `&'static str` or `String`, for one reason:
/// the registry's default chords are `const` items (so they cannot allocate) and the
/// shortcut editor records chords at runtime (so they cannot borrow a `'static`). Sixteen
/// bytes holds every key name any platform produces — the longest gpui names are
/// `printscreen` (11) and `pagedown` (8) — and keeps [`crate::Shortcut`] `Copy`,
/// comparable and hashable, which is what lets one type serve both.
///
/// Always lowercase: [`KeyName::new`] lowercases ASCII as it copies, so `"F"` and `"f"`
/// are one key and a file written with either reads back the same.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyName {
    bytes: [u8; KeyName::CAPACITY],
    len: u8,
}

impl KeyName {
    /// How long a key name may be. Not a limit any real key comes near; see the type's
    /// doc. [`crate::chord::parse`] rejects anything longer rather than silently
    /// shortening it, and `every_key_a_platform_can_name_fits` pins the headroom.
    pub const CAPACITY: usize = 16;

    /// The key with this name, lowercased.
    ///
    /// `const`, so the registry's defaults (`Shortcut::plain("space")`) stay `const`
    /// items. A name longer than [`KeyName::CAPACITY`] is cut to it, which can only
    /// produce a key that matches nothing: every caller that takes a name from outside
    /// this process goes through [`crate::chord::parse`], which rejects it instead.
    pub const fn new(name: &str) -> Self {
        let source = name.as_bytes();
        let mut bytes = [0u8; Self::CAPACITY];
        let mut len = 0;
        while len < source.len() && len < Self::CAPACITY {
            bytes[len] = source[len].to_ascii_lowercase();
            len += 1;
        }
        Self {
            bytes,
            len: len as u8,
        }
    }

    /// The name back. `""` for a name that was cut mid-character, which no key produces
    /// and which matches nothing.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `f1`..`f24`: a key that can never be part of typed text, which is what lets F11
    /// work while a text box has the focus.
    pub fn is_function_key(&self) -> bool {
        let Some(number) = self.as_str().strip_prefix('f') else {
            return false;
        };
        !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit())
    }

    /// The key as a human reads it: arrows as arrows, names capitalised, a single
    /// character as itself.
    ///
    /// Written without spaces (`PageUp`, not `Page Up`) because a space separates the
    /// parts of a chord: a label with one in it would not parse back, and
    /// [`crate::chord`]'s round-trip property is worth more than the prettier spelling.
    pub fn label(&self) -> String {
        match self.as_str() {
            "left" => "←".to_string(),
            "right" => "→".to_string(),
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            "escape" => "Esc".to_string(),
            "pageup" => "PageUp".to_string(),
            "pagedown" => "PageDown".to_string(),
            "printscreen" => "Print".to_string(),
            "capslock" => "CapsLock".to_string(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            }
        }
    }
}

impl fmt::Debug for KeyName {
    /// `KeyName("space")` rather than sixteen bytes and a length.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "KeyName({:?})", self.as_str())
    }
}

impl fmt::Display for KeyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_round_trips_and_is_lowercased() {
        assert_eq!(KeyName::new("space").as_str(), "space");
        assert_eq!(KeyName::new("F11").as_str(), "f11");
        assert_eq!(KeyName::new("K").as_str(), "k");
        assert_eq!(KeyName::new(",").as_str(), ",");
        assert!(KeyName::new("").is_empty());
    }

    /// The capacity is headroom, not a limit anything bumps into.
    #[test]
    fn every_key_a_platform_can_name_fits() {
        for name in [
            "space",
            "enter",
            "escape",
            "tab",
            "backspace",
            "delete",
            "insert",
            "home",
            "end",
            "pageup",
            "pagedown",
            "printscreen",
            "capslock",
            "left",
            "right",
            "up",
            "down",
            "f24",
        ] {
            assert_eq!(KeyName::new(name).as_str(), name, "{name} does not fit");
        }
    }

    #[test]
    fn a_name_too_long_to_hold_matches_nothing() {
        let absurd = KeyName::new("thiskeydoesnotexistanywhere");
        assert_ne!(absurd.as_str(), "thiskeydoesnotexistanywhere");
        assert_eq!(absurd.as_str().len(), KeyName::CAPACITY);
    }

    #[test]
    fn f_the_letter_is_not_a_function_key() {
        assert!(!KeyName::new("f").is_function_key());
        assert!(!KeyName::new("flat").is_function_key());
        assert!(KeyName::new("f1").is_function_key());
        assert!(KeyName::new("f12").is_function_key());
    }

    #[test]
    fn keys_are_spelled_the_way_a_user_reads_them() {
        assert_eq!(KeyName::new("space").label(), "Space");
        assert_eq!(KeyName::new("f11").label(), "F11");
        assert_eq!(KeyName::new("left").label(), "←");
        assert_eq!(KeyName::new("escape").label(), "Esc");
        assert_eq!(KeyName::new("pagedown").label(), "PageDown");
        assert_eq!(KeyName::new(",").label(), ",");
    }

    #[test]
    fn a_name_prints_as_itself() {
        assert_eq!(format!("{}", KeyName::new("space")), "space");
        assert_eq!(format!("{:?}", KeyName::new("space")), "KeyName(\"space\")");
    }
}
