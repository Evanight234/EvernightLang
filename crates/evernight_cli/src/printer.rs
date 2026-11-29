use evernight_core::errors::{ErrorLevel, EvernightError};
use evernight_vm::{Chunk, OpCode, Value};

pub fn format_error(err: &EvernightError, source: Option<&str>, use_color: bool) -> String {
    let (level_str, level_color) = match err.level {
        ErrorLevel::Bahaya => ("BAHAYA", "\x1b[1;31m"),
        ErrorLevel::Peringatan => ("PERINGATAN", "\x1b[1;33m"),
    };

    let reset = if use_color { "\x1b[0m" } else { "" };
    let bold = if use_color { "\x1b[1m" } else { "" };
    let cyan = if use_color { "\x1b[36m" } else { "" };
    let color = if use_color { level_color } else { "" };

    let mut out = String::new();
    out.push_str(&format!(
        "{}{} [{}] Baris {} (Kolom {}) - {}{}\n",
        color, level_str, err.code, err.line, err.column, err.message, reset
    ));

    if let Some(src) = source {
        if err.line > 0 {
            let lines: Vec<&str> = src.lines().collect();
            if err.line <= lines.len() {
                let line_str = lines[err.line - 1];
                let line_num_prefix = format!("{:4} | ", err.line);
                out.push_str(&format!(
                    "{}{}{}{}\n",
                    cyan, line_num_prefix, reset, line_str
                ));

                let pad = if err.column > 0 { err.column - 1 } else { 0 };
                let spaces = " ".repeat(line_num_prefix.len() + pad);
                out.push_str(&format!("{}{}{}^{}\n", spaces, color, bold, reset));
            }
        }
    }

    out
}

pub fn disassemble_chunk(chunk: &Chunk, name: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!("=== BYTECODE DISASSEMBLY ({}) ===\n", name));
    out.push_str(&format!("Konstanta ({}):\n", chunk.constants.len()));
    for (i, c) in chunk.constants.iter().enumerate() {
        out.push_str(&format!("  [{:04}] {}\n", i, c));
    }
    out.push_str("Instruksi:\n");

    let mut offset = 0;
    while offset < chunk.code.len() {
        let line = chunk.lines[offset];
        let op_byte = chunk.code[offset];
        let line_info = if offset > 0 && chunk.lines[offset - 1] == line {
            "   |".to_string()
        } else {
            format!("{:4}", line)
        };

        if let Some(opcode) = OpCode::from_u8(op_byte) {
            let (op_name, size) = match opcode {
                OpCode::Konstanta
                | OpCode::AmbilLokal
                | OpCode::SimpanLokal
                | OpCode::AmbilGlobal
                | OpCode::SimpanGlobal
                | OpCode::AmbilGlobalNama
                | OpCode::SimpanGlobalNama
                | OpCode::DeklarasiKonstantaGlobal
                | OpCode::AmbilUpvalue
                | OpCode::SimpanUpvalue
                | OpCode::BuatClosure
                | OpCode::BuatDaftar
                | OpCode::BuatKamus
                | OpCode::GabungTeks
                | OpCode::CekDaftarMinimal
                | OpCode::KamusSisa
                | OpCode::Llempar
                | OpCode::Pastikan => {
                    let operand = if offset + 2 < chunk.code.len() {
                        u16::from_be_bytes([chunk.code[offset + 1], chunk.code[offset + 2]])
                    } else {
                        0
                    };
                    (format!("{:?} {}", opcode, operand), 3)
                }
                OpCode::Lompat
                | OpCode::LompatJikaSalah
                | OpCode::LompatJikaBenar
                | OpCode::LompatJikaBukanKosong
                | OpCode::LompatJikaKosong
                | OpCode::Loop
                | OpCode::BuatHandler => {
                    let operand = if offset + 2 < chunk.code.len() {
                        i16::from_be_bytes([chunk.code[offset + 1], chunk.code[offset + 2]])
                    } else {
                        0
                    };
                    (format!("{:?} {}", opcode, operand), 3)
                }
                OpCode::PanggilBuiltin => {
                    let id = chunk.code.get(offset + 1).copied().unwrap_or(0);
                    let args = chunk.code.get(offset + 2).copied().unwrap_or(0);
                    (format!("{:?} id:{} args:{}", opcode, id, args), 3)
                }
                OpCode::Panggil | OpCode::Cetak | OpCode::Baca | OpCode::BacaAngka => {
                    let arg = chunk.code.get(offset + 1).copied().unwrap_or(0);
                    (format!("{:?} {}", opcode, arg), 2)
                }
                _ => (format!("{:?}", opcode), 1),
            };

            out.push_str(&format!("{:04} {} {}\n", offset, line_info, op_name));
            offset += size;
        } else {
            out.push_str(&format!(
                "{:04} {} UNKNOWN (0x{:02X})\n",
                offset, line_info, op_byte
            ));
            offset += 1;
        }
    }

    for c in &chunk.constants {
        match c {
            Value::Proto(proto) => {
                out.push('\n');
                out.push_str(&disassemble_chunk(
                    &proto.chunk,
                    &format!("proto {}", proto.name),
                ));
            }
            Value::Fungsi(closure) => {
                out.push('\n');
                out.push_str(&disassemble_chunk(
                    &closure.proto.chunk,
                    &format!("fungsi {}", closure.proto.name),
                ));
            }
            _ => {}
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use evernight_core::errors::EvernightError;
    use evernight_vm::FunctionProto;
    use std::rc::Rc;

    #[test]
    fn test_format_error_no_color() {
        let err = EvernightError::bahaya("DIV0", 2, 5, "Pembagian dengan nol!");
        let src = "variabel a = 1\nvariabel b = a / 0\ncetak(b)";
        let res = format_error(&err, Some(src), false);
        assert!(res.contains("BAHAYA [DIV0] Baris 2 (Kolom 5) - Pembagian dengan nol!"));
        assert!(res.contains("   2 | variabel b = a / 0"));
        assert!(res.contains("^"));
        assert!(!res.contains("\x1b["));
    }

    #[test]
    fn test_format_error_with_color() {
        let err = EvernightError::peringatan("WKVAR", 1, 1, "Variabel tidak digunakan");
        let res = format_error(&err, None, true);
        assert!(res.contains("\x1b[1;33m"));
        assert!(res.contains("PERINGATAN"));
    }

    #[test]
    fn test_disassemble_chunk() {
        let mut chunk = Chunk::new();
        let idx = chunk.add_constant(Value::Angka(42.0));
        chunk.write(OpCode::Konstanta as u8, 1);
        chunk.write_u16(idx, 1);
        chunk.write(OpCode::Kembali as u8, 1);

        let dis = disassemble_chunk(&chunk, "test");
        assert!(dis.contains("Konstanta (1):"));
        assert!(dis.contains("42"));
        assert!(dis.contains("Konstanta 0"));
        assert!(dis.contains("Kembali"));
    }

    #[test]
    fn test_disassemble_v2_dan_impor_1_byte() {
        let mut chunk = Chunk::new();
        let name_idx = chunk.add_constant(Value::Teks("k".to_string()));
        chunk.write(OpCode::ImporModul as u8, 1);
        chunk.write(OpCode::AmbilIris as u8, 1);
        chunk.write(OpCode::DeklarasiKonstantaGlobal as u8, 2);
        chunk.write_u16(name_idx, 2);
        chunk.write(OpCode::AmbilUpvalue as u8, 2);
        chunk.write_u16(1, 2);
        chunk.write(OpCode::SimpanUpvalue as u8, 2);
        chunk.write_u16(2, 2);
        chunk.write(OpCode::TutupUpvalue as u8, 2);
        chunk.write(OpCode::Cetak as u8, 3);
        chunk.write(1, 3);
        chunk.write(OpCode::Henti as u8, 3);

        let dis = disassemble_chunk(&chunk, "v2");
        assert!(dis.contains("0000    1 ImporModul\n"), "Actual:\n{}", dis);
        assert!(dis.contains("0001    | AmbilIris\n"), "Actual:\n{}", dis);
        assert!(
            dis.contains("0002    2 DeklarasiKonstantaGlobal 0\n"),
            "Actual:\n{}",
            dis
        );
        assert!(
            dis.contains("0005    | AmbilUpvalue 1\n"),
            "Actual:\n{}",
            dis
        );
        assert!(
            dis.contains("0008    | SimpanUpvalue 2\n"),
            "Actual:\n{}",
            dis
        );
        assert!(dis.contains("0011    | TutupUpvalue\n"), "Actual:\n{}", dis);
        assert!(dis.contains("0012    3 Cetak 1\n"), "Actual:\n{}", dis);
        assert!(dis.contains("0014    | Henti\n"), "Actual:\n{}", dis);
    }

    #[test]
    fn test_disassemble_rekursif_proto() {
        let mut inner = Chunk::new();
        inner.write(OpCode::AmbilUpvalue as u8, 5);
        inner.write_u16(0, 5);
        inner.write(OpCode::Kembali as u8, 5);

        let proto = Rc::new(FunctionProto {
            name: "anak".to_string(),
            arity: 0,
            min_arity: 0,
            is_variadic: false,
            default_offsets: vec![0],
            chunk: Rc::new(inner),
            upvalue_descs: vec![],
        });

        let mut outer = Chunk::new();
        let proto_idx = outer.add_constant(Value::Proto(proto));
        outer.write(OpCode::BuatClosure as u8, 1);
        outer.write_u16(proto_idx, 1);
        outer.write(OpCode::Henti as u8, 1);

        let dis = disassemble_chunk(&outer, "utama");
        assert!(dis.contains("BuatClosure 0"), "Actual:\n{}", dis);
        assert!(
            dis.contains("=== BYTECODE DISASSEMBLY (proto anak) ==="),
            "Actual:\n{}",
            dis
        );
        assert!(dis.contains("AmbilUpvalue 0"), "Actual:\n{}", dis);
    }

    #[test]
    fn test_disassemble_bytecode_v3_opcodes() {
        let mut chunk = Chunk::new();
        chunk.write(OpCode::GabungTeks as u8, 1);
        chunk.write_u16(3, 1);
        chunk.write(OpCode::LompatJikaKosong as u8, 2);
        chunk.write_i16(5, 2);
        chunk.write(OpCode::LompatJikaBukanKosong as u8, 3);
        chunk.write_i16(-3, 3);
        chunk.write(OpCode::PanggilSebar as u8, 4);
        chunk.write(OpCode::AmbilIndeksAtauKosong as u8, 5);
        chunk.write(OpCode::CekDaftarMinimal as u8, 6);
        chunk.write_u16(2, 6);
        chunk.write(OpCode::SebarDaftar as u8, 7);
        chunk.write(OpCode::KamusSisa as u8, 8);
        chunk.write_u16(1, 8);
        chunk.write(OpCode::SebarKamus as u8, 9);
        chunk.write(OpCode::KeTeks as u8, 10);
        chunk.write(OpCode::Henti as u8, 11);

        let dis = disassemble_chunk(&chunk, "v3_uji");
        for expected in [
            "GabungTeks 3",
            "LompatJikaKosong 5",
            "LompatJikaBukanKosong -3",
            "PanggilSebar",
            "AmbilIndeksAtauKosong",
            "CekDaftarMinimal 2",
            "SebarDaftar",
            "KamusSisa 1",
            "SebarKamus",
            "KeTeks",
            "Henti",
        ] {
            assert!(dis.contains(expected), "Hilang '{}':\n{}", expected, dis);
        }
    }
}
