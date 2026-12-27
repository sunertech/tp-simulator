//! O executável de verdade, pela entrada e pela saída padrão, como o programa da IA o usa. A janela
//! só abre na primeira ferramenta, então isto também roda no CI, onde não há tela.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

#[test]
fn conversa_sem_abrir_a_janela_e_termina_com_a_entrada() {
    let mut simulador = Command::new(env!("CARGO_BIN_EXE_tpsimulator"))
        .args(["--mcp", "--listen", "127.0.0.1:0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let pedidos = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "teste", "version": "1" },
        }}),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
            "name": "nao_existe",
        }}),
    ];
    let mut entrada = simulador.stdin.take().unwrap();
    for pedido in pedidos {
        writeln!(entrada, "{pedido}").unwrap();
    }
    drop(entrada);

    let saida = simulador.wait_with_output().unwrap();
    assert!(saida.status.success());
    // Só a conversa sai ali: qualquer outra linha a estragaria.
    let respostas: Vec<Value> = String::from_utf8(saida.stdout)
        .unwrap()
        .lines()
        .map(|linha| serde_json::from_str(linha).unwrap())
        .collect();
    assert_eq!(respostas.len(), 3);
    assert_eq!(respostas[0]["result"]["protocolVersion"], "2025-11-25");
    let ferramentas = respostas[1]["result"]["tools"].as_array().unwrap();
    assert!(ferramentas.iter().any(|f| f["name"] == "ver_cupom"));
    assert_eq!(respostas[2]["error"]["code"], -32602);
}
