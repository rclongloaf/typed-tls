use std::panic::catch_unwind;
use std::ptr;
use std::thread;

use typed_tls::{
    BorrowedTlsError::NotInstalled, declare_borrowed_tls_key, try_with_current, with_borrowed,
};

declare_borrowed_tls_key!(Label: str);
declare_borrowed_tls_key!(OtherLabel: str);

#[test]
fn missing_value_returns_an_error_without_calling_the_reader() {
    assert_eq!(
        try_with_current::<Label, ()>(|_| panic!("reader called without a context")),
        Err(NotInstalled)
    );
}

#[test]
fn reads_the_same_stack_value_without_a_clone_bound() {
    struct Config {
        port: u16,
    }

    declare_borrowed_tls_key!(ConfigKey: Config);

    let config = Config { port: 8080 };
    let port = with_borrowed::<ConfigKey, _>(&config, || {
        try_with_current::<ConfigKey, _>(|current| {
            assert!(ptr::eq(current, &config));
            current.port
        })
    });

    assert_eq!(port, Ok(8080));
    assert_eq!(
        try_with_current::<ConfigKey, _>(|current| current.port),
        Err(NotInstalled)
    );
}

#[test]
fn nested_installation_keeps_active_readers_valid_and_restores_previous_value() {
    let outer = String::from("outer");
    let inner = String::from("inner");

    with_borrowed::<Label, _>(&outer, || {
        try_with_current::<Label, _>(|before| {
            with_borrowed::<Label, _>(&inner, || {
                assert_eq!(
                    try_with_current::<Label, _>(str::to_owned),
                    Ok(inner.clone())
                );
                assert_eq!(before, outer);
            });

            assert_eq!(
                try_with_current::<Label, _>(str::to_owned),
                Ok(outer.clone())
            );
            assert_eq!(before, outer);
        })
        .unwrap();
    });

    assert_eq!(try_with_current::<Label, _>(str::len), Err(NotInstalled));
}

#[test]
fn unwind_restores_the_previous_reference() {
    with_borrowed::<Label, _>("outer", || {
        let result = catch_unwind(|| {
            let inner = String::from("inner");
            with_borrowed::<Label, _>(&inner, || {
                try_with_current::<Label, _>(|current| {
                    assert_eq!(current, "inner");
                    panic!("unwind context");
                })
                .unwrap();
            });
        });

        assert!(result.is_err());
        assert_eq!(
            try_with_current::<Label, _>(str::to_owned),
            Ok(String::from("outer"))
        );
    });

    assert_eq!(try_with_current::<Label, _>(str::len), Err(NotInstalled));
}

#[test]
fn keys_of_the_same_type_are_independent() {
    with_borrowed::<Label, _>("outer", || {
        assert_eq!(
            try_with_current::<OtherLabel, _>(str::len),
            Err(NotInstalled)
        );

        with_borrowed::<OtherLabel, _>("other label", || {
            assert_eq!(try_with_current::<Label, _>(str::len), Ok(5));
            assert_eq!(try_with_current::<OtherLabel, _>(str::len), Ok(11));
        });

        assert_eq!(
            try_with_current::<OtherLabel, _>(str::len),
            Err(NotInstalled)
        );
        assert_eq!(try_with_current::<Label, _>(str::len), Ok(5));
    });
}

#[test]
fn each_thread_has_its_own_reference() {
    with_borrowed::<Label, _>("outer", || {
        thread::spawn(|| {
            assert_eq!(try_with_current::<Label, _>(str::len), Err(NotInstalled));

            let inner = String::from("other thread");
            with_borrowed::<Label, _>(&inner, || {
                assert_eq!(try_with_current::<Label, _>(str::len), Ok(12));
            });

            assert_eq!(try_with_current::<Label, _>(str::len), Err(NotInstalled));
        })
        .join()
        .unwrap();

        assert_eq!(try_with_current::<Label, _>(str::len), Ok(5));
    });
}
