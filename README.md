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

`borrowed::with` installs a shared reference to an existing value, including a stack-local value. `with_current` passes an `&T` to the reader and panics if the key is unset. When the key can be unset, use `try_with_current`, which returns `Err(BorrowedTlsError::NotInstalled)` without calling the reader. The reader can return an owned result, such as a clone of the value.

```rust
use typed_tls::borrowed::{
    BorrowedTlsError, declare_tls_key, try_with_current, with, with_current,
};

struct Config {
    port: u16,
}

declare_tls_key!(CurrentConfig: Config);

fn port() -> u16 {
    with_current::<CurrentConfig, _>(|config| config.port)
}

let config = Config { port: 8080 };

assert_eq!(with::<CurrentConfig, _>(&config, port), 8080);
assert_eq!(
    try_with_current::<CurrentConfig, _>(|config| config.port),
    Err(BorrowedTlsError::NotInstalled),
);
```

## Scope and threads

- Every key has a separate slot on every thread. Two keys for the same type are independent.
- Nesting installations for the same key temporarily replaces its value. The previous value is restored when the callback returns or unwinds.
- Installation lasts through the synchronous callback. If the callback returns a future, the context is already restored by the time the future is polled.

Run the tests with `cargo test` or build the API documentation with `cargo doc --open`.
