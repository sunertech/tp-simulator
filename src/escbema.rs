//! O ESC/Bema, o conjunto de comandos próprio da Bematech. A MP-4200 TH também entende ESC/POS e
//! troca de um para o outro pelos comandos de configuração (`GS F7` a `GS FA`), que valem nos dois.
//!
//! A referência é o manual do programador da MP-4200 TH, revisão 1.0 de 2010.

use std::time::Duration;

use crate::barras::Tipo;
use crate::codigos::{Correcao, Pdf417, Qr};
use crate::escpos::{self, Bip, Comando, ESC, Estado, GS, Indice, dois};
use crate::imagem::Imagem;
use crate::modelo::Conjunto;
use crate::pagina::{self, Pagina};

/// A resposta ao `ENQ`: ligada, com papel, com a cabeça abaixada e o último comando executado.
const ENQ: &[u8] = &[0x29];

/// Os bytes abaixo do espaço. O CR só avança a linha depois de um `ESC z 1`.
pub fn controle(b: u8, cr_avanca: bool, conjunto: &Conjunto) -> Option<Comando> {
    Some(match b {
        b'\n' => Comando::AvancarLinhas(1),
        b'\r' if cr_avanca => Comando::AvancarLinhas(1),
        b'\t' => Comando::Tabular,
        // SO e DC4: largura dupla até o fim da linha.
        0x0E => Comando::LargaNaLinha(true),
        0x14 => Comando::LargaNaLinha(false),
        // SI e DC2: liga e desliga a fonte condensada.
        0x0F => Comando::Fonte(conjunto.fontes[1]),
        0x12 => Comando::Fonte(conjunto.fontes[0]),
        // CAN e STX: esquecem o que ainda não foi impresso.
        0x18 | 0x02 => Comando::ApagarLinha,
        0x05 => Comando::Responder(ENQ),
        // O manual não traz o BEL, mas há programas que o enviam para tocar o bip.
        0x07 => Comando::Bipar(Bip::um(Duration::from_millis(200))),
        // FF: avança até a próxima página, que o simulador não conta.
        0x0C => Comando::Ignorado(vec![b]),
        _ => return None,
    })
}

/// O tamanho dos comandos de configuração, que começam com `GS F7` a `GS FA`.
pub fn tamanho_da_configuracao(c: &[u8]) -> Option<usize> {
    Some(match *c {
        // IP, máscara e gateway: dizem quantos bytes vêm depois do identificador.
        [GS, 0xF7, nl, nh, ..] => 5 + dois(nl, nh),
        [GS, 0xF7, ..] => 5,
        [GS, 0xF8 | 0xFA, ..] => 3,
        // O bip junto com o corte.
        [GS, 0xF9, b'D', ..] => 5,
        // SNMP: o IP e o nome da comunidade.
        [GS, 0xF9, b'S', _, _, _, _, _, n, ..] => 9 + usize::from(n),
        [GS, 0xF9, b'S', ..] => 9,
        // Wi-Fi: o nome da rede e a senha.
        [GS, 0xF9, b'W', _, _, _, m, n, ..] => 8 + usize::from(m) + usize::from(n),
        [GS, 0xF9, b'W', ..] => 8,
        [GS, 0xF9, ..] => 4,
        _ => return None,
    })
}

/// A resposta ao `GS F8 1`: parada, com papel, com a tampa fechada e sem erros. O quarto byte diz o
/// conjunto de comandos em uso.
pub fn estado(bema: bool) -> &'static [u8] {
    if bema {
        &[0x90, 0x81, 0x90, 0x91, 0x10]
    } else {
        &[0x90, 0x81, 0x90, 0xD1, 0x10]
    }
}

/// A resposta ao `GS F9 ' n`. O manual não diz o formato das datas; elas, o número de série e a
/// versão são do simulador.
pub fn informacao(n: u8) -> Option<&'static [u8]> {
    let resposta: &[u8] = match n {
        0 | b'0' => b"MP-4200 TH",
        1 | b'1' => b"SIMULADOR           ",
        2 | b'2' => b"0126",
        3 | b'3' => b"1.0",
        5 | b'5' => b"01/01/26 00:00:00",
        // Ethernet.
        8 | b'8' => &[3],
        _ => return None,
    };
    Some(resposta)
}

/// O `ESC R`, que na Bematech escolhe a página de código.
pub fn pagina_do_esc_r(n: u8) -> Option<Pagina> {
    Some(Pagina::Tabela(match n {
        0 => pagina::PC437,
        1..=11 => pagina::PC858,
        12 => pagina::PC850,
        _ => return None,
    }))
}

/// Quantos bytes o comando tem, pelo que chegou dele até agora.
pub fn tamanho(c: &[u8]) -> usize {
    match *c {
        [GS, b'k', 0..=6 | 0x15..=0x17, ref dados @ ..] => escpos::ate_o_zero(c, dados, 255),
        // PDF417 e QR Code: seis parâmetros, os dois últimos com o tamanho dos dados.
        [GS, b'k', 0x80 | b'Q', _, _, _, _, nl, nh, ..] => 9 + dois(nl, nh),
        [GS, b'k', 0x80 | b'Q', ..] => 9,
        [GS, b'k', 0x84, ..] => 5,
        [GS, b'k', 65..=73 | 0x82 | 0x83, n, ..] => 4 + usize::from(n),
        [GS, b'k', 65..=73 | 0x82 | 0x83] => 4,
        [ESC, b'K', nl, nh, ..] => 4 + dois(nl, nh),
        [ESC, b'f' | b'$' | b'c' | b'K', ..] => 4,
        [
            ESC,
            b'!' | b'-' | b'3' | 0x80 | b'A' | b'C' | b'J' | b'N' | b'Q' | b'R' | b'S' | b'W'
            | b'[' | b'a' | b'b' | b'd' | b'l' | b't' | b'v' | b'y' | b'z' | b'}',
            ..,
        ] => 3,
        [
            ESC,
            b'2' | b'4' | b'5' | b'@' | b'E' | b'F' | b'H' | b'P' | b'T' | b'V' | b'Z' | b'i'
            | b'm' | b'w' | b'x' | 0x0E | 0x0F,
            ..,
        ] => 2,
        [GS, b'/' | b'H' | b'f' | b'h' | b'w', ..] => 3,
        // O resto, inclusive o que o ESC/Bema não tem, ocupa o mesmo que no ESC/POS. Assim os dados
        // de um comando desconhecido não saem como texto.
        _ => escpos::tamanho(c),
    }
}

pub fn executar(c: Vec<u8>, saida: &mut Vec<Comando>, conjunto: &'static Conjunto) -> Estado {
    if let Some(estado) = escpos::imagem(&c, saida) {
        return estado;
    }
    let ligado = |n: u8| n & 1 != 0;
    let dobro = |n: u8| if ligado(n) { 2 } else { 1 };
    let comando = match c[..] {
        // Vários estilos de uma vez, um por bit. Ao contrário do ESC/POS, sem a fonte.
        [ESC, b'!', n] => {
            saida.push(Comando::Negrito(ligado(n >> 3)));
            saida.push(Comando::Altura(dobro(n >> 4)));
            saida.push(Comando::Largura(dobro(n >> 5)));
            Comando::Sublinhado((n >> 7).into())
        }
        // Sem parâmetro, ao contrário do ESC/POS.
        [ESC, b'E'] => Comando::Negrito(true),
        [ESC, b'F'] => Comando::Negrito(false),
        [ESC, b'4'] => Comando::Italico(true),
        [ESC, b'5'] => Comando::Italico(false),
        [ESC, b'-', n] => Comando::Sublinhado(ligado(n).into()),
        [ESC, b'S', n] => Comando::Indice(match ligado(n) {
            true => Indice::Subscrito,
            false => Indice::Sobrescrito,
        }),
        [ESC, b'T'] => Comando::Indice(Indice::Nenhum),
        // Expandida e altura dupla até desligar...
        [ESC, b'W', n] => Comando::Largura(dobro(n)),
        [ESC, b'd', n] => Comando::Altura(dobro(n)),
        // ...ou até o fim da linha.
        [ESC, 0x0E] => Comando::LargaNaLinha(true),
        [ESC, b'V'] => Comando::AltaNaLinha,
        [ESC, 0x0F] => Comando::Fonte(conjunto.fontes[1]),
        [ESC, b'H' | b'P'] => Comando::Fonte(conjunto.fontes[0]),
        [ESC, b'2'] => Comando::EntreLinhas(None),
        // Em 1/144 de polegada.
        [ESC, b'3', n] => Comando::EntreLinhas(Some((usize::from(n) * 203 + 72) / 144)),
        // Avança n − 48 pontos.
        [ESC, b'J', n] => Comando::AvancarPontos(n.saturating_sub(48).into()),
        // De 0,375 mm em 0,375 mm, de 17 a 85.
        [ESC, b'A', n] => Comando::AvancarPontos(match n {
            ..17 => 0,
            86.. => 256,
            n => 3 * usize::from(n),
        }),
        [ESC, b'f', 1 | b'1', n] => Comando::AvancarLinhas(n.into()),
        [ESC, b'f', 0 | b'0', n] => Comando::PularLetras(n.into()),
        [ESC, b'D', ref paradas @ ..] => Comando::Tabulacoes(paradas.to_vec()),
        [ESC, b'l', n] => Comando::MargemEmLetras(n.into()),
        [ESC, b'Q', n] => Comando::FimEmLetras(n.into()),
        [ESC, b'a', n] => Comando::Alinhar(escpos::alinhamento(n)),
        [ESC, b'$', nl, nh] => Comando::IrPara(dois(nl, nh)),
        // Aceita também o número em ASCII.
        [ESC, b't', n] => {
            let pagina = escpos::pagina(conjunto, n)
                .or_else(|| escpos::pagina(conjunto, n.checked_sub(b'0')?));
            match pagina {
                Some(pagina) => Comando::PaginaDeCodigo(pagina),
                None => Comando::Ignorado(c),
            }
        }
        [ESC, b'R', n] => match pagina_do_esc_r(n) {
            Some(pagina) => Comando::PaginaDeCodigo(pagina),
            None => Comando::Ignorado(c),
        },
        // Imagem de 8 pontos de altura, cada um com 3 de altura.
        [ESC, b'K', _, _, ref dados @ ..] => {
            Comando::ImagemNaLinha(Imagem::em_colunas(1, dados).ampliar(1, 3))
        }
        // O ESC i e o ESC w cortam tudo; o ESC m deixa um ponto preso.
        [ESC, b'i' | b'w' | b'm'] => Comando::Cortar,
        // O parâmetro é o tempo do pulso.
        [ESC, b'v', _] => Comando::AbrirGaveta(1),
        [ESC, 0x80, _] => Comando::AbrirGaveta(2),
        // O bip, por um tempo em milissegundos. O 0 desliga.
        [ESC, b'(', b'A', 4, 0, 1 | b'1', n1, n2, _] => {
            Comando::Bipar(Bip::um(Duration::from_millis(dois(n1, n2) as u64)))
        }
        [ESC, b'(', b'A', 4, 0, 0 | b'0', _, _, _] => return Estado::Livre,
        [ESC, b'@'] => Comando::Reiniciar,
        // Intensidade (obsoleto), teclas do painel e sensor: nada muda no simulador.
        [ESC, b'N' | b'y' | b'b', _] => return Estado::Livre,
        [GS, b'h', n] => Comando::AlturaDasBarras(n.max(1).into()),
        [GS, b'w', n] => Comando::ModuloDasBarras(n.clamp(1, 6).into()),
        [GS, b'H', n] => Comando::LegendaDasBarras {
            acima: ligado(n),
            abaixo: ligado(n >> 1),
        },
        [GS, b'f', n] => Comando::FonteDaLegenda(conjunto.fontes[usize::from(ligado(n))]),
        [GS, b'k', ..] => match codigo(&c) {
            Some(comando) => comando,
            None => Comando::Ignorado(c),
        },
        _ => Comando::Ignorado(c),
    };
    saida.push(comando);
    Estado::Livre
}

/// Os códigos de barras, o PDF417 e o QR Code, todos pelo `GS k`.
fn codigo(c: &[u8]) -> Option<Comando> {
    let barras = |tipo, dados: &[u8]| Comando::Barras {
        tipo,
        dados: dados.to_vec(),
    };
    Some(match *c {
        [GS, b'k', m @ 0..=6, ref dados @ .., 0] => escpos::barras(m, dados),
        [GS, b'k', m @ 65..=72, _, ref dados @ ..] => escpos::barras(m - 65, dados),
        // O manual não diz como escolher o conjunto do Code 128. Sem o `{` do ESC/POS, vai no B.
        [GS, b'k', b'I', _, ref dados @ ..] if dados.first() != Some(&b'{') => {
            barras(Tipo::Code128, &[b"{B", dados].concat())
        }
        [GS, b'k', b'I', _, ref dados @ ..] => barras(Tipo::Code128, dados),
        [GS, b'k', 0x15, ref dados @ .., 0] => barras(Tipo::Isbn, dados),
        [GS, b'k', 0x16, ref dados @ .., 0] | [GS, b'k', 0x82, _, ref dados @ ..] => {
            barras(Tipo::Msi, dados)
        }
        [GS, b'k', 0x17, ref dados @ .., 0] | [GS, b'k', 0x83, _, ref dados @ ..] => {
            barras(Tipo::Plessey, dados)
        }
        [GS, b'k', 0x84, nl, nh] => Comando::MargemDasBarras(dois(nl, nh)),
        // Nível de correção, altura da linha e largura do módulo em pontos, e colunas.
        [GS, b'k', 0x80, n1, n2, n3, n4, _, _, ref dados @ ..] => {
            let (altura, modulo) = (usize::from(n2.clamp(1, 8)), usize::from(n3.clamp(1, 4)));
            Comando::Pdf417 {
                codigo: Pdf417 {
                    colunas: n4.into(),
                    linhas: 0,
                    modulo,
                    altura: altura.div_ceil(modulo),
                    correcao: Correcao::Nivel(n1.min(8)),
                    dados: dados.to_vec(),
                },
                altura,
            }
        }
        // Nível de correção, o módulo (e um bit do micro QR, que o simulador não faz), a versão e
        // o tipo dos dados, que o simulador escolhe sozinho.
        [GS, b'k', b'Q', n1, n2, n3, _, _, _, ref dados @ ..] => {
            // Os dados acabam no primeiro zero: há programas que contam o zero e um fim de linha.
            let fim = dados.iter().position(|b| *b == 0).unwrap_or(dados.len());
            Comando::Qr(Qr {
                modulo: usize::from(n2 >> 1).max(1),
                correcao: n1.min(3),
                versao: n3,
                dados: dados[..fim].to_vec(),
            })
        }
        _ => return None,
    })
}
