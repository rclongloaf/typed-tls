use std::cell::RefCell;
use std::mem;
use std::thread::LocalKey;

/// Selects an owned TLS slot and its exact value type.
///
/// Prefer [`crate::declare_tls_key!`] over handwritten implementations.
/// Implementations must always return the same dedicated slot.
pub trait TlsKey: 'static {
    /// The owned value installed under this key and cloned on read.
    type Value: Clone + 'static;

    #[doc(hidden)]
    fn slot() -> &'static LocalKey<OwnedSlot<Self::Value>>;
}

#[doc(hidden)]
pub struct OwnedSlot<T>(RefCell<Option<T>>);

impl<T> OwnedSlot<T> {
    pub const fn empty() -> Self {
        Self(RefCell::new(None))
    }
}

struct Restore<'a, T> {
    slot: &'a OwnedSlot<T>,
    previous: Option<T>,
}

impl<T> Drop for Restore<'_, T> {
    fn drop(&mut self) {
        let replaced = mem::replace(&mut *self.slot.0.borrow_mut(), self.previous.take());

        // Destructors can access this key again after its previous value is restored.
        drop(replaced);
    }
}

/// Installs an owned value for the duration of a synchronous callback.
///
/// The previous value is restored when the callback returns or unwinds.
///
/// ```compile_fail
/// use typed_tls::{declare_tls_key, with};
/// declare_tls_key!(Count: u32);
/// with::<Count, _>("wrong value type", || ());
/// ```
pub fn with<K: TlsKey, R>(value: K::Value, body: impl FnOnce() -> R) -> R {
    K::slot().with(|slot| {
        let previous = slot.0.borrow_mut().replace(value);
        let _restore = Restore { slot, previous };

        body()
    })
}

/// Clones the value currently installed for this key on the calling thread.
///
/// The slot is borrowed while [`Clone::clone`] runs. The returned value can be
/// used independently of the slot.
///
/// # Panics
///
/// Panics if this key has no installed value or its slot is unavailable during
/// thread teardown.
#[track_caller]
pub fn get_tls<K: TlsKey>() -> K::Value {
    K::slot()
        .with(|slot| slot.0.borrow().as_ref().cloned())
        .unwrap_or_else(|| {
            panic!(
                "typed_tls.contract: no value installed for {}",
                std::any::type_name::<K>()
            )
        })
}
