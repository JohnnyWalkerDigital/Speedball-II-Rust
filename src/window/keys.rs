//! Key repeat, made here rather than taken from the operating system so it
//! is the same everywhere: the menus step through items while a direction
//! is held, and the match controls rely on it too.

use std::time::{Duration, Instant};

/// Roughly the usual Windows key repeat.
pub const DELAY: Duration = Duration::from_millis(500);
pub const RATE: Duration = Duration::from_millis(33);

/// A press, fresh or repeated, or a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent<K> {
    Pressed { key: K, repeat: bool },
    Released(K),
}

/// The keys held down, and when each next repeats.
pub struct KeyRepeat<K> {
    held: Vec<(K, Instant)>,
}

impl<K: Copy + PartialEq> Default for KeyRepeat<K> {
    fn default() -> Self {
        Self { held: Vec::new() }
    }
}

impl<K: Copy + PartialEq> KeyRepeat<K> {
    /// The key changes since the last frame (`true` for down), as events:
    /// fresh presses and releases as they happened, then repeats of keys held
    /// long enough.
    /// A key pressed and released within one frame still counts as a press.
    pub fn update(&mut self, changes: &[(K, bool)], now: Instant) -> Vec<KeyEvent<K>> {
        let mut events = Vec::new();
        for &(key, down) in changes {
            let held = self.held.iter().position(|&(k, _)| k == key);
            match (down, held) {
                (true, None) => {
                    self.held.push((key, now + DELAY));
                    events.push(KeyEvent::Pressed { key, repeat: false });
                }
                (false, Some(index)) => {
                    self.held.remove(index);
                    events.push(KeyEvent::Released(key));
                }
                // The operating system's own repeats, or a release of a key
                // pressed before the window had focus.
                _ => {}
            }
        }
        for (key, next) in &mut self.held {
            let fresh = events.contains(&KeyEvent::Pressed {
                key: *key,
                repeat: false,
            });
            if !fresh && now >= *next {
                *next = now + RATE;
                events.push(KeyEvent::Pressed {
                    key: *key,
                    repeat: true,
                });
            }
        }
        events
    }

    /// Forgets every key, as when the window loses focus.
    pub fn release_all(&mut self) -> Vec<KeyEvent<K>> {
        self.held
            .drain(..)
            .map(|(key, _)| KeyEvent::Released(key))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(key: char, repeat: bool) -> KeyEvent<char> {
        KeyEvent::Pressed { key, repeat }
    }

    #[test]
    fn held_keys_repeat_after_the_delay_at_the_rate() {
        let start = Instant::now();
        let mut keys = KeyRepeat::default();
        assert_eq!(keys.update(&[('a', true)], start), [pressed('a', false)]);
        assert_eq!(keys.update(&[], start + DELAY / 2), []);
        assert_eq!(keys.update(&[], start + DELAY), [pressed('a', true)]);
        assert_eq!(keys.update(&[], start + DELAY + RATE / 2), []);
        assert_eq!(keys.update(&[], start + DELAY + RATE), [pressed('a', true)]);
        let later = start + DELAY + RATE * 2;
        assert_eq!(
            keys.update(&[('a', false)], later),
            [KeyEvent::Released('a')]
        );
        assert_eq!(keys.update(&[], later + DELAY), []);
    }

    #[test]
    fn a_tap_within_one_frame_is_a_press_then_a_release() {
        let mut keys = KeyRepeat::default();
        let events = keys.update(&[('a', true), ('a', false)], Instant::now());
        assert_eq!(events, [pressed('a', false), KeyEvent::Released('a')]);
    }

    #[test]
    fn a_key_let_go_and_pressed_again_within_one_frame_stays_held() {
        let start = Instant::now();
        let mut keys = KeyRepeat::default();
        keys.update(&[('a', true)], start);
        let events = keys.update(&[('a', false), ('a', true)], start);
        assert_eq!(events, [KeyEvent::Released('a'), pressed('a', false)]);
    }

    #[test]
    fn system_repeats_and_stray_releases_are_ignored() {
        let start = Instant::now();
        let mut keys = KeyRepeat::default();
        keys.update(&[('a', true)], start);
        assert_eq!(keys.update(&[('a', true)], start), []);
        assert_eq!(keys.update(&[('b', false)], start), []);
        assert_eq!(keys.release_all(), [KeyEvent::Released('a')]);
    }
}
