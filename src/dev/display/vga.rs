use super::Point;

pub const VGA_BUFFER: *mut u16 = 0xFFFF8000000B8000 as *mut u16;
pub const VGA_WIDTH: usize = 80;
pub const VGA_HEIGHT: usize = 25;

/// Put a char to given (x, y). Do nothing if (x, y) is outside the display.
pub fn put_char_at(x: usize, y: usize, ch: char) {
    // Check if (x, y) is inside the display range.
    if !(0..VGA_WIDTH).contains(&x) || !(0..VGA_HEIGHT).contains(&y) {
        return;
    }

    // Find `ch`'s ascii code. If not ascii printable, print a ■ instead.
    let b = if ch.is_ascii_graphic() || ch == ' ' {
        ch as u16
    } else {
        0xfeu16
    };

    unsafe {
        VGA_BUFFER
            .add(y * VGA_WIDTH + x)
            .write_volatile(0x0fu16 << 8 | b)
    };
}

/// Flush VGA hardware cursor blink location.
fn flush_cursor_location(x: usize, y: usize) {
    let pos = (y * VGA_WIDTH + x) as u16;
    unsafe {
        // CRTC index register / data register, cursor location low then high.
        crate::dev::outb(0x3d4, 0x0f);
        crate::dev::outb(0x3d5, pos as u8);
        crate::dev::outb(0x3d4, 0x0e);
        crate::dev::outb(0x3d5, (pos >> 8) as u8);
    }
}

static CURSOR: Point = Point::new(0, 0);

/// Put a char to cursor location.
pub fn put_char(ch: char) {
    let (mut x, mut y) = CURSOR.get();
    match ch {
        '\n' => {
            x = 0;
            y += 1;
        }
        '\r' => x = 0,
        _ => {
            put_char_at(x, y, ch);
            x += 1;
            // Wrap to the next line when the right edge is passed.
            if x >= VGA_WIDTH {
                x = 0;
                y += 1;
            }
        }
    }

    // Keep the cursor on screen; a newline on the last row scrolls one line.
    if y >= VGA_HEIGHT {
        scroll();
        y = VGA_HEIGHT - 1;
    }

    CURSOR.set(x, y);
    flush_cursor_location(x, y);
}

/// Move the cursor one cell left and erase that cell. Returns false when the
/// cursor is already at (0, 0).
pub fn backspace() -> bool {
    let (x, y) = CURSOR.get();
    let (x, y) = if x > 0 {
        (x - 1, y)
    } else if y > 0 {
        (VGA_WIDTH - 1, y - 1)
    } else {
        return false;
    };

    put_char_at(x, y, ' ');
    CURSOR.set(x, y);
    flush_cursor_location(x, y);
    true
}

/// Move the cursor by (dx, dy) cells, clamped to the screen edges.
pub fn move_cursor(dx: isize, dy: isize) {
    let (x, y) = CURSOR.get();
    let x = x.saturating_add_signed(dx).min(VGA_WIDTH - 1);
    let y = y.saturating_add_signed(dy).min(VGA_HEIGHT - 1);
    CURSOR.set(x, y);
    flush_cursor_location(x, y);
}

/// Move every line up by one and clear the last line.
fn scroll() {
    for y in 1..VGA_HEIGHT {
        unsafe {
            core::ptr::copy(
                VGA_BUFFER.add(y * VGA_WIDTH),
                VGA_BUFFER.add((y - 1) * VGA_WIDTH),
                VGA_WIDTH,
            );
        }
    }
    for x in 0..VGA_WIDTH {
        unsafe {
            VGA_BUFFER
                .add((VGA_HEIGHT - 1) * VGA_WIDTH + x)
                .write_volatile(0x0f20u16)
        };
    }
}

/// Move cursor to (0, 0) and flush screen to all black.
pub fn init() {
    for y in 0..VGA_HEIGHT {
        for x in 0..VGA_WIDTH {
            put_char_at(x, y, ' ');
        }
    }
    CURSOR.set(0, 0);
    flush_cursor_location(0, 0);
}
