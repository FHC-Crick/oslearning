use super::Point;

static CURSOR: spin::Mutex<Point> = spin::Mutex::new(Point(0, 0));
pub const VGA_WIDTH: usize = 80;
pub const VGA_BUFFER: *mut u16 = 0xb8000 as *mut u16;
pub const VGA_HEIGHT: usize = 25;

/// Move cursor to (0, 0) and flush screen to all black.
pub fn init() {
    for y in 0..VGA_HEIGHT {
        for x in 0..VGA_WIDTH {
            put_char_at(x, y, ' ');
        }
    }
    let mut cursor = CURSOR.lock();
    cursor.0 = 0;
    cursor.1 = 0;
    flush_cursor_location(0, 0);
}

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

/// Put a char to cursor location.
pub fn put_char(ch: char) {
    let mut cursor = CURSOR.lock();
    match ch {
        '\n' => {
            cursor.0 = 0;
            cursor.1 += 1;
        }
        '\r' => cursor.0 = 0,
        _ => {
            put_char_at(cursor.0, cursor.1, ch);
            cursor.0 += 1;
            // Wrap to the next line when the right edge is passed.
            if cursor.0 >= VGA_WIDTH {
                cursor.0 = 0;
                cursor.1 += 1;
            }
        }
    }

    // Keep the cursor on screen; a newline on the last row scrolls one line.
    if cursor.1 >= VGA_HEIGHT {
        scroll();
        cursor.1 = VGA_HEIGHT - 1;
    }

    flush_cursor_location(cursor.0, cursor.1);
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

/// Move every line up by one and clear the last line.
fn scroll() {
    unsafe {
        // Copy each cell with volatile accesses: VGA memory is MMIO, so the
        // compiler must not merge or drop the reads and writes.
        for y in 1..VGA_HEIGHT {
            for x in 0..VGA_WIDTH {
                let cell = VGA_BUFFER.add(y * VGA_WIDTH + x).read_volatile();
                VGA_BUFFER.add((y - 1) * VGA_WIDTH + x).write_volatile(cell);
            }
        }
        for x in 0..VGA_WIDTH {
            VGA_BUFFER
                .add((VGA_HEIGHT - 1) * VGA_WIDTH + x)
                .write_volatile(0x0f20u16);
        }
    }
}
