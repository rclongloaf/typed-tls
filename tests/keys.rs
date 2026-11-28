#![forbid(unsafe_code)]

use std::panic::catch_unwind;
use std::ptr;
use std::thread;

use typed_tls::{AccessError::NotInstalled, ScopedKey, scoped_tls};

scoped_tls!(static LABEL: str);
scoped_tls!(static OTHER_LABEL: str);

#[test]
fn missing_value_returns_an_error_without_calling_the_reader() {
    assert_eq!(
        LABEL.try_with::<()>(|_| panic!("reader called without a context")),
        Err(NotInstalled)
    );
}

#[test]
#[should_panic(expected = "typed_tls.contract: no value installed for keys::LABEL")]
fn missing_required_value_panics_without_calling_the_reader() {
    LABEL.with::<()>(|_| panic!("reader called without a context"));
}

#[test]
fn reads_the_same_stack_value_without_a_clone_bound() {
    struct Config {
        port: u16,
    }

    scoped_tls!(static CONFIG: Config);

    let config = Config { port: 8080 };
    let port = CONFIG.set(&config, || {
        CONFIG.with(|current| {
            assert!(ptr::eq(current, &config));
            current.port
        })
    });

    assert_eq!(port, 8080);
    assert_eq!(CONFIG.try_with(|current| current.port), Err(NotInstalled));
}

#[test]
fn nested_installation_keeps_active_readers_valid_and_restores_previous_value() {
    let outer = String::from("outer");
    let inner = String::from("inner");

    LABEL.set(&outer, || {
        LABEL
            .try_with(|before| {
                LABEL.set(&inner, || {
                    assert_eq!(LABEL.try_with(str::to_owned), Ok(inner.clone()));
                    assert_eq!(before, outer);
                });

                assert_eq!(LABEL.try_with(str::to_owned), Ok(outer.clone()));
                assert_eq!(before, outer);
            })
            .unwrap();
    });

    assert_eq!(LABEL.try_with(str::len), Err(NotInstalled));
}

#[test]
fn unwind_restores_the_previous_reference() {
    LABEL.set("outer", || {
        let result = catch_unwind(|| {
            let inner = String::from("inner");
            LABEL.set(&inner, || {
                LABEL
                    .try_with(|current| {
                        assert_eq!(current, "inner");
                        panic!("unwind context");
                    })
                    .unwrap();
            });
        });

        assert!(result.is_err());
        assert_eq!(LABEL.try_with(str::to_owned), Ok(String::from("outer")));
    });

    assert_eq!(LABEL.try_with(str::len), Err(NotInstalled));
}

#[test]
fn keys_of_the_same_type_are_independent() {
    fn len(key: &ScopedKey<str>) -> usize {
        key.with(str::len)
    }

    assert!(!LABEL.is_set());
    LABEL.set("outer", || {
        assert!(LABEL.is_set());
        assert!(!OTHER_LABEL.is_set());
        assert_eq!(OTHER_LABEL.try_with(str::len), Err(NotInstalled));

        OTHER_LABEL.set("other label", || {
            assert_eq!([&LABEL, &OTHER_LABEL].map(len), [5, 11]);
        });

        assert_eq!(OTHER_LABEL.try_with(str::len), Err(NotInstalled));
        assert_eq!(LABEL.try_with(str::len), Ok(5));
    });
}

#[test]
fn each_thread_has_its_own_reference() {
    LABEL.set("outer", || {
        thread::spawn(|| {
            assert_eq!(LABEL.try_with(str::len), Err(NotInstalled));

            let inner = String::from("other thread");
            LABEL.set(&inner, || {
                assert_eq!(LABEL.try_with(str::len), Ok(12));
            });

            assert_eq!(LABEL.try_with(str::len), Err(NotInstalled));
        })
        .join()
        .unwrap();

        assert_eq!(LABEL.try_with(str::len), Ok(5));
    });
}

#[test]
fn a_trait_object_key_can_borrow_a_non_send_listener() {
    use std::cell::Cell;
    use std::rc::Rc;

    scoped_tls!(static LISTENER: dyn Fn() -> u32);

    let counter = Rc::new(Cell::new(0));
    let shared = counter.clone();
    let listener = move || {
        shared.set(shared.get() + 1);
        shared.get()
    };

    assert_eq!(
        LISTENER.set(&listener, || LISTENER.with(|current| current())),
        1
    );
    assert_eq!(counter.get(), 1);
}
