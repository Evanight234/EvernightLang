# Mini-batch Matra

Pelatih memakai ulang buffer data dan bentuk X dan Y selama satu panggilan
`latih`. Hanya baris aktif yang disalin, mengikuti pengacakan seed 42.
Ukuran 0 atau melebihi jumlah sampel berarti satu batch penuh.
Rugi per putaran tetap rata-rata antar-batch, termasuk batch terakhir.
Dimensi kosong atau jumlah sampel yang tidak cocok menghasilkan galat.

Uji unit membandingkan 7.700 nilai secara bit per bit dengan indeks lama
(100 putaran, 11 baris, 7 fitur, batch 4/4/3), sekaligus memeriksa alamat
buffer data, kapasitas dan alamat bentuk tetap sama. Ini mengukur pemakaian
ulang buffer input, bukan jumlah alokasi seluruh model atau RSS proses.

```sh
cargo test --locked --offline -j1 -p evernight_vm --lib isi_batch
cargo test --locked --offline -j1 -p evernight_vm --test test_matra_batch --test test_matra_syaraf
```
