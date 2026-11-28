/// Declares a zero-sized key with its own slot for an owned value.
///
/// ```
/// use typed_tls::{declare_tls_key, get_tls, with};
///
/// declare_tls_key!(pub Domain: u32);
/// declare_tls_key!(pub Presentation: u32);
///
/// with::<Domain, _>(1, || {
///     with::<Presentation, _>(2, || {
///         assert_eq!(get_tls::<Domain>(), 1);
///         assert_eq!(get_tls::<Presentation>(), 2);
///     });
/// });
/// ```
#[macro_export]
macro_rules! declare_tls_key {
    ($(#[$meta:meta])* $vis:vis $name:ident : $value:ty $(;)?) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default)]
        $vis struct $name;

        impl $crate::TlsKey for $name {
            type Value = $value;

            fn slot() -> &'static ::std::thread::LocalKey<
                $crate::__private::OwnedSlot<Self::Value>
            > {
                ::std::thread_local! {
                    static VALUE: $crate::__private::OwnedSlot<$value> =
                        const { $crate::__private::OwnedSlot::empty() };
                }

                &VALUE
            }
        }
    };
}

/// Declares a zero-sized key with its own slot for a shared reference.
///
/// ```
/// use typed_tls::{
///     BorrowedTlsError, declare_borrowed_tls_key, try_with_current, with_borrowed,
/// };
///
/// declare_borrowed_tls_key!(pub Label: str);
///
/// let label = String::from("hello");
/// let len = with_borrowed::<Label, _>(label.as_str(), || {
///     try_with_current::<Label, _>(str::len)
/// });
/// assert_eq!(len, Ok(5));
/// assert_eq!(try_with_current::<Label, _>(str::len), Err(BorrowedTlsError::NotInstalled));
/// ```
#[macro_export]
macro_rules! declare_borrowed_tls_key {
    ($(#[$meta:meta])* $vis:vis $name:ident : $value:ty $(;)?) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default)]
        $vis struct $name;

        impl $crate::BorrowedTlsKey for $name {
            type Value = $value;

            fn slot() -> &'static ::std::thread::LocalKey<
                $crate::__private::BorrowedSlot<Self::Value>
            > {
                ::std::thread_local! {
                    static VALUE: $crate::__private::BorrowedSlot<$value> =
                        const { $crate::__private::BorrowedSlot::empty() };
                }

                &VALUE
            }
        }
    };
}
