//! Universal multi-tap T9 keyboard state machine for touchscreen text, digit and symbol input.

use std::time::{Duration, Instant};

const MULTI_TAP_TIMEOUT: Duration = Duration::from_millis(850);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T9Mode {
    Lower,
    Upper,
    Digits,
    Symbols,
}

impl T9Mode {
    pub fn is_letters(self) -> bool {
        matches!(self, T9Mode::Lower | T9Mode::Upper)
    }
}

/// Target field opened in the T9 keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T9Field {
    WifiSsid2g,
    WifiKey2g,
    WifiSsid5g,
    WifiKey5g,
    WifiGuestSsid,
    WifiGuestKey,
    RelayWifiPsk,
    SmsComposeTo,
    SmsComposeBody,
    SmsReplyBody,
    SmsForwardTestDest,
    SmsFwdRuleName,
    SmsFwdRuleTarget,
    SmsFwdRuleTopic,
    AdblockAllowDomain,
    DohUpstreamUrl,
    DohTimeoutMs,
    SimModePin,
    SimChangeOldPin,
    SimChangeNewPin,
    SimPukCode,
    SimPukNewPin,
    SimUnlockNck,
    UssdCode,
    UssdReply,
    CellLtePci,
    CellLteEarfcn,
    CellNrPci,
    CellNrArfcn,
    CellNrBand,
    ApnNewName,
    ApnNewApn,
    ApnNewUser,
    ApnNewPass,
    RouterDnsPrimary,
    RouterDnsSecondary,
    RouterLanIp,
    RouterDmzIp,
    RouterDomainFilterAdd,
    PortFwdName,
    PortFwdWanPort,
    PortFwdLanIp,
    PortFwdLanPort,
    TailscaleHostname,
    DataPlanQuotaMb,
    DataPlanDailyMb,
    AtCommand,
    SchedulerNewTime,
}

/// Active multi-tap T9 editor state.
#[derive(Clone, Debug, PartialEq)]
pub struct T9State {
    pub field: T9Field,
    pub title: String,
    pub hint: String,
    pub value: String,
    /// Character index (0..=value.chars().count()) where new chars are inserted / deleted before.
    pub cursor: usize,
    pub mode: T9Mode,
    /// True when the target field accepts only numeric digits (hides Letters/Symbols tabs).
    pub digits_only: bool,
    /// Remembers last letter case when switching to Symbols or Digits and back.
    pub letters_upper: bool,
    pub max_len: usize,
    pub last_key: Option<char>,
    pub tap_idx: usize,
    pub last_tap: Option<Instant>,
}

impl Default for T9State {
    fn default() -> Self {
        Self::open(T9Field::AtCommand, "", "", "", T9Mode::Lower, 128, false)
    }
}

fn byte_index_at(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map(|(i, _)| i).unwrap_or(s.len())
}

impl T9State {
    pub fn open(
        field: T9Field,
        title: impl Into<String>,
        hint: impl Into<String>,
        initial: impl Into<String>,
        mode: T9Mode,
        max_len: usize,
        digits_only: bool,
    ) -> Self {
        let val = initial.into();
        let cursor = val.chars().count();
        let effective_mode = if digits_only { T9Mode::Digits } else { mode };
        Self {
            field,
            title: title.into(),
            hint: hint.into(),
            value: val,
            cursor,
            mode: effective_mode,
            digits_only,
            letters_upper: effective_mode == T9Mode::Upper,
            max_len: max_len.max(1),
            last_key: None,
            tap_idx: 0,
            last_tap: None,
        }
    }

    pub fn char_len(&self) -> usize {
        self.value.chars().count()
    }

    /// Commits any pending multi-tap character once the tap timeout expires.
    /// Returns true if a pending character was finalized (for triggering redraw).
    pub fn tick_commit(&mut self) -> bool {
        if let (Some(_), Some(t)) = (self.last_key, self.last_tap) {
            if t.elapsed() >= MULTI_TAP_TIMEOUT {
                self.commit_pending();
                return true;
            }
        }
        false
    }

    pub fn commit_pending(&mut self) {
        self.last_key = None;
        self.tap_idx = 0;
        self.last_tap = None;
    }

    pub fn set_symbols(&mut self) {
        if self.digits_only {
            return;
        }
        self.commit_pending();
        self.mode = T9Mode::Symbols;
    }

    /// Enters Letters mode or toggles between lowercase (`abc`) and uppercase (`ABC`) when active.
    pub fn toggle_letters(&mut self) {
        if self.digits_only {
            return;
        }
        self.commit_pending();
        if self.mode.is_letters() {
            self.letters_upper = !self.letters_upper;
        }
        self.mode = if self.letters_upper { T9Mode::Upper } else { T9Mode::Lower };
    }

    pub fn set_digits(&mut self) {
        self.commit_pending();
        self.mode = T9Mode::Digits;
    }

    /// Moves the editing cursor one character left, wrapping from 0 back to the end
    /// so every position stays reachable without a separate right-arrow button.
    pub fn cursor_left(&mut self) {
        self.commit_pending();
        let len = self.char_len();
        self.cursor = if self.cursor > 0 { self.cursor - 1 } else { len };
    }

    pub fn backspace(&mut self) {
        self.commit_pending();
        if self.cursor == 0 {
            return;
        }
        let target = self.cursor - 1;
        let start = byte_index_at(&self.value, target);
        let end = byte_index_at(&self.value, self.cursor);
        if start < end {
            self.value.replace_range(start..end, "");
            self.cursor = target;
        }
    }

    pub fn press_key(&mut self, key: char) {
        let expired = self.last_tap.map(|t| t.elapsed() >= MULTI_TAP_TIMEOUT).unwrap_or(true);
        if expired {
            self.commit_pending();
        }
        let chars = key_chars(self.mode, key);
        if chars.is_empty() {
            return;
        }
        let cur = self.cursor.min(self.char_len());
        if chars.len() == 1 {
            self.commit_pending();
            if self.char_len() < self.max_len {
                let pos = byte_index_at(&self.value, cur);
                self.value.insert(pos, chars[0]);
                self.cursor = cur + 1;
            }
            return;
        }
        if self.last_key == Some(key) && cur > 0 {
            self.tap_idx = (self.tap_idx + 1) % chars.len();
            let start = byte_index_at(&self.value, cur - 1);
            let end = byte_index_at(&self.value, cur);
            let mut buf = [0u8; 4];
            let s = chars[self.tap_idx].encode_utf8(&mut buf);
            self.value.replace_range(start..end, s);
            self.last_tap = Some(Instant::now());
        } else {
            self.commit_pending();
            if self.char_len() < self.max_len {
                let pos = byte_index_at(&self.value, cur);
                self.value.insert(pos, chars[0]);
                self.cursor = cur + 1;
                self.last_key = Some(key);
                self.tap_idx = 0;
                self.last_tap = Some(Instant::now());
            }
        }
    }

    pub fn active_candidates(&self) -> Option<(&'static [char], usize)> {
        let key = self.last_key?;
        let chars = key_chars(self.mode, key);
        if chars.len() > 1 {
            Some((chars, self.tap_idx % chars.len()))
        } else {
            None
        }
    }

    pub fn split_at_cursor(&self) -> (&str, &str) {
        let idx = byte_index_at(&self.value, self.cursor.min(self.char_len()));
        self.value.split_at(idx)
    }
}

pub fn key_chars(mode: T9Mode, key: char) -> &'static [char] {
    match mode {
        T9Mode::Lower => match key {
            '1' => &[' '],
            '2' => &['a', 'b', 'c'],
            '3' => &['d', 'e', 'f'],
            '4' => &['g', 'h', 'i'],
            '5' => &['j', 'k', 'l'],
            '6' => &['m', 'n', 'o'],
            '7' => &['p', 'q', 'r', 's'],
            '8' => &['t', 'u', 'v'],
            '9' => &['w', 'x', 'y', 'z'],
            _ => &[],
        },
        T9Mode::Upper => match key {
            '1' => &[' '],
            '2' => &['A', 'B', 'C'],
            '3' => &['D', 'E', 'F'],
            '4' => &['G', 'H', 'I'],
            '5' => &['J', 'K', 'L'],
            '6' => &['M', 'N', 'O'],
            '7' => &['P', 'Q', 'R', 'S'],
            '8' => &['T', 'U', 'V'],
            '9' => &['W', 'X', 'Y', 'Z'],
            _ => &[],
        },
        T9Mode::Digits => match key {
            '1' => &['1'],
            '2' => &['2'],
            '3' => &['3'],
            '4' => &['4'],
            '5' => &['5'],
            '6' => &['6'],
            '7' => &['7'],
            '8' => &['8'],
            '9' => &['9'],
            '0' => &['0'],
            _ => &[],
        },
        T9Mode::Symbols => match key {
            '1' => &['.', ',', ':', ';'],
            '2' => &['-', '_', '+', '='],
            '3' => &['/', '\\', '|', '~'],
            '4' => &['!', '?', '@', '#'],
            '5' => &['$', '%', '^', '&'],
            '6' => &['*', '(', ')', '<'],
            '7' => &['[', ']', '{', '}'],
            '8' => &['>', '"', '\'', '`'],
            '9' => &[' '],
            _ => &[],
        },
    }
}

/// Static key caption shown on each key of the T9 keypad: (primary_label, secondary_label).
pub fn key_caption(mode: T9Mode, key: char) -> (&'static str, &'static str) {
    match mode {
        T9Mode::Lower => match key {
            '1' => ("1", "␣"),
            '2' => ("2", "abc"),
            '3' => ("3", "def"),
            '4' => ("4", "ghi"),
            '5' => ("5", "jkl"),
            '6' => ("6", "mno"),
            '7' => ("7", "pqrs"),
            '8' => ("8", "tuv"),
            '9' => ("9", "wxyz"),
            _ => ("", ""),
        },
        T9Mode::Upper => match key {
            '1' => ("1", "␣"),
            '2' => ("2", "ABC"),
            '3' => ("3", "DEF"),
            '4' => ("4", "GHI"),
            '5' => ("5", "JKL"),
            '6' => ("6", "MNO"),
            '7' => ("7", "PQRS"),
            '8' => ("8", "TUV"),
            '9' => ("9", "WXYZ"),
            _ => ("", ""),
        },
        T9Mode::Digits => match key {
            '1' => ("1", ""),
            '2' => ("2", ""),
            '3' => ("3", ""),
            '4' => ("4", ""),
            '5' => ("5", ""),
            '6' => ("6", ""),
            '7' => ("7", ""),
            '8' => ("8", ""),
            '9' => ("9", ""),
            '0' => ("0", ""),
            _ => ("", ""),
        },
        T9Mode::Symbols => match key {
            '1' => (".,:;", ""),
            '2' => ("-_+=", ""),
            '3' => ("/\\|~", ""),
            '4' => ("!?@#", ""),
            '5' => ("$%^&", ""),
            '6' => ("*()<", ""),
            '7' => ("[]{}", ""),
            '8' => (">\"'`", ""),
            '9' => ("␣", ""),
            _ => ("", ""),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multitap_cycles_pure_letters_and_space_on_key1() {
        let mut st = T9State::open(T9Field::WifiSsid2g, "SSID", "", "", T9Mode::Lower, 32, false);
        st.press_key('4');
        st.press_key('4'); // 'h'
        st.press_key('4'); // 'i'
        assert_eq!(st.value, "i");
        st.press_key('4'); // wraps directly back to 'g' without '4'
        assert_eq!(st.value, "g");
        st.press_key('1'); // space
        st.press_key('6'); // 'm'
        st.press_key('6'); // 'n'
        st.press_key('6'); // 'o'
        assert_eq!(st.value, "g o");

        // Toggle letters switches case cleanly; non-letter modes return to remembered case.
        st.toggle_letters();
        assert_eq!(st.mode, T9Mode::Upper);
        st.set_symbols();
        assert_eq!(st.mode, T9Mode::Symbols);
        st.toggle_letters();
        assert_eq!(st.mode, T9Mode::Upper);
    }

    #[test]
    fn symbols_and_digits_modes_cover_all_ascii_specials() {
        let mut covered = String::new();
        for mode in [T9Mode::Symbols, T9Mode::Digits] {
            for k in ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'] {
                for &c in key_chars(mode, k) {
                    if !covered.contains(c) {
                        covered.push(c);
                    }
                }
            }
        }
        for ch in "!@#$%^&*()-_=+[]{};:'\",.<>/?\\|~` ".chars() {
            assert!(covered.contains(ch), "missing char {ch:?} from T9 tables");
        }
        for d in '0'..='9' {
            assert!(covered.contains(d), "missing digit {d:?}");
        }
        // Pure letter mode must contain NO digits or punctuation except space on '1'.
        for k in ['2', '3', '4', '5', '6', '7', '8', '9'] {
            assert!(key_chars(T9Mode::Lower, k).iter().all(|c| c.is_ascii_lowercase()));
            assert!(key_chars(T9Mode::Upper, k).iter().all(|c| c.is_ascii_uppercase()));
        }
    }

    #[test]
    fn cursor_left_edits_middle_of_text_and_wraps() {
        let mut st = T9State::open(T9Field::WifiKey2g, "Key", "", "ac", T9Mode::Lower, 63, false);
        assert_eq!(st.cursor, 2);
        st.cursor_left();
        assert_eq!(st.cursor, 1);
        st.press_key('2');
        st.press_key('2'); // inserts 'b' at cursor=1
        assert_eq!(st.value, "abc");
        assert_eq!(st.cursor, 2);

        st.cursor_left(); // cursor=1
        st.backspace(); // removes 'a'
        assert_eq!(st.value, "bc");
        assert_eq!(st.cursor, 0);

        // Wrapping left from 0 goes to end.
        st.cursor_left();
        assert_eq!(st.cursor, 2);
    }

    #[test]
    fn digits_only_locks_out_letters_and_symbols() {
        let mut st = T9State::open(T9Field::SimModePin, "PIN", "", "12", T9Mode::Lower, 8, true);
        assert_eq!(st.mode, T9Mode::Digits);
        st.toggle_letters();
        assert_eq!(st.mode, T9Mode::Digits);
        st.set_symbols();
        assert_eq!(st.mode, T9Mode::Digits);
    }

    #[test]
    fn timeout_commits_active_key() {
        let mut st = T9State::open(T9Field::AtCommand, "AT", "", "", T9Mode::Upper, 32, false);
        st.press_key('2');
        assert_eq!(st.last_key, Some('2'));
        st.last_tap = Some(Instant::now() - Duration::from_secs(2));
        assert!(st.tick_commit());
        assert_eq!(st.last_key, None);
        st.press_key('2');
        assert_eq!(st.value, "AA");
    }
}
