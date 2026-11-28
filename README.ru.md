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

`with_borrowed` устанавливает общую ссылку на существующее значение, в том числе на локальную переменную. `try_with_current` передаёт `&T` на время колбэка чтения. Колбэк может вернуть владеющий результат, а компилятор ограничивает время жизни ссылки этим вызовом. Если значение не установлено, чтение возвращает `Err(BorrowedTlsError::NotInstalled)` и пропускает колбэк.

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

## Область действия и потоки

- У каждого ключа свой слот в каждом потоке. Два ключа с одинаковым типом значения независимы.
- Вложенная установка под тем же ключом временно заменяет значение. Предыдущее значение восстанавливается при выходе из колбэка, в том числе при раскрутке стека после паники.
- Контекст действует на время синхронного вызова. Если колбэк возвращает future, к моменту её опроса контекст уже восстановлен.

Запустите тесты командой `cargo test`. Команда `cargo doc --open` соберёт и откроет документацию API.
