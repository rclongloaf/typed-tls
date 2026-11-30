# Changelog

## 1.1.0

- Both `scoped_tls!` and `typed_tls!` accept values that borrow local data. Use `dyn Trait` or declare a lifetime explicitly with `for<'scope> Type<'scope>`.
- Explicit key types with a fixed value type now use `ScopedKey<Fixed<T>>`. Use `dyn Trait + 'static` for a fixed trait object type.
- Generic bounds and manual implementations of `TlsKey` now use `Item`, for example `TlsKey<Item = Fixed<str>>`.

## 1.0.0

First release on crates.io.

- Declare named thread-local keys for shared references with `scoped_tls!`.
- Use `typed_tls!(Label: str)` to select a new key through a type parameter, or `typed_tls!(Label: str = &LABEL)` to share an existing slot with generic code.
- Install a reference with `set` for the duration of a synchronous callback. The previous reference is restored on return or unwind.
- Read required context with `with`, use `try_with` for optional reads, and check for an installed reference with `is_set`.
- Requires Rust 1.85 or newer. Dual-licensed under MIT or Apache-2.0.
