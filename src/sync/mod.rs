pub mod semaphore;
pub mod mutex;

pub struct Locked<T>(pub mutex::Mutex<T>);