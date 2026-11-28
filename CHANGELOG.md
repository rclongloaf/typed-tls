# Changelog

## 1.0.0

First release on crates.io.

- Declare named thread-local keys for shared references with `scoped_tls!`.
- Use `typed_tls!(Label: str)` to select a new key through a type parameter, or `typed_tls!(Label: str = &LABEL)` to share an existing slot with generic code.
- Install a reference with `set` for the duration of a synchronous callback. The previous reference is restored on return or unwind.
- Read required context with `with`, use `try_with` for optional reads, and check for an installed reference with `is_set`.
- Requires Rust 1.85 or newer. Dual-licensed under MIT or Apache-2.0.
