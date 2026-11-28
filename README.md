# typed-tls

[Русский](README.ru.md)

Named thread-local keys for shared references in Rust. Use them to pass context through synchronous call chains. The crate has no dependencies.

```rust
use typed_tls::{AccessError, scoped_tls};

scoped_tls!(static LABEL: str);

let label = String::from("hello");

let length = LABEL.set(&label, || LABEL.with(str::len));
assert_eq!(length, 5);
assert_eq!(LABEL.try_with(str::len), Err(AccessError::NotInstalled));
```

- `set` installs a shared reference for the duration of a callback. On return or unwind, it restores the previous reference.
- `with` hands the current reference to a callback. It panics when the key is unset.
- `try_with` returns `Err(AccessError::NotInstalled)` for an unset key. `is_set` checks whether a reference is available.

Every key has a separate slot in each thread. A callback can use the reference or return an owned result, such as a clone. If the callback returns a future, the context is already restored by the time the future is polled.

Run the tests with `cargo test` or build the API documentation with `cargo doc --open`.

## License

This crate is available under either MIT or Apache-2.0, at your option. [MIT](LICENSE-MIT) · [Apache-2.0](LICENSE-APACHE)
