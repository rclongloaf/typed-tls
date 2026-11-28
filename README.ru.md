# typed-tls

[English](README.md)

Именованные локальные ключи потока для общих ссылок в Rust. Подходят для передачи контекста по цепочкам синхронных вызовов. У библиотеки нет зависимостей.

## Установка

```sh
cargo add typed-tls
```

Требуется Rust 1.85 или новее.

## Быстрый старт

```rust
use typed_tls::{AccessError, scoped_tls};

scoped_tls!(static LABEL: str);

let label = String::from("hello");

let length = LABEL.set(&label, || LABEL.with(str::len));
assert_eq!(length, 5);
assert_eq!(LABEL.try_with(str::len), Err(AccessError::NotInstalled));
```

- `set` устанавливает общую ссылку на время колбэка и восстанавливает предыдущую при выходе, в том числе при раскрутке стека после паники.
- `with` передаёт текущую ссылку в колбэк. Если под ключом ничего не установлено, вызов паникует.
- `try_with` возвращает `Err(AccessError::NotInstalled)` для пустого слота. `is_set` проверяет наличие ссылки.

У каждого ключа свой слот в каждом потоке. Колбэк может работать с ссылкой или вернуть владеющий результат, например клон значения. Если колбэк возвращает future, к моменту её опроса контекст уже восстановлен.

## Выбор ключа по типу

Одна обобщённая функция может работать с разными TLS-слотами. Вызывающий код выбирает слот, передавая тип ключа как аргумент типа.

```rust
use typed_tls::{TlsKey, typed_tls};

typed_tls!(Label: str);

fn length<K: TlsKey<Value = str>>() -> usize {
    K::with(str::len)
}

assert_eq!(Label::set("ready", length::<Label>), 5);
```

### Привязка к существующему статическому ключу

Свяжите тип с существующим статическим ключом, чтобы обобщённый код и код, который обращается к ключу напрямую, могли работать с одним TLS-слотом.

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

### Совместимость данных и обработчика по TLS-ключу

Общий параметр типа позволяет компилятору проверить, что данные и их обработчик используют один TLS-ключ. Псевдонимы дают имена типам данных, привязанным к конкретным ключам.

```rust
use std::marker::PhantomData;
use typed_tls::{TlsKey, typed_tls};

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

### Выбор ключа по типу или по ссылке

Задавайте ключ параметром типа, если выбор TLS-слота должен быть фиксирован при компиляции. Храните ссылку на ключ, если слот нужно выбирать или менять во время выполнения.

```rust
use typed_tls::{ScopedKey, scoped_tls};

scoped_tls!(static UI_PREFIX: str);
scoped_tls!(static LOG_PREFIX: str);

// 32 байта на 64-битной macOS (Apple Silicon).
struct LabelWithKey {
    text: String, // 24 байта
    key: &'static ScopedKey<str>, // 8 байт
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
