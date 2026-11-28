//! Typed thread-local context with synchronous, scoped installation.
//!
//! Declare a key with [`declare_tls_key!`] to install an owned value with [`with`]
//! and read a clone with [`get_tls`]. To share a reference, declare a key
//! with [`borrowed::declare_tls_key!`], install the reference with
//! [`borrowed::with`], and read it through [`borrowed::with_current`].
//! Use [`borrowed::try_with_current`] when the key can be unset.
//!
//! Every key has an independent slot in each thread. Nested installations
//! restore the previous value when the callback returns or unwinds.
//! Installation lasts only for the synchronous callback. A future returned
//! from the callback is polled after the context has been restored.

#![deny(unsafe_code)]

#[allow(unsafe_code)]
pub mod borrowed;
mod macros;
mod owned;

pub use owned::{TlsKey, get_tls, with};

#[doc(hidden)]
pub use borrowed::{BorrowedTlsError, BorrowedTlsKey, try_with_current, with as with_borrowed};

#[doc(hidden)]
pub mod __private {
    pub use crate::borrowed::BorrowedSlot;
    pub use crate::owned::OwnedSlot;
}
