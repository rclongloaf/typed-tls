# typed-tls

[Русский](README.ru.md)

Named thread-local keys for shared references in Rust. Use them to pass context through synchronous call chains. The crate has no dependencies.

## Installation

```sh
cargo add typed-tls
```

Requires Rust 1.85 or newer.

## Quick start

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

## Keys selected by type

A generic function can work with different TLS slots. The caller selects the slot by supplying the key type as a type argument.

```rust
use typed_tls::{TlsKey, typed_tls};

typed_tls!(Label: str);

fn length<K: TlsKey<Value = str>>() -> usize {
    K::with(str::len)
}

assert_eq!(Label::set("ready", length::<Label>), 5);
```

### Use an existing static key

Associate a type with an existing static key to use the same TLS slot in generic code and in code that already accesses the key directly.

```rust
use typed_tls::{ScopedKey, TlsKey, scoped_tls, typed_tls};

scoped_tls!(static LABEL: str);
typed_tls!(Label: str = &LABEL);

fn is_ready(key: &ScopedKey<str>) -> bool {
    key.with(|label| label == "ready")
}

let label = String::from("ready");
LABEL.set(&label, || {
    assert_eq!(Label::with(str::len), 5);
    assert!(is_ready(Label::KEY));
});
```

### Matching TLS keys for data and handlers

A shared key type parameter lets the compiler check that data and its handler use the same TLS key. Type aliases give names to data types bound to specific keys.

```rust
use std::marker::PhantomData;
use typed_tls::{TlsKey, typed_tls};

typed_tls!(UiPrefix: str);
typed_tls!(LogPrefix: str);

// 24 bytes total on 64-bit macOS (Apple Silicon).
struct Label<K>(
    String, // 24 bytes
    PhantomData<fn() -> K>, // 0 bytes
);

impl<K> Label<K> {
    fn new(text: &str) -> Self {
        Self(text.into(), PhantomData)
    }
}

type UiLabel = Label<UiPrefix>;
type LogLabel = Label<LogPrefix>;

struct Renderer<K>(PhantomData<fn() -> K>);

impl<K: TlsKey<Value = str>> Renderer<K> {
    fn new() -> Self {
        Self(PhantomData)
    }

    fn render(&self, label: &Label<K>) -> String {
        K::with(|prefix| format!("{prefix}{}", label.0))
    }
}

let ui = UiLabel::new("saved");
let log = LogLabel::new("saved");

let ui_renderer = Renderer::<UiPrefix>::new();
let log_renderer = Renderer::<LogPrefix>::new();

UiPrefix::set("UI: ", || {
    LogPrefix::set("log: ", || {
        let ui_text = ui_renderer.render(&ui);
        let log_text = log_renderer.render(&log);

        assert_eq!(ui_text, "UI: saved");
        assert_eq!(log_text, "log: saved");
    });
});
```

### Choosing a key by type or by reference

Use a type parameter when the choice of TLS slot should be fixed at compile time. Store a key reference when the slot needs to be selected or changed at runtime.

```rust
use typed_tls::{ScopedKey, scoped_tls};

scoped_tls!(static UI_PREFIX: str);
scoped_tls!(static LOG_PREFIX: str);

// 32 bytes total on 64-bit macOS (Apple Silicon).
struct LabelWithKey {
    text: String, // 24 bytes
    key: &'static ScopedKey<str>, // 8 bytes
}

let mut label = LabelWithKey {
    text: String::from("saved"),
    key: &UI_PREFIX,
};

let render = |label: &LabelWithKey| {
    label.key.with(|prefix| format!("{prefix}{}", label.text))
};

UI_PREFIX.set("UI: ", || {
    LOG_PREFIX.set("log: ", || {
        assert_eq!(render(&label), "UI: saved");

        label.key = &LOG_PREFIX;
        assert_eq!(render(&label), "log: saved");
    });
});
```

Run the tests with `cargo test` or build the API documentation with `cargo doc --open`.

## License

This crate is available under either MIT or Apache-2.0, at your option. [MIT](LICENSE-MIT) · [Apache-2.0](LICENSE-APACHE)
