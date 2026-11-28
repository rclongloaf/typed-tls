//! Typed thread-local context with synchronous, scoped installation.
//!
//! Declare a named key with [`scoped_tls!`]. Use [`ScopedKey::set`]
//! to install a reference and [`ScopedKey::with`] to read it.
//! Use [`ScopedKey::try_with`] when the key can be unset.
//!
//! Every key has an independent slot in each thread. Nested installations
//! restore the previous reference when the callback returns or unwinds.
//! If a callback returns a future, the context is restored before that future
//! is polled.

#![deny(unsafe_code)]

#[allow(unsafe_code)]
mod key;
mod macros;

pub use key::{AccessError, ScopedKey};

#[doc(hidden)]
pub mod __private {
    pub use crate::key::Slot;
}
