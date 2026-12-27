//! A Rust program with its own std, on the C library of the prototype.
use std::sync::{Arc, Condvar, Mutex, mpsc};
fn main() {
    let pair = Arc::new((Mutex::new(0), Condvar::new()));
    let (tx, rx) = mpsc::channel();
    let all: Vec<_> = (0..4)
        .map(|i| {
            let (pair, tx) = (pair.clone(), tx.clone());
            std::thread::spawn(move || {
                *pair.0.lock().unwrap() += i;
                pair.1.notify_all();
                tx.send(i).unwrap();
            })
        })
        .collect();
    let mut sum = pair.0.lock().unwrap();
    while *sum < 6 {
        sum = pair.1.wait(sum).unwrap();
    }
    drop(sum);
    all.into_iter().for_each(|t| t.join().unwrap());
    println!("sum {}", rx.iter().take(4).sum::<i32>());
}
