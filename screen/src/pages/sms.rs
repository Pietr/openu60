//! SMS thread grouping and text-wrapping helpers shared by the Material Design SMS views.

use crate::gfx::{FontId, Fonts};
use crate::model::{Sms, Status};

/// One conversation: messages with one number, oldest first.
pub struct Thread<'a> {
    pub key: u64,
    pub number: &'a str,
    pub msgs: Vec<&'a Sms>,
    pub unread: usize,
}

/// Stable id of a conversation (survives new messages reordering the list).
pub fn thread_key(number: &str) -> u64 {
    number.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

pub fn threads(s: &Status) -> Vec<Thread<'_>> {
    let mut out: Vec<Thread> = Vec::new();
    // `s.sms` is newest first, so threads come out ordered by their latest message.
    for m in &s.sms {
        let key = thread_key(&m.number);
        match out.iter_mut().find(|t| t.key == key) {
            Some(t) => t.msgs.push(m),
            None => out.push(Thread { key, number: &m.number, msgs: vec![m], unread: 0 }),
        }
    }
    for t in &mut out {
        t.msgs.reverse();
        t.unread = t.msgs.iter().filter(|m| m.unread).count();
    }
    out
}

/// Breaks text into lines no wider than `max` (by character; CJK has no spaces).
pub fn wrap(fonts: &Fonts, text: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        let mut w = 0.0;
        for ch in para.chars() {
            let cw = fonts.measure(FontId::Sans, &ch.to_string(), size);
            if w + cw > max && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                w = 0.0;
            }
            line.push(ch);
            w += cw;
        }
        lines.push(line);
    }
    lines
}
