# typed-tls

[English](#user-content-readme-en) · [Русский](#user-content-readme-ru)

<details name="typed-tls-readme-language" lang="en" open>
<summary>English</summary>

<a id="readme-en"></a>

Named thread-local keys for shared references in Rust. Use them to pass context through synchronous call chains. The crate has no dependencies.

## Installation

```sh
cargo add typed-tls
```

Requires Rust 1.85 or newer.

## Quick start

Declare a key with `typed_tls!` and access it through the generated type.

```rust
use typed_tls::{AccessError, TlsKey, typed_tls};

typed_tls!(Label: str);

let label = String::from("hello");

let length = Label::set(&label, || Label::with(str::len));
assert_eq!(length, 5);
assert_eq!(Label::try_with(str::len), Err(AccessError::NotInstalled));
```

- `set` installs a shared reference for the duration of a callback. On return or unwind, it restores the previous reference.
- `with` hands the current reference to a callback. It panics when the key is unset.
- `try_with` returns `Err(AccessError::NotInstalled)` for an unset key. `is_set` checks whether a reference is available.

Every key has a separate slot in each thread. A callback can use the reference or return an owned result, such as a clone. If the callback returns a future, the context is already restored by the time the future is polled.

## Values that borrow local data

Use `dyn Trait` to install a listener that borrows local data.

```rust
use typed_tls::{TlsKey, typed_tls};

typed_tls!(Listener: dyn Fn() -> usize);

let message = String::from("hello");
let listener = || message.len();
Listener::set(&listener, || {
    assert_eq!(Listener::with(|call| call()), 5);

    // Capture the current listener and install a wrapper.
    Listener::with(|previous| {
        let doubled = || previous() * 2;
        Listener::set(&doubled, || {
            assert_eq!(Listener::with(|call| call()), 10);
        });
    });

    // The inner set has restored the original listener.
    assert_eq!(Listener::with(|call| call()), 5);
});
assert!(!Listener::is_set());
```

For a type with a lifetime parameter, declare it explicitly with `for<'scope>`.

```rust
use typed_tls::{TlsKey, typed_tls};

struct Request<'scope> {
    path: &'scope str,
}

typed_tls!(RequestKey: for<'scope> Request<'scope>);

let path = String::from("/ready");
let request = Request { path: &path };
let length = RequestKey::set(&request, || RequestKey::with(|request| request.path.len()));
assert_eq!(length, 6);
```

The compiler checks that readers can safely use a shorter lifetime. A field of type `&'scope str` works. A `Cell<&'scope str>` is rejected because a reader could store a shorter-lived reference in it. Installation uses no heap allocation.

You can also use an explicit lifetime for a trait object with additional bounds, such as `for<'scope> (dyn Listener + Send + 'scope)`. Use `dyn Trait + 'static` for a fixed trait object type.

## Keys selected by type

A generic function can work with different TLS slots. The caller selects the slot by supplying the key type as a type argument. `Fixed<str>` means the key's value type is `str` at every scope lifetime.

```rust
use typed_tls::{Fixed, TlsKey, typed_tls};

typed_tls!(Label: str);

fn length<K: TlsKey<Item = Fixed<str>>>() -> usize {
    K::with(str::len)
}

assert_eq!(Label::set("ready", length::<Label>), 5);
```

### Use an existing static key

Associate a type with an existing static key to use the same TLS slot in generic code and in code that already accesses the key directly.

```rust
use typed_tls::{Fixed, ScopedKey, TlsKey, scoped_tls, typed_tls};

scoped_tls!(static LABEL: str);
typed_tls!(Label: str = &LABEL);

fn is_ready(key: &ScopedKey<Fixed<str>>) -> bool {
    key.with(|label| label == "ready")
}

let label = String::from("ready");
LABEL.set(&label, || {
    assert_eq!(Label::with(str::len), 5);
    assert!(is_ready(Label::KEY));
});
```

For a key with an explicit lifetime, declare `scoped_tls!(static REQUEST: for<'scope> Request<'scope>);` and attach to it with `typed_tls!(SharedRequestKey: for<'scope> Request<'scope> = &REQUEST);`.

### Matching TLS keys for data and handlers

A shared key type parameter lets the compiler check that data and its handler use the same TLS key. Type aliases give names to data types bound to specific keys.

```rust
use std::marker::PhantomData;
use typed_tls::{Fixed, TlsKey, typed_tls};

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

impl<K: TlsKey<Item = Fixed<str>>> Renderer<K> {
    fn new() -> Self {
        Self(PhantomData)
    }

    // The renderer only accepts labels with the same key type K.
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
use typed_tls::{Fixed, ScopedKey, scoped_tls};

scoped_tls!(static UI_PREFIX: str);
scoped_tls!(static LOG_PREFIX: str);

// 32 bytes total on 64-bit macOS (Apple Silicon).
struct LabelWithKey {
    text: String, // 24 bytes
    key: &'static ScopedKey<Fixed<str>>, // 8 bytes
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

</details>

<details name="typed-tls-readme-language" lang="ru">
<summary>Русский</summary>

<a id="readme-ru"></a>

Именованные локальные ключи потока для общих ссылок в Rust. Подходят для передачи контекста по цепочкам синхронных вызовов. У библиотеки нет зависимостей.

## Установка

```sh
cargo add typed-tls
```

Требуется Rust 1.85 или новее.

## Быстрый старт

Объявите ключ через `typed_tls!` и обращайтесь к нему через сгенерированный тип.

```rust
use typed_tls::{AccessError, TlsKey, typed_tls};

typed_tls!(Label: str);

let label = String::from("hello");

let length = Label::set(&label, || Label::with(str::len));
assert_eq!(length, 5);
assert_eq!(Label::try_with(str::len), Err(AccessError::NotInstalled));
```

- `set` устанавливает общую ссылку на время колбэка и восстанавливает предыдущую при выходе, в том числе при раскрутке стека после паники.
- `with` передаёт текущую ссылку в колбэк. Если под ключом ничего не установлено, вызов паникует.
- `try_with` возвращает `Err(AccessError::NotInstalled)` для пустого слота. `is_set` проверяет наличие ссылки.

У каждого ключа свой слот в каждом потоке. Колбэк может работать с ссылкой или вернуть владеющий результат, например клон значения. Если колбэк возвращает future, к моменту её опроса контекст уже восстановлен.

## Значения с локальными заимствованиями

Используйте `dyn Trait`, чтобы установить слушателя, который заимствует локальные данные.

```rust
use typed_tls::{TlsKey, typed_tls};

typed_tls!(Listener: dyn Fn() -> usize);

let message = String::from("hello");
let listener = || message.len();
Listener::set(&listener, || {
    assert_eq!(Listener::with(|call| call()), 5);

    // Захватываем текущего слушателя и временно ставим обёртку.
    Listener::with(|previous| {
        let doubled = || previous() * 2;
        Listener::set(&doubled, || {
            assert_eq!(Listener::with(|call| call()), 10);
        });
    });

    // После внутреннего set исходный слушатель восстановлен.
    assert_eq!(Listener::with(|call| call()), 5);
});
assert!(!Listener::is_set());
```

Для типа с параметром времени жизни укажите его явно через `for<'scope>`.

```rust
use typed_tls::{TlsKey, typed_tls};

struct Request<'scope> {
    path: &'scope str,
}

typed_tls!(RequestKey: for<'scope> Request<'scope>);

let path = String::from("/ready");
let request = Request { path: &path };
let length = RequestKey::set(&request, || RequestKey::with(|request| request.path.len()));
assert_eq!(length, 6);
```

Компилятор проверяет, что время жизни можно безопасно сократить при чтении. Поле типа `&'scope str` подходит. Тип `Cell<&'scope str>` компилятор отклонит, потому что через него можно записать ссылку с более коротким временем жизни. Установка значения обходится без аллокаций.

Явный lifetime можно использовать и для объектов трейтов с дополнительными ограничениями, например `for<'scope> (dyn Listener + Send + 'scope)`. Для объекта трейта с фиксированным типом используйте `dyn Trait + 'static`.

## Выбор ключа по типу

Одна обобщённая функция может работать с разными TLS-слотами. Вызывающий код выбирает слот, передавая тип ключа как аргумент типа. `Fixed<str>` означает, что тип значения ключа — `str` при любом времени жизни установки.

```rust
use typed_tls::{Fixed, TlsKey, typed_tls};

typed_tls!(Label: str);

fn length<K: TlsKey<Item = Fixed<str>>>() -> usize {
    K::with(str::len)
}

assert_eq!(Label::set("ready", length::<Label>), 5);
```

### Привязка к существующему статическому ключу

Свяжите тип с существующим статическим ключом, чтобы обобщённый код и код, который обращается к ключу напрямую, могли работать с одним TLS-слотом.

```rust
use typed_tls::{Fixed, ScopedKey, TlsKey, scoped_tls, typed_tls};

scoped_tls!(static LABEL: str);
typed_tls!(Label: str = &LABEL);

fn is_ready(key: &ScopedKey<Fixed<str>>) -> bool {
    key.with(|label| label == "ready")
}

let label = String::from("ready");
LABEL.set(&label, || {
    assert_eq!(Label::with(str::len), 5);
    assert!(is_ready(Label::KEY));
});
```

Для ключа с явным временем жизни объявите `scoped_tls!(static REQUEST: for<'scope> Request<'scope>);` и привяжите к нему тип через `typed_tls!(SharedRequestKey: for<'scope> Request<'scope> = &REQUEST);`.

### Совместимость данных и обработчика по TLS-ключу

Общий параметр типа позволяет компилятору проверить, что данные и их обработчик используют один TLS-ключ. Псевдонимы дают имена типам данных, привязанным к конкретным ключам.

```rust
use std::marker::PhantomData;
use typed_tls::{Fixed, TlsKey, typed_tls};

typed_tls!(UiPrefix: str);
typed_tls!(LogPrefix: str);

// 24 байта на 64-битной macOS (Apple Silicon).
struct Label<K>(
    String, // 24 байта
    PhantomData<fn() -> K>, // 0 байт
);

impl<K> Label<K> {
    fn new(text: &str) -> Self {
        Self(text.into(), PhantomData)
    }
}

type UiLabel = Label<UiPrefix>;
type LogLabel = Label<LogPrefix>;

struct Renderer<K>(PhantomData<fn() -> K>);

impl<K: TlsKey<Item = Fixed<str>>> Renderer<K> {
    fn new() -> Self {
        Self(PhantomData)
    }

    // Рендерер принимает только лейблы с тем же типом ключа K.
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

### Выбор ключа по типу или по ссылке

Задавайте ключ параметром типа, если выбор TLS-слота должен быть фиксирован при компиляции. Храните ссылку на ключ, если слот нужно выбирать или менять во время выполнения.

```rust
use typed_tls::{Fixed, ScopedKey, scoped_tls};

scoped_tls!(static UI_PREFIX: str);
scoped_tls!(static LOG_PREFIX: str);

// 32 байта на 64-битной macOS (Apple Silicon).
struct LabelWithKey {
    text: String, // 24 байта
    key: &'static ScopedKey<Fixed<str>>, // 8 байт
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

Запустите тесты командой `cargo test`. Команда `cargo doc --open` соберёт и откроет документацию API.

## Лицензия

Библиотека доступна на условиях MIT или Apache-2.0 по вашему выбору. [MIT](LICENSE-MIT) · [Apache-2.0](LICENSE-APACHE)

</details>
