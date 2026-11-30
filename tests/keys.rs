#![forbid(unsafe_code)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::thread;

use typed_tls::{
    AccessError::NotInstalled, Fixed, ScopedKey, ScopedValue, TlsKey, scoped_tls, typed_tls,
};

scoped_tls!(static LABEL: str);
scoped_tls!(static OTHER_LABEL: str);

#[test]
fn generated_key_types_with_the_same_value_type_have_independent_slots() {
    typed_tls!(First: str);
    typed_tls!(Second: str);

    fn read<K: TlsKey<Item = Fixed<str>>>() -> usize {
        K::with(str::len)
    }

    First::set("first", || {
        assert_eq!(Second::try_with(str::len), Err(NotInstalled));

        Second::set("second", || {
            assert_eq!(read::<First>(), 5);
            assert_eq!(read::<Second>(), 6);
        });

        assert!(First::is_set());
        assert!(!Second::is_set());
    });

    assert!(!First::is_set());
}

#[test]
fn type_and_named_key_share_the_same_slot() {
    typed_tls!(Label: str = &LABEL);

    fn length<K: TlsKey<Item = Fixed<str>>>() -> usize {
        K::with(str::len)
    }

    assert!(ptr::eq(Label::KEY, &LABEL));
    assert!(!Label::is_set());
    assert_eq!(Label::try_with(str::len), Err(NotInstalled));

    Label::set("outer", || {
        assert!(Label::is_set());
        assert_eq!(LABEL.with(str::len), 5);

        LABEL.set("inner label", || assert_eq!(length::<Label>(), 11));

        assert_eq!(Label::try_with(str::len), Ok(5));
    });

    assert!(!LABEL.is_set());
}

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
    fn len(key: &ScopedKey<Fixed<str>>) -> usize {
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
    let listener = || {
        counter.set(counter.get() + 1);
        counter.get()
    };

    assert_eq!(
        LISTENER.set(&listener, || LISTENER.with(|current| current())),
        1
    );
    assert_eq!(counter.get(), 1);
}

#[test]
fn a_borrowed_listener_can_forward_to_its_predecessor() {
    scoped_tls!(static LISTENER: dyn Fn() -> u32);

    let outer_value = 20;
    let inner_value = 22;
    let outer = || outer_value;

    LISTENER.set(&outer, || {
        LISTENER.with(|previous| {
            let forward = || previous() + inner_value;
            let panic = catch_unwind(AssertUnwindSafe(|| {
                LISTENER.set(&forward, || {
                    assert!(LISTENER.is_set());
                    assert_eq!(LISTENER.try_with(|current| current()), Ok(42));
                    panic!("unwind borrowed listener");
                });
            }));

            assert_eq!(
                panic.unwrap_err().downcast_ref::<&str>().copied(),
                Some("unwind borrowed listener")
            );
            assert_eq!(LISTENER.with(|current| current()), 20);
        });
    });

    assert!(!LISTENER.is_set());
    assert_eq!(LISTENER.try_with(|current| current()), Err(NotInstalled));
}

#[test]
fn an_explicit_family_can_borrow_data() {
    struct Request<'scope> {
        path: &'scope str,
    }

    scoped_tls!(
        static REQUEST: for<'short> Request<'short>;
    );

    let path = String::from("/ready");
    let request = Request { path: &path };
    REQUEST.set(&request, || {
        assert_eq!(REQUEST.with(|current| current.path.len()), 6);
    });
}

#[test]
fn an_explicit_static_object_has_a_fixed_type_key() {
    scoped_tls!(static LISTENER: dyn Fn() -> u32 + 'static);

    fn call(key: &ScopedKey<Fixed<dyn Fn() -> u32>>) -> u32 {
        key.with(|listener| listener())
    }

    LISTENER.set(&|| 42, || assert_eq!(call(&LISTENER), 42));
}

#[test]
fn a_typed_listener_key_accepts_local_captures() {
    typed_tls!(Listener: dyn Fn() -> u32);

    let local = 42;
    let listener = || local;
    let result = Listener::set(&listener, || Listener::with(|current| current()));

    assert_eq!(result, 42);
    assert_eq!(Listener::try_with(|current| current()), Err(NotInstalled));
}

#[test]
fn a_typed_listener_can_reuse_an_existing_borrowed_key() {
    type ListenerFamily = dyn for<'scope> ScopedValue<'scope, Value = dyn Fn() -> u32 + 'scope>;

    scoped_tls!(static LISTENER: dyn Fn() -> u32);
    typed_tls!(Listener: dyn Fn() -> u32 = &LISTENER);

    fn current<K: TlsKey<Item = ListenerFamily>>() -> u32 {
        K::with(|listener| listener())
    }

    let outer_value = 20;
    let inner_value = 22;
    let outer = || outer_value;

    LISTENER.set(&outer, || {
        Listener::with(|previous| {
            let forward = || previous() + inner_value;
            Listener::set(&forward, || {
                assert_eq!(LISTENER.with(|listener| listener()), 42);
                assert_eq!(current::<Listener>(), 42);
            });
        });

        assert_eq!(current::<Listener>(), 20);
    });

    assert!(!Listener::is_set());
}

#[test]
fn typed_keys_accept_an_explicit_lifetime() {
    struct Request<'scope>(&'scope str);

    typed_tls!(Owned: for<'scope> Request<'scope>);
    scoped_tls!(static REQUEST: for<'scope> Request<'scope>);
    typed_tls!(Shared: for<'scope> Request<'scope> = &REQUEST);

    let text = String::from("ready");
    let request = Request(&text);

    Owned::set(&request, || {
        assert_eq!(Owned::with(|request| request.0.len()), 5);
        assert!(!Shared::is_set());
    });
    Shared::set(&request, || {
        assert!(REQUEST.is_set());
        assert_eq!(Shared::with(|request| request.0.len()), 5);
    });
}
