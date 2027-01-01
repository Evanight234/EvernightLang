//! Local fixture only. Independent of the Python GIL and of Evernight's HTTP parser.
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{Arc, Barrier},
    thread,
    time::{Duration, Instant},
};
fn fetch(addr: SocketAddr, path: &str, expected: &[u8]) -> std::io::Result<bool> {
    let wait = Duration::from_secs(5);
    let mut s = TcpStream::connect_timeout(&addr, wait)?;
    s.set_read_timeout(Some(wait))?;
    s.set_write_timeout(Some(wait))?;
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes())?;
    let mut data = Vec::with_capacity(expected.len() + 1024);
    s.take(131072).read_to_end(&mut data)?;
    Ok(data.starts_with(b"HTTP/1.1 200 ")
        && data
            .windows(4)
            .position(|x| x == b"\r\n\r\n")
            .is_some_and(|at| &data[at + 4..] == expected))
}
fn main() {
    let port: u16 = std::env::args().nth(1).unwrap().parse().unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut failed = false;
    let steady = std::env::var("EVERNIGHT_QA_STEADY").as_deref() == Ok("1");
    let count = if steady { 8192 } else { 512 };
    for (path, data) in [
        (
            "/qa",
            format!("{{\"data\":\"{}\"}}", "x".repeat(1013)).into_bytes(),
        ),
        ("/fixture.txt", vec![b'x'; 65536]),
    ] {
        if steady && path != "/qa" {
            continue;
        }
        let data = Arc::new(data);
        assert!(fetch(addr, path, &data).unwrap());
        for clients in [1, 8, 32, 64] {
            if steady && clients < 32 {
                continue;
            }
            let barrier = Arc::new(Barrier::new(clients));
            let start = Instant::now();
            let threads: Vec<_> = (0..clients)
                .map(|_| {
                    let b = barrier.clone();
                    let d = data.clone();
                    thread::spawn(move || {
                        b.wait();
                        (0..count / clients)
                            .filter_map(|_| {
                                let now = Instant::now();
                                fetch(addr, path, &d)
                                    .unwrap_or(false)
                                    .then(|| now.elapsed().as_secs_f64() * 1000.)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            let mut ms: Vec<_> = threads
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect();
            ms.sort_by(f64::total_cmp);
            let p = |q: usize| {
                ms.get((ms.len() * q).div_ceil(100).saturating_sub(1))
                    .copied()
                    .unwrap_or(f64::INFINITY)
            };
            println!(
                "{path} clients={clients} ok={} errors={} p95={:.2} p99={:.2} rps={:.1}",
                ms.len(),
                count - ms.len(),
                p(95),
                p(99),
                ms.len() as f64 / start.elapsed().as_secs_f64()
            );
            failed |= ms.len() != count || (path == "/qa" && clients == 32 && p(95) >= 100.);
        }
    }
    if steady {
        std::process::exit(i32::from(failed));
    }
    // Mixed waves keep both workloads active, even if JSON finishes first.
    let json = format!("{{\"data\":\"{}\"}}", "x".repeat(1013)).into_bytes();
    let file = vec![b'x'; 65536];
    let barrier = Barrier::new(64);
    let mut times = [Vec::new(), Vec::new()];
    thread::scope(|scope| {
        let threads: Vec<_> = (0..64)
            .map(|i| {
                let (path, expected) = if i % 2 == 0 {
                    ("/qa", &json)
                } else {
                    ("/fixture.txt", &file)
                };
                let gate = &barrier;
                scope.spawn(move || {
                    let mut samples = Vec::with_capacity(16);
                    for _ in 0..16 {
                        gate.wait();
                        let now = Instant::now();
                        if fetch(addr, path, expected).unwrap_or(false) {
                            samples.push(now.elapsed().as_secs_f64() * 1000.);
                        }
                    }
                    samples
                })
            })
            .collect();
        for (i, t) in threads.into_iter().enumerate() {
            times[i % 2].extend(t.join().unwrap());
        }
    });
    for (path, mut ms) in ["/qa", "/fixture.txt"].into_iter().zip(times) {
        ms.sort_by(f64::total_cmp);
        let p = |q: usize| {
            ms.get((ms.len() * q).div_ceil(100).saturating_sub(1))
                .copied()
                .unwrap_or(f64::INFINITY)
        };
        println!(
            "mixed {path} clients=32+32 ok={} errors={} p95={:.2} p99={:.2}",
            ms.len(),
            512 - ms.len(),
            p(95),
            p(99)
        );
        failed |= ms.len() != 512;
    }
    if failed {
        std::process::exit(1)
    }
}
