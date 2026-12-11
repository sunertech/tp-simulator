//! O que muda de uma impressora para outra.

use crate::escpos::Fonte;
use crate::pagina::{self, Pagina};

/// Medidas em pontos de impressão. A 203 dpi, 8 pontos são 1 mm.
#[derive(Debug, PartialEq)]
pub struct Modelo {
    /// O fabricante e o modelo, que o `GS I` 67 responde sem o fabricante.
    pub nome: &'static str,
    /// O que o `GS I` 66 responde.
    pub fabricante: &'static str,
    /// Identifica o modelo na janela.
    pub chave: &'static str,
    /// Largura do papel.
    pub papel: usize,
    /// Quanto o papel anda da cabeça até a guilhotina.
    pub ate_guilhotina: usize,
    /// Quanto o papel anda ao avançar uma linha.
    pub altura_da_linha: usize,
    /// Quantas linhas de pontos imprime por segundo.
    pub velocidade: usize,
    /// O que responde ao `GS I` 1, 2 e 3: o modelo, os acessórios e a versão.
    pub identidade: [u8; 3],
    /// Os conjuntos de comandos que entende. O primeiro é o de fábrica.
    pub conjuntos: &'static [Conjunto],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Protocolo {
    /// O da Epson, que quase todas as impressoras entendem.
    EscPos,
    /// O da Bematech.
    EscBema,
}

/// Um conjunto de comandos, e como a impressora fica quando ele está em uso.
#[derive(Debug, PartialEq)]
pub struct Conjunto {
    pub protocolo: Protocolo,
    /// Largura que a cabeça imprime, centralizada no papel.
    pub impressao: usize,
    /// A fonte normal e a menor.
    pub fontes: [Fonte; 2],
    /// Os códigos de página, com o número que cada um tem no `ESC t`. O primeiro é o padrão.
    pub paginas: &'static [(u8, Pagina)],
    pub altura_das_barras: usize,
    /// Se os dados saem escritos acima das barras sem ninguém pedir.
    pub legenda_acima: bool,
    /// Se o `ESC J`, o `ESC 3` e o `GS V` contam meios pontos, e não pontos.
    pub meio_ponto: bool,
}

/// Os modelos do menu, na ordem em que aparecem.
pub static MODELOS: [&Modelo; 3] = [&ELGIN_I9, &BEMATECH_MP4200_TH, &EPSON_TM_T20];

pub static ELGIN_I9: Modelo = Modelo {
    nome: "Elgin i9",
    fabricante: "Elgin",
    chave: "elgin-i9",
    papel: 640,
    // Estimativa (12 mm): o manual não informa. Medir em uma i9.
    ate_guilhotina: 96,
    // Estimativa (3,75 mm, o mais comum): também não consta no manual.
    altura_da_linha: 30,
    // 150 mm/s, uma estimativa: 300 mm/s é o máximo no manual, que não se alcança em um cupom curto.
    velocidade: 1_200,
    // Os números da Epson: um modelo com guilhotina, versão 1.
    identidade: [0x20, 0x02, 0x01],
    conjuntos: &[Conjunto {
        protocolo: Protocolo::EscPos,
        impressao: 576,
        fontes: [Fonte::A, Fonte::B],
        // Faltam a japonesa, as tailandesas e a árabe. Os números são os da Epson, porque o manual
        // os omite e lista as páginas na mesma ordem.
        paginas: &[
            (0, Pagina::Tabela(pagina::PC437)),
            (2, Pagina::Tabela(pagina::PC850)),
            (3, Pagina::Tabela(pagina::PC860)),
            (4, Pagina::Tabela(pagina::PC863)),
            (5, Pagina::Tabela(pagina::PC865)),
            (16, Pagina::Tabela(pagina::WPC1252)),
            (18, Pagina::Tabela(pagina::PC852)),
            (19, Pagina::Tabela(pagina::PC858)),
        ],
        altura_das_barras: 162,
        legenda_acima: false,
        meio_ponto: false,
    }],
};

/// Os números vêm do manual do programador, revisão 1.0 de 2010.
pub static BEMATECH_MP4200_TH: Modelo = Modelo {
    nome: "Bematech MP-4200 TH",
    fabricante: "Bematech",
    chave: "bematech-mp4200-th",
    papel: 640,
    // Estimativa, a mesma da i9: o manual não informa.
    ate_guilhotina: 96,
    // 1/6 de polegada, nos dois conjuntos de comandos.
    altura_da_linha: 34,
    // 125 mm/s, metade da máxima do manual, como na i9.
    velocidade: 1_000,
    // O modelo, a guilhotina e uma versão qualquer.
    identidade: [0x55, 0x02, 0x10],
    conjuntos: &[
        Conjunto {
            protocolo: Protocolo::EscBema,
            // Papel de 80 mm com 76 mm de impressão: 50 colunas, como numa MP-4200 TH de verdade.
            // O manual não diz qual largura vem de fábrica, e a tabela de colunas dele é a de
            // 72 mm, com 48 colunas.
            impressao: 608,
            // 12×24 e a condensada, de 9 pontos.
            fontes: [Fonte::A, Fonte::B],
            // Faltam a árabe (7), a hebraica (21) e as chinesas e japonesas.
            paginas: &[
                (2, Pagina::Tabela(pagina::PC850)),
                (3, Pagina::Tabela(pagina::PC437)),
                (4, Pagina::Tabela(pagina::PC860)),
                (5, Pagina::Tabela(pagina::PC858)),
                (6, Pagina::Tabela(pagina::PC866)),
                (8, Pagina::Utf8),
            ],
            altura_das_barras: 162,
            legenda_acima: true,
            meio_ponto: false,
        },
        Conjunto {
            protocolo: Protocolo::EscPos,
            // 73,6 mm: 42 colunas de 14 pontos.
            impressao: 588,
            fontes: [Fonte::C, Fonte::D],
            // Falta a árabe (22).
            paginas: &[
                (2, Pagina::Tabela(pagina::PC850)),
                (0, Pagina::Tabela(pagina::PC437)),
                (3, Pagina::Tabela(pagina::PC860)),
                (17, Pagina::Tabela(pagina::PC866)),
                (19, Pagina::Tabela(pagina::PC858)),
            ],
            altura_das_barras: 192,
            legenda_acima: false,
            // O driver dela avança 48 para cada faixa de imagem de 24 pontos.
            meio_ponto: true,
        },
    ],
};

/// Os números vêm do manual do usuário. O que falta nele vem do guia técnico da TM-T20IV, da mesma
/// família.
pub static EPSON_TM_T20: Modelo = Modelo {
    nome: "Epson TM-T20",
    fabricante: "EPSON",
    chave: "epson-tm-t20",
    papel: 640,
    // 10,5 mm, o da TM-T20IV: o manual da TM-T20 não informa.
    ate_guilhotina: 84,
    // 3,75 mm.
    altura_da_linha: 30,
    // 75 mm/s, metade da máxima do manual, como na i9.
    velocidade: 600,
    // Os mesmos números da i9: o manual não traz os da TM-T20.
    identidade: [0x20, 0x02, 0x01],
    conjuntos: &[Conjunto {
        protocolo: Protocolo::EscPos,
        // 72 mm. O modo de 42 colunas, com 546 pontos, se liga no utilitário da Epson.
        impressao: 576,
        fontes: [Fonte::A, Fonte::B],
        // A TM-T20 tem 43 páginas; estas são as que o simulador conhece, com os números da Epson.
        paginas: &[
            (0, Pagina::Tabela(pagina::PC437)),
            (2, Pagina::Tabela(pagina::PC850)),
            (3, Pagina::Tabela(pagina::PC860)),
            (4, Pagina::Tabela(pagina::PC863)),
            (5, Pagina::Tabela(pagina::PC865)),
            (16, Pagina::Tabela(pagina::WPC1252)),
            (17, Pagina::Tabela(pagina::PC866)),
            (18, Pagina::Tabela(pagina::PC852)),
            (19, Pagina::Tabela(pagina::PC858)),
        ],
        altura_das_barras: 162,
        legenda_acima: false,
        // O avanço é em 1/406 de polegada, como nos exemplos da Epson para a TM-T20.
        meio_ponto: true,
    }],
};

impl Modelo {
    /// O conjunto deste protocolo, se o modelo o entende.
    pub fn conjunto(&self, protocolo: Protocolo) -> Option<&'static Conjunto> {
        let conjuntos: &'static [Conjunto] = self.conjuntos;
        conjuntos.iter().find(|c| c.protocolo == protocolo)
    }

    /// Se entende os comandos de configuração da Bematech, que valem nos dois protocolos.
    pub fn bematech(&self) -> bool {
        self.conjunto(Protocolo::EscBema).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_papel_e_o_mesmo_em_todos_os_modelos() {
        // Trocar de modelo mantém o papel impresso, com a mesma largura.
        for modelo in MODELOS {
            assert_eq!(modelo.papel, ELGIN_I9.papel);
            for conjunto in modelo.conjuntos {
                assert!(conjunto.impressao <= modelo.papel);
                assert_eq!(conjunto.impressao % 2, 0, "centralizada em pontos inteiros");
            }
        }
    }
}
