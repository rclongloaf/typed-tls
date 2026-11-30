/// Declares a named static key for a scoped thread-local reference.
///
/// A plain `dyn Trait` declaration accepts local borrows. Use `for<'scope> Type<'scope>` to name the
/// lifetime explicitly, including for trait objects with additional bounds.
/// The type must be covariant in that lifetime. An explicit
/// `dyn Trait + 'static` declaration uses a [`crate::Fixed`] value family.
///
/// ```compile_fail
/// use std::cell::Cell;
/// use typed_tls::scoped_tls;
///
/// scoped_tls!(static INVARIANT: for<'scope> Cell<&'scope str>);
/// ```
///
/// ```compile_fail
/// use typed_tls::scoped_tls;
///
/// scoped_tls!(static LISTENER: dyn Fn());
/// let escaped = LISTENER.set(&|| {}, || LISTENER.with(|listener| listener));
/// escaped();
/// ```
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
    ($(#[$meta:meta])* $vis:vis static $name:ident : dyn $bound:path $(;)?) => {
        $crate::scoped_tls! {
            $(#[$meta])* $vis static $name : for<'scope> (dyn $bound + 'scope)
        }
    };
    ($(#[$meta:meta])* $vis:vis static $name:ident : for<$scope:lifetime> $value:ty $(;)?) => {
        $(#[$meta])*
        $vis static $name: $crate::ScopedKey<
            $crate::scoped_tls!(@family for<$scope> $value)
        > = $crate::scoped_tls!(@borrowed_key $name: for<$scope> $value);
    };
    (@family for<$scope:lifetime> $value:ty) => {
        dyn for<$scope> $crate::ScopedValue<$scope, Value = $value>
    };
    (@borrowed_key $name:ident : for<$scope:lifetime> $value:ty) => {{
        type __TypedTlsValueFamily = $crate::scoped_tls!(@family for<$scope> $value);

        fn check_covariance<'short, 'long: 'short>(
            value: ::std::marker::PhantomData<
                &'short <__TypedTlsValueFamily as $crate::ScopedValue<'long>>::Value,
            >,
        ) -> ::std::marker::PhantomData<
            &'short <__TypedTlsValueFamily as $crate::ScopedValue<'short>>::Value,
        > {
            value
        }

        // SAFETY: the macro substitutes only the lifetime in the same type
        // expression. PhantomData requires subtyping here without value coercions.
        unsafe {
            $crate::ScopedKey::<__TypedTlsValueFamily>::new_borrowed(
                $crate::scoped_tls!(@slot <__TypedTlsValueFamily as $crate::ScopedValue<'static>>::Value),
                $crate::scoped_tls!(@name $name),
            )
        }
    }};
    ($(#[$meta:meta])* $vis:vis static $name:ident : $value:ty $(;)?) => {
        $(#[$meta])*
        $vis static $name: $crate::ScopedKey<$crate::Fixed<$value>> = $crate::scoped_tls!(@key $name: $value);
    };
    (@key $name:ident : $value:ty) => {
        $crate::ScopedKey::new(
            $crate::scoped_tls!(@slot $value),
            $crate::scoped_tls!(@name $name),
        )
    };
    (@slot $value:ty) => {{
        ::std::thread_local! {
            static SLOT: $crate::__private::Slot<$value> =
                const { $crate::__private::Slot::empty() };
        }

        &SLOT
    }};
    (@name $name:ident) => {
        ::std::concat!(::std::module_path!(), "::", ::std::stringify!($name))
    };
}

/// Declares a type that implements [`crate::TlsKey`].
///
/// Use `typed_tls!(Label: str)` to create a new TLS slot, or
/// `typed_tls!(Label: str = &LABEL)` to use an existing static key.
///
/// The value syntax is the same as for [`crate::scoped_tls!`].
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
    ($(#[doc = $doc:expr])* $vis:vis $name:ident : dyn $bound:path $(= $key:expr)? $(;)?) => {
        $crate::typed_tls! {
            $(#[doc = $doc])* $vis $name: for<'scope> (dyn $bound + 'scope) $(= $key)?
        }
    };
    ($(#[doc = $doc:expr])* $vis:vis $name:ident : for<$scope:lifetime> $value:ty $(= $key:expr)? $(;)?) => {
        $crate::typed_tls! {
            @declare [$(#[doc = $doc])* $vis $name]
            $crate::scoped_tls!(@family for<$scope> $value),
            $crate::typed_tls!(
                @key $crate::scoped_tls!(@family for<$scope> $value),
                $crate::scoped_tls!(@borrowed_key $name: for<$scope> $value)
                $(, $key)?
            )
        }
    };
    ($(#[doc = $doc:expr])* $vis:vis $name:ident : $value:ty $(= $key:expr)? $(;)?) => {
        $crate::typed_tls! {
            @declare [$(#[doc = $doc])* $vis $name]
            $crate::Fixed<$value>,
            $crate::typed_tls!(
                @key $crate::Fixed<$value>, $crate::scoped_tls!(@key $name: $value) $(, $key)?
            )
        }
    };
    (@declare [$(#[doc = $doc:expr])* $vis:vis $name:ident] $family:ty, $key:expr) => {
        $(#[doc = $doc])*
        $vis struct $name;

        impl $crate::TlsKey for $name {
            type Item = $family;
            const KEY: &'static $crate::ScopedKey<Self::Item> = $key;
        }
    };
    (@key $family:ty, $default:expr, $existing:expr) => {
        $existing
    };
    (@key $family:ty, $default:expr) => {{
        static KEY: $crate::ScopedKey<$family> = $default;
        &KEY
    }};
}
