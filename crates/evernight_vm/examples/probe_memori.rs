use evernight_core::{Lexer, Parser};
use evernight_vm::{Compiler, Value, Vm};
use std::time::{Duration, Instant};
fn main() {
    let mut vm = Vm::new();
    let mut c = Compiler::new();
    let s = r#"impor daftar
impor string
fungsi fakt(n) { jika n <= 1 { kembali 1 }
kembali n*fakt(n-1) }
variabel data = [ulang_teks("x",262144)]
tambah(data,data)
fungsi jalankan(faktor) {
    variabel xs = peta([1,2,3,4,5,6,7,8,9,10], fungsi(x){ kembali x*faktor })
    variabel ys = saring(xs,fungsi(x){kembali x%4==0})
    kembali lipat(ys,0,fungsi(a,x){kembali a+x})
}
kembali fakt(6)+jalankan(2)"#;
    c.compile_checked(
        &Parser::new(Lexer::new(s).scan_tokens().unwrap())
            .parse()
            .unwrap(),
    )
    .unwrap();
    let seconds = std::env::args()
        .nth(1)
        .map_or(120, |s| s.parse::<u64>().expect("detik"));
    let t = Instant::now();
    let mut n = 0;
    while t.elapsed().as_secs() < seconds {
        for _ in 0..100 {
            assert_eq!(
                vm.run_incremental(c.chunk.clone()).unwrap(),
                Value::Angka(780.0)
            );
            n += 1;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    println!("DONE {} {}", t.elapsed().as_secs(), n);
}
