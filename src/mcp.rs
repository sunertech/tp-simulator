//! A conversa com uma IA, pelo MCP (Model Context Protocol): uma mensagem JSON-RPC por linha.
//!
//! O protocolo mudou em 2026-07-28: antes, a conversa começava com um `initialize`; desde então,
//! cada pedido traz a versão em `_meta`. Há programas nos dois jeitos, e este módulo atende ambos.
//! Não conhece a impressora nem a janela: as ferramentas estão em `ferramentas.rs`.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

/// A versão em que cada pedido traz a sua.
const ATUAL: &str = "2026-07-28";
/// As que começam com `initialize`, da mais nova à mais antiga.
const ANTIGAS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const VERSAO: &str = "io.modelcontextprotocol/protocolVersion";
const CAPACIDADES: &str = "io.modelcontextprotocol/clientCapabilities";

/// Por quanto tempo a IA pode guardar a lista de ferramentas, que só muda com o programa.
const VALIDADE_MS: u32 = 3_600_000;

const INSTRUCOES: &str = "Simulador de impressora térmica de rede (ESC/POS e ESC/Bema). A \
    impressora recebe na porta que a ferramenta `estado` informa, como uma de verdade: para testar \
    um sistema, imprima por ele nesse endereço e veja o resultado com `ver_cupom`. A janela abre \
    na primeira ferramenta usada e fecha com a conversa.";

/// Um pedaço da resposta de uma ferramenta.
#[derive(Debug, PartialEq)]
pub enum Conteudo {
    Texto(String),
    Png(Vec<u8>),
}

/// O erro é o que a IA lê para corrigir o pedido.
pub type Resposta = Result<Vec<Conteudo>, String>;

/// Código e mensagem do JSON-RPC, e os dados que alguns erros trazem.
type Erro = (i32, String, Option<Value>);

/// Atende até a entrada acabar. `usar` recebe o nome de uma ferramenta do catálogo e os argumentos.
pub fn atender(
    mut entrada: impl BufRead,
    mut saida: impl Write,
    catalogo: &Value,
    mut usar: impl FnMut(&str, &Value) -> Resposta,
) -> io::Result<()> {
    let mut linha = Vec::new();
    loop {
        linha.clear();
        if entrada.read_until(b'\n', &mut linha)? == 0 {
            return Ok(());
        }
        if linha.trim_ascii().is_empty() {
            continue;
        }
        let resposta = match serde_json::from_slice(&linha) {
            // Vários de uma vez, que só a versão 2025-03-26 permite.
            Ok(Value::Array(mensagens)) if !mensagens.is_empty() => {
                let respostas: Vec<Value> = mensagens
                    .iter()
                    .filter_map(|m| responder(m, catalogo, &mut usar))
                    .collect();
                (!respostas.is_empty()).then_some(Value::Array(respostas))
            }
            Ok(mensagem) => responder(&mensagem, catalogo, &mut usar),
            Err(erro) => Some(com_erro(
                &Value::Null,
                (-32700, format!("não é JSON: {erro}"), None),
            )),
        };
        if let Some(resposta) = resposta {
            // Numa escrita só, com a quebra de linha.
            saida.write_all(format!("{resposta}\n").as_bytes())?;
            saida.flush()?;
        }
    }
}

/// A resposta a um pedido. As notificações e o que não é pedido ficam sem.
fn responder(
    mensagem: &Value,
    catalogo: &Value,
    usar: &mut impl FnMut(&str, &Value) -> Resposta,
) -> Option<Value> {
    let Some(metodo) = mensagem.get("method").and_then(Value::as_str) else {
        // Uma resposta a algo que nunca é perguntado não pede outra.
        let resposta = mensagem.get("result").is_some() || mensagem.get("error").is_some();
        let erro = (-32600, "não é um pedido JSON-RPC".to_string(), None);
        return (!resposta).then(|| com_erro(&Value::Null, erro));
    };
    let id = mensagem.get("id")?;
    let parametros = &mensagem["params"];
    let atual = match versao_do_pedido(metodo, parametros) {
        Ok(atual) => atual,
        Err(erro) => return Some(com_erro(id, erro)),
    };
    let resultado = match metodo {
        "initialize" if !atual => Ok(apresentar(parametros)),
        "server/discover" if atual => Ok(json!({
            "supportedVersions": [ATUAL],
            "capabilities": { "tools": {} },
            "instructions": INSTRUCOES,
            "ttlMs": VALIDADE_MS,
            "cacheScope": "public",
            "_meta": { "io.modelcontextprotocol/serverInfo": quem_sou() },
        })),
        "ping" => Ok(json!({})),
        "tools/list" if atual => Ok(json!({
            "tools": catalogo,
            "ttlMs": VALIDADE_MS,
            "cacheScope": "public",
        })),
        "tools/list" => Ok(json!({ "tools": catalogo })),
        "tools/call" => chamar(parametros, catalogo, usar),
        _ => Err((-32601, format!("não há o método {metodo}"), None)),
    };
    Some(match resultado {
        Ok(mut resultado) => {
            if atual {
                resultado["resultType"] = "complete".into();
            }
            json!({ "jsonrpc": "2.0", "id": id, "result": resultado })
        }
        Err(erro) => com_erro(id, erro),
    })
}

/// Se o pedido é da versão atual, que traz a versão em `_meta`, ou de uma antiga, que não traz.
fn versao_do_pedido(metodo: &str, parametros: &Value) -> Result<bool, Erro> {
    let meta = &parametros["_meta"];
    match meta.get(VERSAO) {
        None if metodo == "server/discover" => {
            Err((-32602, format!("falta {VERSAO} em _meta"), None))
        }
        None => Ok(false),
        Some(versao) if versao != ATUAL => {
            let dados = json!({ "supported": [ATUAL], "requested": versao });
            let mensagem = "Unsupported protocol version".to_string();
            Err((-32022, mensagem, Some(dados)))
        }
        Some(_) if !meta[CAPACIDADES].is_object() => {
            Err((-32602, format!("falta {CAPACIDADES} em _meta"), None))
        }
        Some(_) => Ok(true),
    }
}

/// O começo da conversa nas versões antigas. A quem pede uma desconhecida, oferece a mais nova.
fn apresentar(parametros: &Value) -> Value {
    let pedida = parametros["protocolVersion"].as_str().unwrap_or_default();
    let versao = ANTIGAS.into_iter().find(|v| *v == pedida);
    json!({
        "protocolVersion": versao.unwrap_or(ANTIGAS[0]),
        "capabilities": { "tools": {} },
        "serverInfo": quem_sou(),
        "instructions": INSTRUCOES,
    })
}

fn quem_sou() -> Value {
    json!({
        "name": "tpsimulator",
        "title": "TPSimulator",
        "version": env!("CARGO_PKG_VERSION"),
    })
}

fn chamar(
    parametros: &Value,
    catalogo: &Value,
    usar: &mut impl FnMut(&str, &Value) -> Resposta,
) -> Result<Value, Erro> {
    let nome = parametros["name"].as_str().unwrap_or_default();
    let existe = |f: &Value| f["name"] == nome;
    if !catalogo.as_array().is_some_and(|c| c.iter().any(existe)) {
        return Err((-32602, format!("não há a ferramenta \"{nome}\""), None));
    }
    let resposta = usar(nome, &parametros["arguments"]);
    let falhou = resposta.is_err();
    let conteudo: Vec<Value> = resposta
        .unwrap_or_else(|erro| vec![Conteudo::Texto(erro)])
        .into_iter()
        .map(|conteudo| match conteudo {
            Conteudo::Texto(texto) => json!({ "type": "text", "text": texto }),
            Conteudo::Png(png) => {
                json!({ "type": "image", "data": base64(&png), "mimeType": "image/png" })
            }
        })
        .collect();
    Ok(json!({ "content": conteudo, "isError": falhou }))
}

fn com_erro(id: &Value, (codigo, mensagem, dados): Erro) -> Value {
    let mut erro = json!({ "code": codigo, "message": mensagem });
    if let Some(dados) = dados {
        erro["data"] = dados;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": erro })
}

/// Três bytes viram quatro letras. No fim, o que falta é completado com `=`.
fn base64(bytes: &[u8]) -> String {
    const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut texto = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for grupo in bytes.chunks(3) {
        let byte = |i: usize| u32::from(grupo.get(i).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            if i > grupo.len() {
                texto.push('=');
            } else {
                texto.push(LETRAS[(bits >> (18 - 6 * i) & 0x3F) as usize].into());
            }
        }
    }
    texto
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As respostas a estas linhas, com uma ferramenta `eco` que devolve os argumentos.
    fn conversar(linhas: &[Value]) -> Vec<Value> {
        let entrada: String = linhas.iter().map(|l| format!("{l}\n")).collect();
        conversar_com(entrada.as_bytes())
    }

    fn conversar_com(entrada: &[u8]) -> Vec<Value> {
        let catalogo = json!([{ "name": "eco" }]);
        let mut saida = Vec::new();
        atender(entrada, &mut saida, &catalogo, |nome, argumentos| {
            assert_eq!(nome, "eco");
            match argumentos["falhar"].as_bool() {
                Some(true) => Err("não deu".into()),
                _ => Ok(vec![
                    Conteudo::Texto(argumentos.to_string()),
                    Conteudo::Png(b"\x89PNG".to_vec()),
                ]),
            }
        })
        .unwrap();
        let saida = String::from_utf8(saida).unwrap();
        saida
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn pedido(id: u32, metodo: &str, parametros: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": id, "method": metodo, "params": parametros })
    }

    fn meta(versao: &str) -> Value {
        json!({ VERSAO: versao, CAPACIDADES: {} })
    }

    #[test]
    fn conversa_nas_versoes_antigas() {
        let respostas = conversar(&[
            pedido(
                1,
                "initialize",
                json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
            ),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            pedido(2, "tools/list", json!({})),
            pedido(
                3,
                "tools/call",
                json!({ "name": "eco", "arguments": { "a": "ç" } }),
            ),
        ]);
        assert_eq!(respostas.len(), 3, "a notificação fica sem resposta");
        let inicio = &respostas[0]["result"];
        assert_eq!(inicio["protocolVersion"], "2025-06-18");
        assert_eq!(inicio["serverInfo"]["name"], "tpsimulator");
        assert!(inicio["capabilities"]["tools"].is_object());
        assert_eq!(
            respostas[1]["result"],
            json!({ "tools": [{ "name": "eco" }] })
        );
        assert_eq!(
            respostas[2],
            json!({ "jsonrpc": "2.0", "id": 3, "result": {
                "content": [
                    { "type": "text", "text": "{\"a\":\"ç\"}" },
                    { "type": "image", "data": "iVBORw==", "mimeType": "image/png" },
                ],
                "isError": false,
            }})
        );
    }

    #[test]
    fn a_quem_pede_uma_versao_desconhecida_oferece_a_mais_nova_das_antigas() {
        for versao in ["2030-01-01", ATUAL, ""] {
            let inicio = pedido(1, "initialize", json!({ "protocolVersion": versao }));
            let resposta = &conversar(&[inicio])[0];
            assert_eq!(resposta["result"]["protocolVersion"], "2025-11-25");
        }
    }

    #[test]
    fn conversa_na_versao_atual_sem_apresentacao() {
        let meta = meta(ATUAL);
        let respostas = conversar(&[
            pedido(1, "server/discover", json!({ "_meta": meta })),
            pedido(2, "tools/list", json!({ "_meta": meta })),
            pedido(3, "tools/call", json!({ "_meta": meta, "name": "eco" })),
            pedido(4, "initialize", json!({ "_meta": meta })),
        ]);
        assert_eq!(respostas[0]["result"]["supportedVersions"], json!([ATUAL]));
        for resposta in &respostas[..3] {
            assert_eq!(resposta["result"]["resultType"], "complete");
        }
        for resposta in &respostas[..2] {
            assert!(resposta["result"]["ttlMs"].is_number());
            assert_eq!(resposta["result"]["cacheScope"], "public");
        }
        assert_eq!(respostas[3]["error"]["code"], -32601);
    }

    #[test]
    fn recusa_a_versao_que_nao_conhece_e_diz_quais_conhece() {
        let sem_capacidades = json!({ VERSAO: ATUAL });
        let respostas = conversar(&[
            pedido(1, "tools/list", json!({ "_meta": meta("2030-01-01") })),
            pedido(2, "tools/list", json!({ "_meta": sem_capacidades })),
            pedido(3, "server/discover", json!({})),
        ]);
        assert_eq!(respostas[0]["error"]["code"], -32022);
        assert_eq!(
            respostas[0]["error"]["data"],
            json!({ "supported": [ATUAL], "requested": "2030-01-01" })
        );
        assert_eq!(respostas[1]["error"]["code"], -32602);
        assert_eq!(respostas[2]["error"]["code"], -32602);
    }

    #[test]
    fn o_que_da_errado_nao_encerra_a_conversa() {
        let falhar = json!({ "name": "eco", "arguments": { "falhar": true } });
        let mut entrada = b"isto nao e json\n\xFF\n\n{}\n".to_vec();
        for linha in [
            json!({ "jsonrpc": "2.0", "id": 9, "result": {} }),
            pedido(1, "tools/call", json!({ "name": "outra" })),
            pedido(2, "resources/list", json!({})),
            pedido(3, "tools/call", falhar),
        ] {
            entrada.extend(format!("{linha}\r\n").bytes());
        }
        // A última linha, sem a quebra.
        entrada.extend(pedido(4, "ping", Value::Null).to_string().bytes());
        let respostas = conversar_com(&entrada);
        let codigos: Vec<_> = respostas
            .iter()
            .map(|r| r["error"]["code"].clone())
            .collect();
        assert_eq!(
            codigos,
            [
                json!(-32700),
                json!(-32700),
                json!(-32600),
                json!(-32602),
                json!(-32601),
                Value::Null,
                Value::Null
            ]
        );
        // A falha de uma ferramenta não é um erro do protocolo: a IA precisa ler o motivo.
        let falha = &respostas[5]["result"];
        assert_eq!(falha["isError"], true);
        assert_eq!(falha["content"][0]["text"], "não deu");
        assert_eq!(respostas[6]["result"], json!({}));
    }

    #[test]
    fn varios_pedidos_de_uma_vez() {
        let respostas = conversar(&[
            json!([pedido(1, "ping", json!({})), { "method": "notifications/x" }]),
            json!([{ "method": "notifications/x" }]),
        ]);
        assert_eq!(
            respostas,
            [json!([{ "jsonrpc": "2.0", "id": 1, "result": {} }])]
        );
    }

    #[test]
    fn base64_completa_o_fim() {
        for (bytes, texto) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(bytes.as_bytes()), texto);
        }
        assert_eq!(base64(&[0xFB, 0xFF, 0xFE]), "+//+");
    }
}
