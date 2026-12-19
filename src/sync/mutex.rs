use core::{cell::UnsafeCell, ops::{Deref, DerefMut}};

use crate::sync::semaphore::Semaphore;

pub struct Mutex<T> {
    sem: Semaphore,
    data: UnsafeCell<T>,
}

pub struct MutexGuard<'a, T> {
    mutex: &'a Mutex<T>,
}

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        unsafe { &*self.mutex.data.get() }
    }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.mutex.data.get() }
    }
}

impl<T> Drop for MutexGuard<'_, T> {
    fn drop(&mut self) {
        self.mutex.unlock();
    }
}

unsafe impl<T> Sync for Mutex<T> where T: Send {}

impl<T> Mutex<T> {
    pub const fn new(data: T) -> Self {
        Self { sem: Semaphore::new(1), data: UnsafeCell::new(data) }
    }

    pub fn lock(&self) -> MutexGuard<'_, T> {
        self.sem.take();
        MutexGuard { mutex: self }
    }

    pub fn unlock(&self) {
        self.sem.release();
    }

    /// Release without waking waiters, for panic context.
    #[allow(dead_code)]
    pub unsafe fn force_unlock(&self) {
        unsafe { self.sem.force_release() };
    }
}
