use std::cell::Cell;
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;
use std::thread::LocalKey;
use std::{mem, ptr};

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

/// Selects the value type of a [`ScopedKey`] at a particular lifetime.
///
/// Use a higher-ranked trait object to name a family of types:
///
/// ```
/// use typed_tls::{ScopedKey, ScopedValue, scoped_tls};
///
/// type ListenerKey = ScopedKey<dyn for<'a> ScopedValue<'a, Value = dyn Fn() + 'a>>;
/// scoped_tls!(static LISTENER: dyn Fn());
///
/// fn call_current(key: &ListenerKey) {
///     key.with(|listener| listener());
/// }
///
/// let calls = std::cell::Cell::new(0);
/// let listener = || calls.set(calls.get() + 1);
/// LISTENER.set(&listener, || call_current(&LISTENER));
/// assert_eq!(calls.get(), 1);
/// ```
pub trait ScopedValue<'scope> {
    /// The value type at this lifetime.
    type Value: ?Sized + 'scope;
}

/// A value family with the same type at every scope lifetime.
pub struct Fixed<T: ?Sized + 'static>(PhantomData<T>);

impl<T: ?Sized + 'static> ScopedValue<'_> for Fixed<T> {
    type Value = T;
}

/// A named, thread-local key for a scoped shared reference.
///
/// Use [`crate::scoped_tls!`] to declare a key. A key can be passed
/// by reference to select which slot to use.
pub struct ScopedKey<F: ?Sized + for<'scope> ScopedValue<'scope> + 'static> {
    slot: &'static LocalKey<Slot<<F as ScopedValue<'static>>::Value>>,
    name: &'static str,
}

impl<T: ?Sized + 'static> ScopedKey<Fixed<T>> {
    #[doc(hidden)]
    pub const fn new(slot: &'static LocalKey<Slot<T>>, name: &'static str) -> Self {
        Self { slot, name }
    }
}

impl<F: ?Sized + for<'scope> ScopedValue<'scope> + 'static> ScopedKey<F> {
    /// # Safety
    ///
    /// The types selected by `F` at different lifetimes must differ only in
    /// covariant lifetime bounds. Their raw pointers must have the same
    /// representation, including metadata. The slot must be dedicated to this
    /// family so other keys cannot use a different family for the same slot.
    #[doc(hidden)]
    pub const unsafe fn new_borrowed(
        slot: &'static LocalKey<Slot<<F as ScopedValue<'static>>::Value>>,
        name: &'static str,
    ) -> Self {
        Self { slot, name }
    }

    /// Installs a shared reference for the duration of a synchronous callback.
    ///
    /// The previous reference is restored when the callback returns or unwinds.
    pub fn set<'scope, R>(
        &self,
        value: &'scope <F as ScopedValue<'scope>>::Value,
        body: impl FnOnce() -> R,
    ) -> R {
        let pointer = ptr::from_ref(value);
        // SAFETY: the constructor guarantees that the pointer representation
        // stays the same across scope lifetimes. The borrow lasts through set.
        let pointer = unsafe { mem::transmute_copy(&pointer) };
        self.slot.with(|slot| {
            let previous = slot.0.replace(Some(pointer));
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
    pub fn with<R>(
        &self,
        body: impl for<'scope> FnOnce(&'scope <F as ScopedValue<'scope>>::Value) -> R,
    ) -> R {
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
    pub fn try_with<R>(
        &self,
        body: impl for<'scope> FnOnce(&'scope <F as ScopedValue<'scope>>::Value) -> R,
    ) -> Result<R, AccessError> {
        self.slot
            .try_with(|slot| {
                let pointer = slot.0.get().ok_or(AccessError::NotInstalled)?;
                // SAFETY: the enclosing set still holds the original borrow.
                // The family lets us shorten that borrow and its value's
                // lifetime bound without changing the pointer representation.
                let value = unsafe {
                    &*mem::transmute_copy::<_, *const <F as ScopedValue<'_>>::Value>(&pointer)
                };
                Ok(body(value))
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
