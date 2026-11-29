//! Emoji: pictures (www/emoji, cut from Noto Color Emoji by
//! tools/emoji_png.py), put on a page like large letters. The same pictures
//! on every screen and in the PDF, whatever emoji the device has of its own.

use std::collections::HashSet;
use std::sync::OnceLock;

/// A picture is 136 by 128, drawn for writing 109 tall, and stands 27 below the line.
pub const WIDE: f64 = 136.0 / 109.0;
pub const TALL: f64 = 128.0 / 109.0;
pub const ABOVE: f64 = 101.0 / 109.0;

fn known() -> &'static HashSet<&'static str> {
    static KNOWN: OnceLock<HashSet<&'static str>> = OnceLock::new();
    KNOWN.get_or_init(|| include_str!("emoji.txt").lines().collect())
}

/// The emoji that starts at `index`, if one does: how many characters it
/// is, and the name of its picture. The longest there is a picture of
/// (a family, a flag, a hand of some colour, are several characters).
pub fn at(characters: &[char], index: usize) -> Option<(usize, String)> {
    let first = characters[index] as u32;
    if first < 0xa9 {
        return None;
    }
    let mut name = String::new();
    let mut best: Option<(usize, String)> = None;
    for (offset, character) in characters[index..].iter().enumerate().take(16) {
        let code = *character as u32;
        if code == 0xfe0f {
            // (the mark "as an emoji" belongs to the emoji it follows)
            if let Some((length, _)) = &mut best {
                if *length == offset {
                    *length = offset + 1;
                }
            }
            continue;
        }
        if code < 0xa9 && offset > 0 {
            break;
        }
        if !name.is_empty() {
            name.push('-');
        }
        name.push_str(&format!("{code:x}"));
        if known().contains(name.as_str()) {
            best = Some((offset + 1, name.clone()));
        }
    }
    let (length, name) = best?;
    // (a sign that is also writing, as the copyright sign, is a picture only when it is marked as one)
    let marked = characters.get(index + 1) == Some(&'\u{fe0f}');
    if first < 0x2300 && !marked {
        return None;
    }
    Some((length, name))
}
