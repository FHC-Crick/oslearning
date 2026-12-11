use spin::Mutex;
use pc_keyboard::{DecodedKey, HandleControl, KeyCode, PS2Keyboard, ScancodeSet1, layouts};


pub static KEYBOARD_RX_QUEUE_SIZE: usize = 64;
pub static KEYBOARD_RX_QUEUE: Mutex<heapless::Deque<u8, KEYBOARD_RX_QUEUE_SIZE>> =
    Mutex::new(heapless::Deque::new());

static KEYBOARD: spin::Mutex<PS2Keyboard<layouts::Us104Key, ScancodeSet1>> =
    spin::Mutex::new(PS2Keyboard::new(
        ScancodeSet1::new(),
        layouts::Us104Key,
        HandleControl::Ignore,
    ));

/// A decoded key the console cares about.
pub enum Key {
    Char(char),
    Backspace,
    Left,
    Right,
    Up,
    Down,
}

/// Try decode a keyboard scancode to a key. Other raw keys are ignored.
pub fn try_decode_scancode(sc: u8) -> Option<Key> {
    let mut kbd = KEYBOARD.lock();

    if let Ok(Some(ev)) = kbd.add_byte(sc) {
        if let Some(key) = kbd.process_keyevent(ev) {
            return match key {
                // The US layout decodes backspace to '\u{8}'.
                DecodedKey::Unicode('\u{8}') => Some(Key::Backspace),
                DecodedKey::Unicode(c) => Some(Key::Char(c)),
                DecodedKey::RawKey(KeyCode::ArrowLeft) => Some(Key::Left),
                DecodedKey::RawKey(KeyCode::ArrowRight) => Some(Key::Right),
                DecodedKey::RawKey(KeyCode::ArrowUp) => Some(Key::Up),
                DecodedKey::RawKey(KeyCode::ArrowDown) => Some(Key::Down),
                DecodedKey::RawKey(_) => None,
            };
        }
    }

    None
}
