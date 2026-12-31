use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::process::{Command, Stdio};

#[test]
fn stdio_utf16_dan_edit_berurutan() {
    let doc = json!({"uri":"file:///contoh.eve","version":2});
    let ops = [
        ("initialize", json!({})),
        (
            "textDocument/didOpen",
            json!({"textDocument":{"uri":doc["uri"],"version":1,"text":"variabel x = \"🌙\"\r\ncetak(x)"}}),
        ),
        (
            "textDocument/hover",
            json!({"textDocument":doc,"position":{"line":0,"character":15}}),
        ),
        (
            "textDocument/didChange",
            json!({"textDocument":doc,"contentChanges":[
 {"range":{"start":{"line":0,"character":14},"end":{"line":0,"character":16}},"text":"é"},
 {"range":{"start":{"line":1,"character":7},"end":{"line":1,"character":8}},"text":""}]}),
        ),
        (
            "textDocument/didChange",
            json!({"textDocument":{"uri":doc["uri"],"version":3},"contentChanges":[{"range":{"start":{"line":1,"character":7},"end":{"line":1,"character":7}},"text":")"}]}),
        ),
        ("textDocument/didClose", json!({"textDocument":doc})),
        ("shutdown", Value::Null),
        ("exit", Value::Null),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_evernight-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (i, (method, params)) in ops.iter().enumerate() {
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if matches!(i, 0 | 2 | 6) {
            msg["id"] = json!(i);
        }
        let body = msg.to_string();
        write!(input, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let mut r = &out.stdout[..];
    let mut msgs = Vec::new();
    while !r.is_empty() {
        let mut header = String::new();
        r.read_line(&mut header).unwrap();
        let n = header
            .trim()
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let mut body = vec![0; n];
        r.read_exact(&mut [0; 2]).unwrap();
        r.read_exact(&mut body).unwrap();
        msgs.push(serde_json::from_slice::<Value>(&body).unwrap());
    }
    assert_eq!(msgs.len(), 7);
    assert_eq!(
        msgs[0]["result"]["capabilities"]["textDocumentSync"]["change"],
        2
    );
    assert_eq!(msgs[2]["id"], 2);
    assert_eq!(msgs[3]["params"]["diagnostics"][0]["severity"], 1);
    for i in [1, 4, 5] {
        assert_eq!(msgs[i]["params"]["diagnostics"], json!([]));
    }
    assert_eq!(msgs[6], json!({"jsonrpc":"2.0","id":6,"result":null}));
}
