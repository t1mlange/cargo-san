fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("use-after-free") => {
            let boxed = Box::new(42_u64);
            let ptr: *const u64 = &*boxed;
            drop(boxed);
            println!("{}", unsafe { std::ptr::read_volatile(ptr) });
        }
        Some("stack-overflow") => {
            let array = [1_u8; 4];
            let index = std::hint::black_box(4);
            println!("{}", unsafe { *array.as_ptr().add(index) });
        }
        Some("leak") => {
            // Leak many, as a stale pointer on the stack can hide a single one.
            for i in 0..100_u64 {
                std::mem::forget(std::hint::black_box(Box::new(i)));
            }
        }
        Some("data-race") => {
            static mut COUNTER: u64 = 0;
            let count = || {
                for _ in 0..1000 {
                    unsafe { COUNTER += 1 };
                }
            };
            let thread = std::thread::spawn(count);
            count();
            thread.join().unwrap();
        }
        Some("config") => println!("from_config: {}", uaf::FROM_CONFIG),
        _ => println!("args: {args:?}"),
    }
}

#[test]
fn heap_overflow() {
    let v = vec![1_u8; 3];
    let index = std::hint::black_box(3);
    assert_eq!(unsafe { *v.as_ptr().add(index) }, 0);
}
