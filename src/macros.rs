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
        $vis static $name: $crate::ScopedKey<$value> = {
            ::std::thread_local! {
                static SLOT: $crate::__private::Slot<$value> =
                    const { $crate::__private::Slot::empty() };
            }

            $crate::ScopedKey::new(
                &SLOT,
                ::std::concat!(::std::module_path!(), "::", ::std::stringify!($name)),
            )
        };
    };
}
