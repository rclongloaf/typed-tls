# typed-tls

[Русский](README.ru.md)

Typed thread-local context for Rust, with independent keys and scoped installation. Use it to pass context through synchronous call chains. The crate has no dependencies.

## Owned values

`with` installs a value for the duration of a callback. `get_tls` clones the current value and panics if the key is unset. An `Rc<T>` or `Arc<T>` works well when reads should clone only a handle.

```rust
use typed_tls::{declare_tls_key, get_tls, with};

declare_tls_key!(RequestId: u64);

fn request_id() -> u64 {
    get_tls::<RequestId>()
}

assert_eq!(with::<RequestId, _>(42, request_id), 42);
```

## Borrowed values

`with_borrowed` installs a shared reference to an existing value, including a stack-local value. `try_with_current` gives the reader an `&T` for the duration of its callback. The callback can return an owned result, and the compiler keeps the reference from escaping. A read outside the installation returns `Err(BorrowedTlsError::NotInstalled)` without calling the reader.

```rust
use typed_tls::{
    BorrowedTlsError, declare_borrowed_tls_key, try_with_current, with_borrowed,
};

struct Config {
    port: u16,
}

declare_borrowed_tls_key!(CurrentConfig: Config);

fn port() -> Result<u16, BorrowedTlsError> {
    try_with_current::<CurrentConfig, _>(|config| config.port)
}

let config = Config { port: 8080 };

assert_eq!(with_borrowed::<CurrentConfig, _>(&config, port), Ok(8080));
assert_eq!(port(), Err(BorrowedTlsError::NotInstalled));
```

## Scope and threads

- Every key has a separate slot on every thread. Two keys for the same type are independent.
- Nesting installations for the same key temporarily replaces its value. The previous value is restored when the callback returns or unwinds.
- Installation lasts through the synchronous callback. If the callback returns a future, the context is already restored by the time the future is polled.

Run the tests with `cargo test` or build the API documentation with `cargo doc --open`.
