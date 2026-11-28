/// Declares a named static key for a scoped thread-local reference.
///
/// ```
/// use typed_tls::scoped_tls;
///
/// scoped_tls!(static LABEL: str);
///
/// let label = String::from("hello");
/// LABEL.set(&label, || {
///     assert_eq!(LABEL.with(str::len), 5);
/// });
/// ```
#[macro_export]
macro_rules! scoped_tls {
    ($(#[$meta:meta])* $vis:vis static $name:ident : $value:ty $(;)?) => {
        $(#[$meta])*
        $vis static $name: $crate::ScopedKey<$value> = $crate::scoped_tls!(@key $name: $value);
    };
    (@key $name:ident : $value:ty) => {{
        ::std::thread_local! {
            static SLOT: $crate::__private::Slot<$value> =
                const { $crate::__private::Slot::empty() };
        }

        $crate::ScopedKey::new(
            &SLOT,
            ::std::concat!(::std::module_path!(), "::", ::std::stringify!($name)),
        )
    }};
}

/// Declares a type that implements [`crate::TlsKey`].
///
/// Use `typed_tls!(Label: str)` to create a new TLS slot, or
/// `typed_tls!(Label: str = &LABEL)` to use an existing static key.
///
/// The declaration accepts a visibility and optional doc comments. Put a
/// `#[cfg]` attribute on the invocation to conditionally declare the type.
///
/// ```
/// use typed_tls::{TlsKey, typed_tls};
///
/// typed_tls!(
///     /// A TLS key for the active label.
///     pub Label: str
/// );
///
/// let label = String::from("hello");
/// assert_eq!(Label::set(&label, || Label::with(str::len)), 5);
/// ```
#[macro_export]
macro_rules! typed_tls {
    ($(#[doc = $doc:expr])* $vis:vis $name:ident : $value:ty = $key:expr $(;)?) => {
        $(#[doc = $doc])*
        $vis struct $name;

        impl $crate::TlsKey for $name {
            type Value = $value;
            const KEY: &'static $crate::ScopedKey<Self::Value> = $key;
        }
    };

    ($(#[doc = $doc:expr])* $vis:vis $name:ident : $value:ty $(;)?) => {
        $crate::typed_tls! {
            $(#[doc = $doc])*
            $vis $name: $value = {
                static KEY: $crate::ScopedKey<$value> = $crate::scoped_tls!(@key $name: $value);
                &KEY
            };
        }
    };
}
