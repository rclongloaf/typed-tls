# typed-tls

[English](README.md)

Типизированный локальный контекст потока для Rust с независимыми ключами и установкой на время вызова. Подходит для передачи контекста по цепочкам синхронных вызовов. У библиотеки нет зависимостей.

## Владеющие значения

`with` устанавливает значение на время колбэка. `get_tls` клонирует текущее значение и паникует, если под ключом ничего не установлено. Если при чтении нужно клонировать только указатель, используйте `Rc<T>` или `Arc<T>`.

```rust
use typed_tls::{declare_tls_key, get_tls, with};

declare_tls_key!(RequestId: u64);

fn request_id() -> u64 {
    get_tls::<RequestId>()
}

assert_eq!(with::<RequestId, _>(42, request_id), 42);
```

## Заимствованные значения

`borrowed::with` устанавливает общую ссылку на существующее значение, в том числе на локальную переменную. `with_current` передаёт `&T` в колбэк и паникует, если под ключом ничего не установлено. Если отсутствие значения допустимо, `try_with_current` вернёт `Err(BorrowedTlsError::NotInstalled)` и пропустит колбэк. Из колбэка можно вернуть владеющий результат, например клон самого значения.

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

## Область действия и потоки

- У каждого ключа свой слот в каждом потоке. Два ключа с одинаковым типом значения независимы.
- Вложенная установка под тем же ключом временно заменяет значение. Предыдущее значение восстанавливается при выходе из колбэка, в том числе при раскрутке стека после паники.
- Контекст действует на время синхронного вызова. Если колбэк возвращает future, к моменту её опроса контекст уже восстановлен.

Запустите тесты командой `cargo test`. Команда `cargo doc --open` соберёт и откроет документацию API.
