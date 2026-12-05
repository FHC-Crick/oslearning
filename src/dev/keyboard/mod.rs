use pc_keyboard::{DecodedKey, HandleControl, PS2Keyboard, ScancodeSet1, layouts};

pub static KEYBOARD_RX_QUEUE_SIZE: usize = 64;

pub static KEYBOARD_RX_QUEUE: spin::Mutex<heapless::Deque<u8, KEYBOARD_RX_QUEUE_SIZE>> =
    spin::Mutex::new(heapless::Deque::new());

static KEYBOARD: spin::Mutex<PS2Keyboard<layouts::Us104Key, ScancodeSet1>> =
    spin::Mutex::new(PS2Keyboard::new(
        ScancodeSet1::new(),
        layouts::Us104Key,
        HandleControl::Ignore,
    ));

/// Try decode a keyboard scancode to char. Raw key returns `None` for now.
pub fn try_decode_scancode(sc: u8) -> Option<char> {
    let mut kbd = KEYBOARD.lock();

    if let Ok(Some(ev)) = kbd.add_byte(sc) {
        if let Some(key) = kbd.process_keyevent(ev) {
            match key {
                DecodedKey::RawKey(_) => return None,
                DecodedKey::Unicode(c) => return Some(c),
            }
        }
    }

    None
}
