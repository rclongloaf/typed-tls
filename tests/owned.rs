use std::panic::catch_unwind;
use std::rc::Rc;
use std::thread;

use typed_tls::{declare_tls_key, get_tls, with};

declare_tls_key!(First: u32);
declare_tls_key!(Second: u32);

#[test]
fn keys_of_the_same_type_are_independent() {
    with::<First, _>(10, || {
        assert!(catch_unwind(get_tls::<Second>).is_err());

        with::<Second, _>(20, || {
            assert_eq!(get_tls::<First>(), 10);
            assert_eq!(get_tls::<Second>(), 20);
        });

        assert!(catch_unwind(get_tls::<Second>).is_err());
        assert_eq!(get_tls::<First>(), 10);
    });

    assert!(catch_unwind(get_tls::<First>).is_err());
}

#[test]
fn nested_installation_restores_the_previous_value_even_on_unwind() {
    let value = with::<First, _>(1, || {
        assert_eq!(with::<First, _>(2, get_tls::<First>), 2);
        assert_eq!(get_tls::<First>(), 1);

        let result = catch_unwind(|| {
            with::<First, _>(3, || {
                assert_eq!(get_tls::<First>(), 3);
                panic!("unwind context");
            });
        });

        assert!(result.is_err());
        get_tls::<First>()
    });

    assert_eq!(value, 1);
    assert!(catch_unwind(get_tls::<First>).is_err());
}

#[test]
fn each_thread_has_its_own_value() {
    with::<First, _>(1, || {
        thread::spawn(|| {
            assert!(catch_unwind(get_tls::<First>).is_err());
            assert_eq!(with::<First, _>(2, get_tls::<First>), 2);
            assert!(catch_unwind(get_tls::<First>).is_err());
        })
        .join()
        .unwrap();

        assert_eq!(get_tls::<First>(), 1);
    });
}

#[test]
fn dropping_the_installed_value_can_access_the_restored_slot() {
    struct Context(u32, Option<Rc<dyn Fn()>>);

    impl Clone for Context {
        fn clone(&self) -> Self {
            Self(self.0, None)
        }
    }

    impl Drop for Context {
        fn drop(&mut self) {
            if let Some(on_drop) = &self.1 {
                on_drop();
            }
        }
    }

    declare_tls_key!(Key: Context);

    with::<Key, _>(Context(1, None), || {
        let inner = Context(
            2,
            Some(Rc::new(|| {
                assert_eq!(get_tls::<Key>().0, 1);
                with::<Key, _>(Context(3, None), || assert_eq!(get_tls::<Key>().0, 3));
            })),
        );

        with::<Key, _>(inner, || assert_eq!(get_tls::<Key>().0, 2));
        assert_eq!(get_tls::<Key>().0, 1);
    });
}
