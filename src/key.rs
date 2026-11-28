use std::cell::Cell;
use std::error::Error;
use std::fmt;
use std::ptr;
use std::thread::LocalKey;

#[doc(hidden)]
pub struct Slot<T: ?Sized>(Cell<Option<*const T>>);

impl<T: ?Sized> Slot<T> {
    pub const fn empty() -> Self {
        Self(Cell::new(None))
    }
}

struct Restore<'a, T: ?Sized> {
    slot: &'a Slot<T>,
    previous: Option<*const T>,
}

impl<T: ?Sized> Drop for Restore<'_, T> {
    fn drop(&mut self) {
        self.slot.0.set(self.previous);
    }
}

/// An error reading a scoped TLS key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessError {
    /// The calling thread has no accessible value installed for this key.
    NotInstalled,
}

impl fmt::Display for AccessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInstalled => formatter.write_str("no value installed for the TLS key"),
        }
    }
}

impl Error for AccessError {}

/// A named, thread-local key for a scoped shared reference.
///
/// Use [`crate::scoped_tls!`] to declare a key. A key can be passed
/// by reference to select which slot to use.
pub struct ScopedKey<T: ?Sized + 'static> {
    slot: &'static LocalKey<Slot<T>>,
    name: &'static str,
}

impl<T: ?Sized + 'static> ScopedKey<T> {
    #[doc(hidden)]
    pub const fn new(slot: &'static LocalKey<Slot<T>>, name: &'static str) -> Self {
        Self { slot, name }
    }

    /// Installs a shared reference for the duration of a synchronous callback.
    ///
    /// The previous reference is restored when the callback returns or unwinds.
    pub fn set<R>(&self, value: &T, body: impl FnOnce() -> R) -> R {
        self.slot.with(|slot| {
            let previous = slot.0.replace(Some(ptr::from_ref(value)));
            let _restore = Restore { slot, previous };

            body()
        })
    }

    /// Calls `body` with the installed reference on the calling thread.
    ///
    /// The callback can return an owned result, such as a clone of the value.
    ///
    /// ```
    /// use typed_tls::scoped_tls;
    ///
    /// scoped_tls!(static TEXT: String);
    ///
    /// let copy = {
    ///     let text = String::from("hello");
    ///     TEXT.set(&text, || TEXT.with(String::clone))
    /// };
    /// assert_eq!(copy, "hello");
    /// ```
    ///
    /// # Panics
    ///
    /// Panics if this key has no accessible value installed. Use
    /// [`Self::try_with`] to handle a missing value.
    #[track_caller]
    pub fn with<R>(&self, body: impl for<'a> FnOnce(&'a T) -> R) -> R {
        match self.try_with(body) {
            Ok(result) => result,
            Err(AccessError::NotInstalled) => {
                panic!("typed_tls.contract: no value installed for {}", self.name)
            }
        }
    }

    /// Calls `body` with the installed reference on the calling thread.
    ///
    /// Returns [`AccessError::NotInstalled`] without calling `body` if the
    /// slot is empty or unavailable during thread teardown.
    ///
    /// Cloning the reference itself keeps the result tied to the callback.
    ///
    /// ```compile_fail
    /// use typed_tls::scoped_tls;
    ///
    /// scoped_tls!(static TEXT: String);
    /// let text = String::from("hello");
    /// let escaped = TEXT.set(&text, || {
    ///     TEXT.try_with(|current| Clone::clone(&current)).unwrap()
    /// });
    /// assert_eq!(escaped, "hello");
    /// ```
    pub fn try_with<R>(&self, body: impl for<'a> FnOnce(&'a T) -> R) -> Result<R, AccessError> {
        self.slot
            .try_with(|slot| {
                let pointer = slot.0.get().ok_or(AccessError::NotInstalled)?;

                // SAFETY: set installs a pointer to a shared reference for the
                // duration of its callback. Restore removes it on return or unwind.
                // The slot is thread-local, and body cannot return the reference.
                Ok(body(unsafe { &*pointer }))
            })
            .unwrap_or(Err(AccessError::NotInstalled))
    }

    /// Returns whether this key has an accessible reference in the current thread.
    pub fn is_set(&self) -> bool {
        self.slot
            .try_with(|slot| slot.0.get().is_some())
            .unwrap_or(false)
    }
}
