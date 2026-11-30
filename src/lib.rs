//! Typed thread-local context with synchronous, scoped installation.
//!
//! Declare a named key with [`scoped_tls!`]. Use [`ScopedKey::set`]
//! to install a reference and [`ScopedKey::with`] to read it.
//! Use [`ScopedKey::try_with`] when the key can be unset.
//! Declare a key type with [`typed_tls!`] to select a key through a type parameter.
//!
//! Every key has an independent slot in each thread. Nested installations
//! restore the previous reference when the callback returns or unwinds.
//! If a callback returns a future, the context is restored before that future
//! is polled.

#![deny(unsafe_code)]

#[allow(unsafe_code)]
mod key;
mod macros;

pub use key::{AccessError, Fixed, ScopedKey, ScopedValue};

/// Associates a type with a named TLS key.
///
/// Use [`typed_tls!`] to declare a type with a new or existing key. You can also
/// implement this trait directly.
///
/// The default methods use [`Self::KEY`], so generic code can refer to a
/// key through a type parameter and share the same slot as direct callers.
///
/// ```
/// use typed_tls::{Fixed, ScopedKey, TlsKey, scoped_tls};
///
/// scoped_tls!(static LABEL: str);
///
/// struct Labels;
///
/// impl TlsKey for Labels {
///     type Item = Fixed<str>;
///     const KEY: &'static ScopedKey<Self::Item> = &LABEL;
/// }
///
/// fn length<K: TlsKey<Item = Fixed<str>>>() -> usize {
///     K::with(str::len)
/// }
///
/// assert_eq!(Labels::set("hello", length::<Labels>), 5);
/// ```
pub trait TlsKey {
    /// Selects the installed value type at every scope lifetime.
    type Item: ?Sized + for<'scope> ScopedValue<'scope> + 'static;

    /// The named key associated with this type.
    const KEY: &'static ScopedKey<Self::Item>;

    /// Installs a reference for the duration of `body`. See [`ScopedKey::set`].
    fn set<'scope, R>(
        value: &'scope <Self::Item as ScopedValue<'scope>>::Value,
        body: impl FnOnce() -> R,
    ) -> R {
        Self::KEY.set(value, body)
    }

    /// Calls `body` with the current reference. See [`ScopedKey::with`].
    ///
    /// # Panics
    ///
    /// Panics if the key has no accessible value installed.
    #[track_caller]
    fn with<R>(
        body: impl for<'scope> FnOnce(&'scope <Self::Item as ScopedValue<'scope>>::Value) -> R,
    ) -> R {
        Self::KEY.with(body)
    }

    /// Calls `body` if the key has a value. See [`ScopedKey::try_with`].
    ///
    /// Returns [`AccessError::NotInstalled`] if the reference is unavailable.
    fn try_with<R>(
        body: impl for<'scope> FnOnce(&'scope <Self::Item as ScopedValue<'scope>>::Value) -> R,
    ) -> Result<R, AccessError> {
        Self::KEY.try_with(body)
    }

    /// Returns whether the key has a reference in the current thread.
    fn is_set() -> bool {
        Self::KEY.is_set()
    }
}

#[doc(hidden)]
pub mod __private {
    pub use crate::key::Slot;
}
