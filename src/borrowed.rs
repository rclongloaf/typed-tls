//! Thread-local access to shared references for synchronous callbacks.

use std::cell::Cell;
use std::error::Error;
use std::fmt;
use std::ptr;
use std::thread::LocalKey;

pub use crate::declare_borrowed_tls_key as declare_tls_key;

/// Selects a borrowed TLS slot and its exact referent type.
///
/// Prefer [`declare_tls_key!`] over handwritten implementations.
/// Implementations must always return the same dedicated slot.
pub trait BorrowedTlsKey: 'static {
    /// The referent type. The reference installed with [`with`] can
    /// borrow a stack-local value.
    type Value: ?Sized + 'static;

    #[doc(hidden)]
    fn slot() -> &'static LocalKey<BorrowedSlot<Self::Value>>;
}

#[doc(hidden)]
pub struct BorrowedSlot<T: ?Sized>(Cell<Option<*const T>>);

impl<T: ?Sized> BorrowedSlot<T> {
    pub const fn empty() -> Self {
        Self(Cell::new(None))
    }
}

struct Restore<'a, T: ?Sized> {
    slot: &'a BorrowedSlot<T>,
    previous: Option<*const T>,
}

impl<T: ?Sized> Drop for Restore<'_, T> {
    fn drop(&mut self) {
        self.slot.0.set(self.previous);
    }
}

/// An error reading a borrowed TLS slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BorrowedTlsError {
    /// The calling thread has no accessible value installed for this key.
    NotInstalled,
}

impl fmt::Display for BorrowedTlsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInstalled => {
                formatter.write_str("no value installed for the borrowed TLS key")
            }
        }
    }
}

impl Error for BorrowedTlsError {}

/// Installs a shared reference for the duration of a synchronous callback.
///
/// The previous reference is restored when the callback returns or unwinds.
/// This works with non-`Clone` values and dynamically sized types such as `str`.
pub fn with<K: BorrowedTlsKey, R>(value: &K::Value, body: impl FnOnce() -> R) -> R {
    K::slot().with(|slot| {
        let previous = slot.0.replace(Some(ptr::from_ref(value)));
        let _restore = Restore { slot, previous };

        body()
    })
}

/// Calls `body` with the reference installed for this key on the calling thread.
///
/// A callback can return a clone of the value and use that clone after the
/// installation ends.
///
/// ```
/// use typed_tls::borrowed::{declare_tls_key, with, with_current};
///
/// declare_tls_key!(Text: String);
///
/// let copy = {
///     let text = String::from("hello");
///     with::<Text, _>(&text, || with_current::<Text, _>(String::clone))
/// };
/// assert_eq!(copy, "hello");
/// ```
///
/// # Panics
///
/// Panics if this key has no accessible value installed. Use
/// [`try_with_current`] to handle a missing value.
#[track_caller]
pub fn with_current<K: BorrowedTlsKey, R>(body: impl for<'a> FnOnce(&'a K::Value) -> R) -> R {
    match try_with_current::<K, R>(body) {
        Ok(result) => result,
        Err(BorrowedTlsError::NotInstalled) => panic!(
            "typed_tls.contract: no value installed for {}",
            std::any::type_name::<K>()
        ),
    }
}

/// Calls `body` with the reference installed for this key on the calling thread.
///
/// Returns [`BorrowedTlsError::NotInstalled`] without calling `body` if the slot
/// is empty or unavailable during thread teardown.
///
/// The callback can return an owned result. Cloning the reference itself
/// still ties the result to the callback's lifetime.
///
/// ```compile_fail
/// use typed_tls::borrowed::{declare_tls_key, try_with_current, with};
/// declare_tls_key!(Text: String);
/// let text = String::from("hello");
/// let escaped = with::<Text, _>(&text, || {
///     try_with_current::<Text, _>(|current| Clone::clone(&current)).unwrap()
/// });
/// assert_eq!(escaped, "hello");
/// ```
pub fn try_with_current<K: BorrowedTlsKey, R>(
    body: impl for<'a> FnOnce(&'a K::Value) -> R,
) -> Result<R, BorrowedTlsError> {
    K::slot()
        .try_with(|slot| {
            let pointer = slot.0.get().ok_or(BorrowedTlsError::NotInstalled)?;

            // SAFETY: Only with installs a pointer, from a shared reference
            // that is valid until its callback returns. Restore removes the pointer
            // before that call exits, even on unwind. The slot is thread-local,
            // and the callback's higher-ranked lifetime keeps the read within it.
            Ok(body(unsafe { &*pointer }))
        })
        .unwrap_or(Err(BorrowedTlsError::NotInstalled))
}
