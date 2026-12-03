//! Structures and functions for Multiboot2 header and tags.

pub const MULTIBOOT2_MAGIC: u32 = 0x36d76289;

pub const MB2TAG_TYPE_COMMAND_LINE: u32 = 1;
pub const MB2TAG_TYPE_BOOT_LOADER_NAME: u32 = 2;

pub static MBI_BASE: spin::Once<usize> = spin::Once::new();

pub struct Mb2Tag {
    typ: u32, // `type` is a keyword in rust.
    size: u32,
    /// Tag payload, i.e. everything after the 8-byte header.
    #[allow(dead_code)]
    payload: &'static [u8],
}

impl core::fmt::Debug for Mb2Tag {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Mb2Tag")
            .field("typ", &self.typ)
            .field("size", &self.size)
            .finish()
    }
}

impl Mb2Tag {
    /// # Safety
    /// `buf` must point at a tag in the MBI and be at least 8 bytes long.
    pub unsafe fn from_raw(buf: &'static [u8]) -> Self {
        Self {
            typ: u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]),
            size: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            payload: &buf[8..],
        }
    }
}

pub struct Mb2TagIterator {
    next: usize,
    end: usize,
}

impl Mb2TagIterator {
    pub fn new() -> Self {
        /* (1) */
        let base = *MBI_BASE
            .get()
            .expect("MBI_BASE is needed for finding first tag!");
        
        /* (2) */
        // MBI header: total_size: u32, reserved: u32.  The tags follow it.
        let total_size = unsafe { core::ptr::read_unaligned(base as *const u32) };
        Self {
            next: base + 8,
            end: base + total_size as usize,
        }
    }
}

impl Iterator for Mb2TagIterator {
    type Item = Mb2Tag;

    fn next(&mut self) -> Option<Self::Item> {
        // A shorter remaining region cannot hold another tag header.
        if self.next + 8 > self.end {
            return None;
        }

        let raw =
            unsafe { core::slice::from_raw_parts(self.next as *const u8, self.end - self.next) };
        // size is the last field of the 8-byte header.
        let size = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;

        // A size below the header or past the MBI means the MBI is malformed;
        // stop instead of looping in place or reading junk.
        if size < 8 || size > raw.len() {
            self.next = self.end;
            return None;
        }

        let tag = unsafe { Mb2Tag::from_raw(&raw[..size]) };

        // The end tag (type 0) is the last one; padding may follow it.
        if tag.typ == 0 {
            self.next = self.end;
        } else {
            self.next += align8(size);
        }

        Some(tag)
    }
}


pub struct Mb2CommandLineTag {
    cmd: &'static str,
}

impl Mb2CommandLineTag {
    pub fn try_from_tag(tag: &Mb2Tag) -> Option<Self> {
        tag_string(tag, MB2TAG_TYPE_COMMAND_LINE).map(|cmd| Self { cmd })
    }

    pub fn cmd(&self) -> &'static str {
        self.cmd
    }
}

pub struct Mb2BootLoaderNameTag {
    name: &'static str,
}

impl Mb2BootLoaderNameTag {
    pub fn try_from_tag(tag: &Mb2Tag) -> Option<Self> {
        tag_string(tag, MB2TAG_TYPE_BOOT_LOADER_NAME).map(|name| Self { name })
    }

    pub fn name(&self) -> &'static str {
        self.name
    }
}

/// Decode a NUL-terminated string tag of `typ`, ignoring the padding.
fn tag_string(tag: &Mb2Tag, typ: u32) -> Option<&'static str> {
    if tag.typ != typ {
        return None;
    }
    let len = tag.payload.iter().position(|&b| b == 0)?;
    core::str::from_utf8(&tag.payload[..len]).ok()
}


fn align8(n: usize) -> usize {
    (n + 7) & !7
}