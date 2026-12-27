//! O que uma IA pode fazer com a impressora: imprimir, ver o papel e apertar os botões.
//!
//! Roda fora da thread da janela, a quem pede cada coisa e de quem espera a resposta.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rune::{FramePixels, Tx};
use serde_json::{Value, json};

use crate::controles;
use crate::mcp::{Conteudo, Resposta};
use crate::modelo::{self, Conjunto, MODELOS, Protocolo};
use crate::pagina::{self, PC858, Pagina};
use crate::papel::Cupom;
use crate::view;
use crate::{Fase, State};

/// Quanto espera o papel parar. Há programas de IA que desistem de uma ferramenta em 60 segundos.
const ESPERA: Duration = Duration::from_secs(30);
/// Quanto a janela pode demorar para responder.
const SEM_RESPOSTA: Duration = Duration::from_secs(10);
/// Uma janela minimizada pode não ser desenhada nunca.
const ESPERA_PELO_PRINT: Duration = Duration::from_secs(5);

/// De quanto em quanto tempo confere se o papel parou.
const CONFERIR_A_CADA: Duration = Duration::from_millis(50);
/// Por quanto tempo o papel precisa ficar parado: o cupom pode vir em vários pacotes.
const PARADO: Duration = Duration::from_millis(150);
/// O mesmo, com um programa ainda conectado, que pode ter mais a enviar.
const PARADO_EM_CONEXAO: Duration = Duration::from_secs(1);

/// Uns 50 m de texto.
const MAXIMO_DE_BYTES: usize = 4 * 1024 * 1024;

/// Uma imagem maior que isso a IA recebe encolhida, com as letras ilegíveis.
const LINHAS_POR_IMAGEM: usize = 1_500;
/// Mais de 1 m de papel.
const MAXIMO_DE_IMAGENS: usize = 6;
/// Num arquivo cabe mais: 5 m de papel, 100 MB de memória enquanto grava.
const MAXIMO_DE_LINHAS: usize = 40_000;

/// Roda na thread da janela. Devolve se mudou algo que aparece nela.
type Tarefa = Box<dyn FnOnce(&mut State, &mut Tx) -> bool + Send>;

pub struct Ferramentas {
    janela: Box<dyn Fn(Tarefa)>,
    espera: Duration,
}

/// As ferramentas, no formato do MCP.
pub fn catalogo() -> Value {
    let ferramenta = |nome: &str, titulo: &str, descricao: &str, propriedades: Value| {
        json!({
            "name": nome,
            "title": titulo,
            "description": descricao,
            "inputSchema": {
                "type": "object",
                "properties": propriedades,
                "additionalProperties": false,
            },
        })
    };
    let com_obrigatorio = |mut ferramenta: Value, nome: &str| {
        ferramenta["inputSchema"]["required"] = json!([nome]);
        ferramenta
    };
    let salvar_em = json!({
        "type": "string",
        "description": "Grava também um PNG neste caminho, absoluto e terminado em .png. Não \
            substitui um arquivo que já existe.",
    });
    let modelos: Vec<&str> = MODELOS.iter().map(|m| m.nome).collect();
    let mut estado = ferramenta(
        "estado",
        "Estado da impressora",
        "Diz o modelo, o conjunto de comandos em uso, se está ligada e em que endereço recebe, se \
         está imprimindo, quantos cupons há no papel, que gavetas de dinheiro estão abertas e \
         quantas vezes bipou.",
        json!({}),
    );
    estado["annotations"] = json!({ "readOnlyHint": true });
    json!([
        estado,
        ferramenta(
            "imprimir",
            "Imprimir",
            "Imprime e espera o papel sair. Informe só um: texto, hex ou arquivo. Para testar um \
             sistema de verdade, imprima por ele no endereço que o estado informa. A impressora \
             não corta sozinha: use a ferramenta cortar ou envie o comando de corte.",
            json!({
                "texto": {
                    "type": "string",
                    "description": "Texto com acentos. Pode ter comandos da impressora, como \
                        \\u001bE\\u0001 para o negrito. A configuração da impressora volta à \
                        inicial antes e depois.",
                },
                "hex": {
                    "type": "string",
                    "description": "Os bytes exatos, em hexadecimal, com ou sem espaços.",
                },
                "arquivo": {
                    "type": "string",
                    "description": "Caminho absoluto de um arquivo com os bytes exatos.",
                },
            }),
        ),
        ferramenta(
            "ver_cupom",
            "Ver o cupom",
            "Espera o papel parar e mostra o último cupom impresso inteiro, um ponto da impressora \
             por pixel, mesmo que não caiba na janela. Um cupom comprido vem em várias imagens, de \
             cima para baixo.",
            json!({
                "anteriores": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "Quantos cupons voltar: 0 é o último, 1 é o de antes dele.",
                },
                "salvar_em": salvar_em,
            }),
        ),
        ferramenta(
            "tirar_print",
            "Tirar print da janela",
            "Espera o papel parar e mostra a janela do simulador como está na tela, com as gavetas \
             abertas e os avisos. Para conferir o que foi impresso, prefira ver_cupom.",
            json!({ "salvar_em": salvar_em }),
        ),
        ferramenta(
            "avancar",
            "Avançar o papel",
            "Aperta o botão Avançar.",
            json!({
                "linhas": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 100,
                    "description": "Quantas linhas. Sem informar, uma.",
                },
            }),
        ),
        ferramenta(
            "cortar",
            "Cortar o papel",
            "Avança até a guilhotina e corta. Nos modelos sem guilhotina, destaca o papel.",
            json!({}),
        ),
        ferramenta(
            "ligar",
            "Ligar",
            "Liga a impressora e abre a porta de rede.",
            json!({}),
        ),
        ferramenta(
            "desligar",
            "Desligar",
            "Desliga a impressora: as conexões passam a ser recusadas, e o que faltava imprimir se \
             perde. O papel impresso fica.",
            json!({}),
        ),
        com_obrigatorio(
            ferramenta(
                "trocar_modelo",
                "Trocar o modelo",
                "Troca a impressora simulada. O que faltava imprimir se perde, e o papel impresso \
                 fica.",
                json!({
                    "modelo": {
                        "type": "string",
                        "description": format!("Um destes: {}.", modelos.join(", ")),
                    },
                }),
            ),
            "modelo"
        ),
        com_obrigatorio(
            ferramenta(
                "fechar_gaveta",
                "Fechar a gaveta",
                "Fecha uma gaveta de dinheiro que o programa abriu.",
                json!({ "gaveta": { "type": "integer", "minimum": 1, "maximum": 2 } }),
            ),
            "gaveta"
        ),
    ])
}

/// O que a IA mandou imprimir.
#[derive(Debug, PartialEq)]
enum Impressao {
    Texto(String),
    Bytes(Vec<u8>),
}

impl Ferramentas {
    /// `janela` entrega a tarefa à thread da janela.
    pub fn novas(janela: impl Fn(Tarefa) + 'static) -> Self {
        Ferramentas {
            janela: Box::new(janela),
            espera: ESPERA,
        }
    }

    pub fn usar(&self, nome: &str, argumentos: &Value) -> Resposta {
        match nome {
            "estado" => self.estado(),
            "imprimir" => self.imprimir(o_que_imprimir(argumentos)?),
            "ver_cupom" => {
                let anteriores = inteiro(argumentos, "anteriores", 0, usize::MAX, 0)?;
                self.ver_cupom(anteriores, arquivo_novo(argumentos)?)
            }
            "tirar_print" => self.tirar_print(arquivo_novo(argumentos)?),
            "avancar" => {
                let linhas = inteiro(argumentos, "linhas", 1, 100, 1)?;
                self.mudar(move |s, tx| {
                    ligada(s)?;
                    (0..linhas).for_each(|_| controles::avancar_linha(s, tx));
                    Ok(())
                })?;
                self.esperar_o_papel()?;
                self.estado()
            }
            "cortar" => {
                self.mudar(|s, tx| {
                    ligada(s)?;
                    controles::cortar_papel(s, tx);
                    Ok(())
                })?;
                self.esperar_o_papel()?;
                self.estado()
            }
            "ligar" => {
                self.mudar(|s, _| {
                    // Ligada, a porta já está em uso por ela mesma.
                    if s.servidor.is_none() {
                        s.ligar();
                    }
                    ligada(s)
                })?;
                self.estado()
            }
            "desligar" => {
                self.mudar(|s, _| {
                    s.desligar();
                    Ok(())
                })?;
                self.estado()
            }
            "trocar_modelo" => {
                let modelo = modelo::procurar(texto(argumentos, "modelo")?.unwrap_or_default())?;
                self.mudar(|s, _| {
                    s.trocar_modelo(modelo);
                    Ok(())
                })?;
                self.estado()
            }
            "fechar_gaveta" => {
                // Sem informar, o zero, que não serve.
                let gaveta = inteiro(argumentos, "gaveta", 1, 2, 0)?;
                if gaveta == 0 {
                    return Err("Falta \"gaveta\": 1 ou 2.".into());
                }
                self.mudar(move |s, _| {
                    s.gavetas[gaveta - 1] = false;
                    Ok(())
                })?;
                self.estado()
            }
            _ => Err(format!("Não há a ferramenta \"{nome}\".")),
        }
    }

    fn estado(&self) -> Resposta {
        let estado = self.consultar(estado)?;
        Ok(vec![Conteudo::Texto(format!("{estado:#}"))])
    }

    fn imprimir(&self, impressao: Impressao) -> Resposta {
        self.mudar(move |s, _| {
            ligada(s)?;
            if matches!(&s.trabalho, Some(t) if t.fase == Fase::Imprimindo) {
                return Err("O que você imprimiu antes ainda está saindo.".to_string());
            }
            s.imprimir(match impressao {
                Impressao::Texto(texto) => em_bytes(&texto, s.impressora.conjunto()),
                Impressao::Bytes(bytes) => bytes,
            });
            Ok(())
        })?;
        let limite = Instant::now() + self.espera;
        let fase = loop {
            let fase = self.consultar(|s| s.trabalho.as_ref().map(|t| t.fase.clone()))?;
            match fase {
                Some(Fase::Esperando | Fase::Imprimindo) if Instant::now() < limite => {
                    thread::sleep(CONFERIR_A_CADA);
                }
                _ => break fase,
            }
        };
        let mut situacao = self.consultar(estado)?;
        match fase {
            None => {
                return Err(
                    "Não terminou de imprimir: a impressora foi desligada ou trocada \
                            enquanto o papel saía."
                        .into(),
                );
            }
            Some(Fase::Esperando) => {
                self.mudar(|s, _| {
                    s.trabalho = None;
                    Ok(())
                })?;
                return Err(
                    "Nada foi impresso: outro programa está com a conexão da impressora aberta, e \
                     ela atende um por vez."
                        .into(),
                );
            }
            Some(Fase::Imprimindo) => {}
            Some(Fase::Pronto(respostas)) => {
                if !respostas.is_empty() {
                    let hex: Vec<_> = respostas.iter().map(|b| format!("{b:02X}")).collect();
                    situacao["respostas_da_impressora"] = hex.join(" ").into();
                }
            }
        }
        Ok(vec![Conteudo::Texto(format!("{situacao:#}"))])
    }

    fn ver_cupom(&self, anteriores: usize, arquivo: Option<&Path>) -> Resposta {
        let parou = self.esperar_o_papel()?;
        let (cupom, cupons) = self.consultar(move |s| {
            let papel = s.impressora.papel();
            (papel.cupom(anteriores), papel.cupons())
        })?;
        let Some(cupom) = cupom else {
            return Err(match cupons {
                0 => "Nada foi impresso ainda.".to_string(),
                _ => format!("Só há {cupons} cupons no papel."),
            });
        };
        let bytes_por_linha = cupom.largura / 8;
        let altura = cupom.linhas.len() / bytes_por_linha;
        let mut nota = format!(
            "Cupom com {} mm de papel, {} x {altura} pontos.",
            altura / 8,
            cupom.largura
        );
        if !parou {
            nota += " O papel ainda está saindo: falta uma parte.";
        }
        if let Some(arquivo) = arquivo {
            if altura > MAXIMO_DE_LINHAS {
                return Err(format!("{nota} É comprido demais para um arquivo."));
            }
            gravar(arquivo, &em_png(cupom.largura, &cupom.linhas)?)?;
            nota += &format!(" Gravado em {}.", arquivo.display());
        }
        let partes = dividir(&cupom);
        if partes.len() > MAXIMO_DE_IMAGENS {
            nota += &format!(
                " As imagens mostram só o começo: {MAXIMO_DE_IMAGENS} de {} partes.",
                partes.len()
            );
        }
        let mut conteudo = vec![Conteudo::Texto(nota)];
        for parte in partes.into_iter().take(MAXIMO_DE_IMAGENS) {
            conteudo.push(Conteudo::Png(em_png(cupom.largura, parte)?));
        }
        Ok(conteudo)
    }

    fn tirar_print(&self, arquivo: Option<&Path>) -> Resposta {
        self.esperar_o_papel()?;
        let (envio, resposta) = mpsc::channel();
        (self.janela)(Box::new(move |_, tx| {
            tx.capture_frame(move |_: &mut State, pontos, _| {
                envio.send(pontos).ok();
            });
            true
        }));
        let pontos = resposta.recv_timeout(ESPERA_PELO_PRINT).map_err(|_| {
            "A janela não está sendo desenhada: pode estar minimizada ou coberta. Use ver_cupom, \
             que não depende dela."
        })?;
        let pontos = pontos.map_err(|erro| format!("Não foi possível tirar o print: {erro}"))?;
        let png = pontos.to_png().ok_or("A janela está vazia.")?;
        let mut nota = format!("Janela com {} x {} pixels.", pontos.width, pontos.height);
        if let Some(arquivo) = arquivo {
            gravar(arquivo, &png)?;
            nota += &format!(" Gravado em {}.", arquivo.display());
        }
        Ok(vec![Conteudo::Texto(nota), Conteudo::Png(png)])
    }

    /// Espera a impressora terminar o que tem. Devolve se ela parou a tempo.
    fn esperar_o_papel(&self) -> Result<bool, String> {
        let limite = Instant::now() + self.espera;
        let mut parada_desde = None;
        loop {
            let (ocupada, em_conexao) = self.consultar(|s| (imprimindo(s), s.em_conexao))?;
            let agora = Instant::now();
            let desde = *parada_desde.get_or_insert(agora);
            let basta = if em_conexao {
                PARADO_EM_CONEXAO
            } else {
                PARADO
            };
            if ocupada {
                parada_desde = None;
            } else if agora - desde >= basta {
                return Ok(true);
            }
            if agora >= limite {
                return Ok(false);
            }
            thread::sleep(CONFERIR_A_CADA);
        }
    }

    fn mudar(
        &self,
        f: impl FnOnce(&mut State, &mut Tx) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        self.pedir(move |s, tx| {
            // Sem isto, o papel só andaria quando algo mais acordasse a janela.
            tx.wake_after(Duration::ZERO);
            (f(s, tx), true)
        })?
    }

    fn consultar<R: Send + 'static>(
        &self,
        f: impl FnOnce(&State) -> R + Send + 'static,
    ) -> Result<R, String> {
        self.pedir(move |s, _| (f(s), false))
    }

    fn pedir<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut State, &mut Tx) -> (R, bool) + Send + 'static,
    ) -> Result<R, String> {
        let (envio, resposta) = mpsc::channel();
        (self.janela)(Box::new(move |s, tx| {
            let (resultado, mudou) = f(s, tx);
            envio.send(resultado).ok();
            mudou
        }));
        resposta
            .recv_timeout(SEM_RESPOSTA)
            .map_err(|_| "A janela do simulador não respondeu.".to_string())
    }
}

fn estado(s: &State) -> Value {
    let endereco = s.servidor.as_ref().map(|s| s.endereco().to_string());
    let gavetas: Vec<usize> = (1..=2).filter(|n| s.gavetas[n - 1]).collect();
    let mut estado = json!({
        "modelo": s.impressora.modelo().nome,
        "comandos": match s.impressora.conjunto().protocolo {
            Protocolo::EscPos => "ESC/POS",
            Protocolo::EscBema => "ESC/Bema",
        },
        "ligada": endereco.is_some(),
        "endereco": endereco,
        "imprimindo": imprimindo(s),
        "cupons": s.impressora.papel().cupons(),
        "gavetas_abertas": gavetas,
        "bips": s.bips,
    });
    if let Some(aviso) = &s.aviso {
        estado["aviso"] = aviso.as_str().into();
    }
    estado
}

fn imprimindo(s: &State) -> bool {
    let trabalho = s.trabalho.as_ref().map(|t| &t.fase);
    s.impressora.ocupada() || matches!(trabalho, Some(Fase::Esperando | Fase::Imprimindo))
}

fn ligada(s: &State) -> Result<(), String> {
    match (&s.servidor, &s.aviso) {
        (Some(_), _) => Ok(()),
        (None, Some(aviso)) => Err(format!("A impressora não ligou. {aviso}")),
        (None, None) => Err("A impressora está desligada.".into()),
    }
}

/// O texto como um programa o enviaria: com a configuração inicial e um código de página que tem os
/// acentos do português. No fim, a configuração volta, para não mudar o próximo cupom.
fn em_bytes(texto: &str, conjunto: &Conjunto) -> Vec<u8> {
    const REINICIAR: &[u8] = b"\x1B@";
    let pagina = conjunto
        .paginas
        .iter()
        .find_map(|(numero, pagina)| match pagina {
            Pagina::Tabela(tabela) if *tabela == PC858 => Some(*numero),
            _ => None,
        })
        .unwrap_or_default();
    let mut bytes = [REINICIAR, b"\x1Bt", &[pagina]].concat();
    bytes.extend(
        texto
            .chars()
            .map(|letra| pagina::byte(PC858, letra).unwrap_or(b'?')),
    );
    // Sem o LF, a última linha não sai.
    if !texto.ends_with('\n') {
        bytes.push(b'\n');
    }
    bytes.extend(REINICIAR);
    bytes
}

fn o_que_imprimir(argumentos: &Value) -> Result<Impressao, String> {
    let impressao = match (
        texto(argumentos, "texto")?,
        texto(argumentos, "hex")?,
        texto(argumentos, "arquivo")?,
    ) {
        (Some(texto), None, None) => Impressao::Texto(texto.into()),
        (None, Some(hex), None) => Impressao::Bytes(de_hex(hex)?),
        (None, None, Some(arquivo)) => {
            let nao_leu = |erro| format!("Não foi possível ler {arquivo}: {erro}");
            let tamanho = fs::metadata(arquivo).map_err(nao_leu)?.len();
            if tamanho > MAXIMO_DE_BYTES as u64 {
                return Err(format!("{arquivo} tem mais de 4 MB."));
            }
            Impressao::Bytes(fs::read(arquivo).map_err(nao_leu)?)
        }
        _ => return Err("Informe um, e só um: texto, hex ou arquivo.".into()),
    };
    let tamanho = match &impressao {
        Impressao::Texto(texto) => texto.len(),
        Impressao::Bytes(bytes) => bytes.len(),
    };
    match tamanho {
        0 => Err("Não há o que imprimir.".into()),
        1..=MAXIMO_DE_BYTES => Ok(impressao),
        _ => Err("É mais do que 4 MB.".into()),
    }
}

fn de_hex(hex: &str) -> Result<Vec<u8>, String> {
    let digitos: Option<Vec<u8>> = hex
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect();
    match digitos {
        Some(digitos) if digitos.len().is_multiple_of(2) => {
            Ok(digitos.chunks(2).map(|d| d[0] << 4 | d[1]).collect())
        }
        _ => Err("\"hex\" precisa de dois dígitos hexadecimais por byte, como 1B 40.".into()),
    }
}

fn texto<'a>(argumentos: &'a Value, nome: &str) -> Result<Option<&'a str>, String> {
    match argumentos.get(nome) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(texto)) => Ok(Some(texto)),
        Some(_) => Err(format!("\"{nome}\" precisa ser um texto.")),
    }
}

fn inteiro(
    argumentos: &Value,
    nome: &str,
    minimo: usize,
    maximo: usize,
    padrao: usize,
) -> Result<usize, String> {
    let Some(valor) = argumentos.get(nome).filter(|v| !v.is_null()) else {
        return Ok(padrao);
    };
    let inteiro = valor.as_u64().and_then(|n| usize::try_from(n).ok());
    match inteiro.filter(|n| (minimo..=maximo).contains(n)) {
        Some(n) => Ok(n),
        None if maximo == usize::MAX => Err(format!(
            "\"{nome}\" precisa ser um inteiro a partir de {minimo}."
        )),
        None => Err(format!(
            "\"{nome}\" precisa ser um inteiro de {minimo} a {maximo}."
        )),
    }
}

/// Onde gravar o PNG. A pasta de trabalho é a do programa da IA, então só vale o caminho completo.
fn arquivo_novo(argumentos: &Value) -> Result<Option<&Path>, String> {
    let Some(arquivo) = texto(argumentos, "salvar_em")?.map(Path::new) else {
        return Ok(None);
    };
    let png = arquivo
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    if !arquivo.is_absolute() || !png {
        return Err("\"salvar_em\" precisa ser um caminho absoluto terminado em .png.".into());
    }
    if arquivo.exists() {
        return Err(format!("{} já existe.", arquivo.display()));
    }
    Ok(Some(arquivo))
}

fn gravar(arquivo: &Path, png: &[u8]) -> Result<(), String> {
    fs::File::create_new(arquivo)
        .and_then(|mut novo| novo.write_all(png))
        .map_err(|erro| format!("Não foi possível gravar {}: {erro}", arquivo.display()))
}

/// O cupom em partes que a IA enxerga sem encolher, cortadas entre uma linha de texto e outra.
fn dividir(cupom: &Cupom) -> Vec<&[u8]> {
    let bytes_por_linha = cupom.largura / 8;
    let mut partes = Vec::new();
    let mut resto = &cupom.linhas[..];
    while resto.len() > LINHAS_POR_IMAGEM * bytes_por_linha {
        let em_branco = |linha: &usize| {
            let inicio = linha * bytes_por_linha;
            resto[inicio..inicio + bytes_por_linha]
                .iter()
                .all(|b| *b == 0)
        };
        let corte = (LINHAS_POR_IMAGEM / 2..LINHAS_POR_IMAGEM)
            .rev()
            .find(em_branco)
            .unwrap_or(LINHAS_POR_IMAGEM);
        let (parte, depois) = resto.split_at(corte * bytes_por_linha);
        partes.push(parte);
        resto = depois;
    }
    partes.push(resto);
    partes
}

fn em_png(largura: usize, linhas: &[u8]) -> Result<Vec<u8>, String> {
    let pontos = FramePixels {
        width: largura as u32,
        height: (linhas.len() / (largura / 8)) as u32,
        scale: 1.0,
        rgba: view::em_rgba(linhas).into(),
    };
    pontos
        .to_png()
        .ok_or_else(|| "Não foi possível criar a imagem.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferencias::Preferencias;
    use crate::servidor::Servidor;
    use crate::som::Som;
    use rune::{Env, Runtime};
    use std::io::Read;
    use std::net::{SocketAddr, TcpStream};

    const CUPOM: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/texto/cupom.bin"
    );

    /// Roda `ia` em outra thread, como a conversa de verdade, com a janela andando nesta.
    fn com_a_janela(ia: impl FnOnce(Ferramentas) + Send + 'static) {
        let mut estado = State::novo(
            || Servidor::abrir("127.0.0.1:0", || {}).map_err(|erro| erro.to_string()),
            Preferencias::default(),
            Som::mudo(),
        );
        estado.ligar();
        let mut rt = Runtime::new(estado, view::view, (480.0, 760.0), Env::new(true, 1.0));
        rt.poll = Some(crate::passar_o_tempo);
        let (envio, tarefas) = mpsc::channel::<Tarefa>();
        let ia = thread::spawn(move || {
            ia(Ferramentas::novas(move |tarefa| {
                envio.send(tarefa).unwrap()
            }));
        });
        while !ia.is_finished() {
            for tarefa in tarefas.try_iter() {
                rt.update(|s, tx| {
                    tarefa(s, tx);
                });
            }
            rt.frame(1.0 / 60.0);
            thread::sleep(Duration::from_millis(1));
        }
        if let Err(panico) = ia.join() {
            std::panic::resume_unwind(panico);
        }
    }

    /// O estado que a ferramenta devolve.
    fn usar(f: &Ferramentas, nome: &str, argumentos: Value) -> Value {
        match &f.usar(nome, &argumentos).unwrap()[..] {
            [Conteudo::Texto(texto)] => serde_json::from_str(texto).unwrap(),
            outro => panic!("{nome} devolveu {outro:?}"),
        }
    }

    fn erro(f: &Ferramentas, nome: &str, argumentos: Value) -> String {
        f.usar(nome, &argumentos).unwrap_err()
    }

    fn cupom(f: &Ferramentas, anteriores: usize) -> Cupom {
        f.consultar(move |s| s.impressora.papel().cupom(anteriores))
            .unwrap()
            .unwrap()
    }

    fn endereco(f: &Ferramentas) -> SocketAddr {
        let estado = usar(f, "estado", json!({}));
        estado["endereco"].as_str().unwrap().parse().unwrap()
    }

    fn tem(texto: &str, pedaco: &str) {
        assert!(texto.contains(pedaco), "{texto}");
    }

    #[test]
    fn imprime_e_ve_o_mesmo_que_um_programa_pela_rede() {
        com_a_janela(|f| {
            tem(&erro(&f, "ver_cupom", json!({})), "Nada foi impresso");
            let estado = usar(&f, "imprimir", json!({ "arquivo": CUPOM }));
            assert_eq!(estado["imprimindo"], false);
            usar(&f, "cortar", json!({}));
            let da_ia = cupom(&f, 0);

            let mut rede = TcpStream::connect(endereco(&f)).unwrap();
            rede.write_all(&fs::read(CUPOM).unwrap()).unwrap();
            drop(rede);
            thread::sleep(Duration::from_millis(100));
            let conteudo = f.usar("ver_cupom", &json!({})).unwrap();
            assert!(matches!(
                &conteudo[..],
                [Conteudo::Texto(_), Conteudo::Png(png)] if png.starts_with(b"\x89PNG")
            ));
            usar(&f, "cortar", json!({}));
            assert_eq!(usar(&f, "estado", json!({}))["cupons"], 2);
            assert!(cupom(&f, 0).linhas == da_ia.linhas);
            tem(
                &erro(&f, "ver_cupom", json!({ "anteriores": 2 })),
                "Só há 2",
            );
        });
    }

    #[test]
    fn o_texto_sai_com_acentos_em_todos_os_modelos() {
        for conjunto in MODELOS.iter().flat_map(|m| m.conjuntos) {
            let bytes = em_bytes("ação €я", conjunto);
            let [0x1B, b'@', 0x1B, b't', pagina, letras @ ..] = &bytes[..] else {
                panic!("{bytes:02X?}");
            };
            let tabela = conjunto.paginas.iter().find(|(n, _)| n == pagina);
            assert_eq!(tabela.unwrap().1, Pagina::Tabela(PC858));
            assert_eq!(letras, b"a\x87\xC6o \xD5?\n\x1B@");
        }
    }

    #[test]
    fn o_trabalho_da_ia_espera_a_conexao_do_programa() {
        com_a_janela(|mut f| {
            let mut programa = TcpStream::connect(endereco(&f)).unwrap();
            // Um comando pela metade: se a IA imprimisse agora, o texto dela o completaria.
            programa.write_all(b"PDV\n\x1D").unwrap();
            f.esperar_o_papel().unwrap();
            f.espera = Duration::from_millis(300);
            let texto = json!({ "texto": "IA" });
            tem(&erro(&f, "imprimir", texto.clone()), "outro programa");
            let antes = cupom(&f, 0).linhas;

            drop(programa);
            f.espera = ESPERA;
            usar(&f, "imprimir", texto);
            let depois = cupom(&f, 0).linhas;
            assert!(depois.len() > antes.len());
        });
    }

    #[test]
    fn as_respostas_da_impressora_vao_para_quem_perguntou() {
        com_a_janela(|f| {
            // DLE EOT 1 e GS I 67, o nome do modelo.
            let consulta = json!({ "hex": "10 04 01 1d4943" });
            let estado = usar(&f, "imprimir", consulta);
            let respostas = de_hex(estado["respostas_da_impressora"].as_str().unwrap()).unwrap();
            assert_eq!(respostas[0], 0x16);
            assert!(respostas.windows(2).any(|w| w == b"i9"), "{respostas:02X?}");

            let mut programa = TcpStream::connect(endereco(&f)).unwrap();
            programa.write_all(b"\x1DIC").unwrap();
            let mut resposta = [0; 4];
            programa.read_exact(&mut resposta).unwrap();
            assert_eq!(resposta[..], respostas[1..5]);
        });
    }

    #[test]
    fn aperta_os_botoes() {
        com_a_janela(|f| {
            let endereco = endereco(&f);
            assert_eq!(usar(&f, "desligar", json!({}))["ligada"], false);
            assert!(TcpStream::connect(endereco).is_err());
            for nome in ["avancar", "cortar", "imprimir"] {
                let argumentos = match nome {
                    "imprimir" => json!({ "texto": "x" }),
                    _ => json!({}),
                };
                tem(&erro(&f, nome, argumentos), "desligada");
            }
            assert_eq!(usar(&f, "ligar", json!({}))["ligada"], true);
            // Ligar de novo não faz nada.
            let ligada = usar(&f, "ligar", json!({}));
            assert_eq!(
                (&ligada["ligada"], ligada.get("aviso")),
                (&json!(true), None)
            );

            usar(&f, "imprimir", json!({ "texto": "x" }));
            let antes = cupom(&f, 0).linhas.len();
            usar(&f, "avancar", json!({ "linhas": 3 }));
            assert_eq!(cupom(&f, 0).linhas.len(), antes + 3 * 30 * 80);

            let bematech = usar(&f, "trocar_modelo", json!({ "modelo": "mp4200" }));
            assert_eq!(bematech["modelo"], "Bematech MP-4200 TH");
            assert_eq!(bematech["comandos"], "ESC/Bema");
            tem(
                &erro(&f, "trocar_modelo", json!({ "modelo": "x" })),
                "Elgin",
            );
            tem(&erro(&f, "trocar_modelo", json!({})), "Falta o nome");
        });
    }

    #[test]
    fn conta_os_bips_e_fecha_a_gaveta() {
        com_a_janela(|f| {
            // ESC p 0 e ESC ( A, no formato da Elgin.
            let comandos = json!({ "hex": "1B70001919 1B28410500616401 0101" });
            let estado = usar(&f, "imprimir", comandos);
            assert_eq!(estado["gavetas_abertas"], json!([1]));
            assert_eq!(estado["bips"], 1);
            tem(&erro(&f, "fechar_gaveta", json!({})), "1 ou 2");
            tem(
                &erro(&f, "fechar_gaveta", json!({ "gaveta": 3 })),
                "de 1 a 2",
            );
            let estado = usar(&f, "fechar_gaveta", json!({ "gaveta": 1 }));
            assert_eq!(estado["gavetas_abertas"], json!([]));
        });
    }

    #[test]
    fn grava_o_cupom_inteiro_sem_substituir_arquivos() {
        let pasta = std::env::temp_dir().join(format!("tpsimulator-ia-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("cupom.png");
        let destino = json!({ "salvar_em": arquivo });
        com_a_janela(move |f| {
            usar(&f, "imprimir", json!({ "texto": "x\n".repeat(120) }));
            let conteudo = f.usar("ver_cupom", &destino).unwrap();
            assert_eq!(conteudo.len(), 1 + 3, "a nota e 3.600 pontos em 3 partes");
            tem(&erro(&f, "ver_cupom", destino), "já existe");
            for ruim in ["cupom.png", "/tmp/cupom.txt"] {
                let destino = json!({ "salvar_em": ruim });
                tem(&erro(&f, "ver_cupom", destino), "caminho absoluto");
            }
        });
        let png = fs::read(&arquivo).unwrap();
        fs::remove_dir_all(&pasta).unwrap();
        // A altura, no cabeçalho do PNG, é a do cupom todo.
        let altura = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert!(altura >= 3_600, "{altura}");
    }

    #[test]
    fn divide_o_cupom_entre_as_linhas_de_texto() {
        // Linhas de texto de 24 pontos, com 6 em branco entre elas.
        let linhas: Vec<u8> = (0..4_000)
            .map(|y| if y % 30 < 24 { 0xFF } else { 0 })
            .collect();
        let cupom = Cupom { largura: 8, linhas };
        let partes = dividir(&cupom);
        assert!(partes.iter().all(|p| p.len() <= LINHAS_POR_IMAGEM));
        assert_eq!(partes.concat(), cupom.linhas);
        for parte in &partes[1..] {
            assert_eq!(parte[0], 0, "a parte começa no meio de uma letra");
        }
        // Uma imagem sem brancos é cortada onde der.
        let linhas = vec![0xFF; LINHAS_POR_IMAGEM + 1];
        let partes = dividir(&Cupom { largura: 8, linhas }).len();
        assert_eq!(partes, 2);
    }

    #[test]
    fn o_que_nao_da_para_imprimir() {
        let ler = |argumentos| o_que_imprimir(&argumentos);
        assert_eq!(
            ler(json!({ "hex": "1b 40\n0A" })),
            Ok(Impressao::Bytes(vec![0x1B, 0x40, 0x0A]))
        );
        for ruim in [
            json!({}),
            Value::Null,
            json!({ "texto": "" }),
            json!({ "texto": 1 }),
            json!({ "texto": "a", "hex": "00" }),
            json!({ "hex": "1B4" }),
            json!({ "hex": "çç" }),
            json!({ "arquivo": "/nao/existe.bin" }),
        ] {
            assert!(ler(ruim.clone()).is_err(), "{ruim}");
        }
    }

    #[test]
    fn toda_ferramenta_do_catalogo_existe() {
        let catalogo = catalogo();
        com_a_janela(move |f| {
            for ferramenta in catalogo.as_array().unwrap() {
                let nome = ferramenta["name"].as_str().unwrap();
                assert_eq!(ferramenta["inputSchema"]["type"], "object", "{nome}");
                if nome == "tirar_print" {
                    // Precisa de uma janela de verdade.
                    continue;
                }
                if let Err(erro) = f.usar(nome, &json!({})) {
                    assert!(!erro.contains("Não há a ferramenta"), "{erro}");
                }
            }
        });
    }
}
