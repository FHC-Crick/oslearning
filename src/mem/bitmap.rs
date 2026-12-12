use alloc::{vec, vec::Vec};

/// Same interface as [`StaticBitmap`], but the storage lives on the heap.
pub struct Bitmap {
    container: Vec<u8>,
    len: usize,
}

impl Bitmap {
    /// Allocates a zeroed heap bitmap holding `len` bits.
    pub fn new(len: usize) -> Self {
        Self {
            container: vec![0; len.div_ceil(8)],
            len,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn get_bit(&self, n: usize) -> Option<bool> {
        if n >= self.len {
            None
        } else {
            let (idx, bit_offset) = (n / 8, n % 8);
            Some(self.container[idx] & (1 << bit_offset) != 0)
        }
    }

    pub fn set_bit(&mut self, n: usize) -> Option<()> {
        if n >= self.len {
            None
        } else {
            let (idx, bit_offset) = (n / 8, n % 8);
            self.container[idx] |= 1 << bit_offset;
            Some(())
        }
    }

    pub fn clear_bit(&mut self, n: usize) -> Option<()> {
        if n >= self.len {
            None
        } else {
            let (idx, bit_offset) = (n / 8, n % 8);
            self.container[idx] &= !(1 << bit_offset);
            Some(())
        }
    }

    pub fn set_range(&mut self, start: usize, size: usize) -> Option<()> {
        (start..start + size).map(|idx| self.set_bit(idx)).collect()
    }

    pub fn clear_range(&mut self, start: usize, size: usize) -> Option<()> {
        (start..start + size).map(|idx| self.clear_bit(idx)).collect()
    }
}




pub struct StaticBitmap {
    container: &'static mut [u8],
    len: usize,
}

impl StaticBitmap {
    pub unsafe fn from_raw(container: &'static mut [u8], len: usize) -> Self {
        Self { container, len }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn get_bit(&self, n: usize) -> Option<bool> {
        if n >= self.len {
            None
        } else {
            let (idx, bit_offset) = (n / 8, n % 8);
            Some(self.container[idx] & (1 << bit_offset) != 0)
        }
    }

    pub fn set_bit(&mut self, n: usize) -> Option<()> {
        if n >= self.len {
            None
        } else {
            let (idx, bit_offset) = (n / 8, n % 8);
            self.container[idx] |= 1 << bit_offset;
            Some(())
        }
    }

    pub fn clear_bit(&mut self, n: usize) -> Option<()> {
        if n >= self.len {
            None
        } else {
            let (idx, bit_offset) = (n / 8, n % 8);
            self.container[idx] &= !(1 << bit_offset);
            Some(())
        }
    }

    pub fn set_range(&mut self, start: usize, size: usize) -> Option<()> {
        (start..start + size).map(|idx| self.set_bit(idx)).collect()
    }

    pub fn clear_range(&mut self, start: usize, size: usize) -> Option<()> {
        (start..start + size)
            .map(|idx| self.clear_bit(idx))
            .collect()
    }
}
