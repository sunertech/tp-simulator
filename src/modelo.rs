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
    /// Sem guilhotina, os comandos de corte não fazem nada, e o papel se destaca na serrilha, a
    /// `ate_guilhotina` da cabeça.
    pub guilhotina: bool,
    /// Se tem onde ligar a gaveta.
    pub gaveta: bool,
    /// Com que comando o programa toca o bip no ESC/POS.
    pub bip: ComandoDoBip,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ComandoDoBip {
    /// `ESC ( A`, no formato da Elgin e da Bematech.
    EscParenteses,
    /// `ESC B n t` e `ESC C m t n`, os das genéricas de 80 mm.
    EscB,
    /// O bip, se há, só avisa de erros.
    Nenhum,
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
pub static MODELOS: [&Modelo; 6] = [
    &ELGIN_I9,
    &BEMATECH_MP4200_TH,
    &EPSON_TM_T20,
    &CITIZEN_CMP20,
    &GENERICO_POS58,
    &GENERICO_POS80,
];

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
    guilhotina: true,
    gaveta: true,
    bip: ComandoDoBip::EscParenteses,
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
    guilhotina: true,
    gaveta: true,
    bip: ComandoDoBip::EscParenteses,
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
    guilhotina: true,
    gaveta: true,
    bip: ComandoDoBip::EscParenteses,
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

/// Do manual técnico, revisão 1.00 de 2014. É portátil: não tem guilhotina nem gaveta.
pub static CITIZEN_CMP20: Modelo = Modelo {
    nome: "Citizen CMP-20",
    fabricante: "CITIZEN",
    chave: "citizen-cmp-20",
    // 58 mm.
    papel: 464,
    // Estimativa, a mesma da i9: o manual não diz onde fica a serrilha.
    ate_guilhotina: 96,
    // 1/6 de polegada.
    altura_da_linha: 34,
    // 40 mm/s, metade da máxima do manual.
    velocidade: 320,
    guilhotina: false,
    gaveta: false,
    bip: ComandoDoBip::Nenhum,
    // O manual não traz o `GS I`: os números da i9, sem a guilhotina.
    identidade: [0x20, 0x00, 0x01],
    conjuntos: &[Conjunto {
        protocolo: Protocolo::EscPos,
        // 48 mm: 32 colunas na fonte A e 42 na B.
        impressao: 384,
        fontes: [Fonte::A, Fonte::B],
        // O manual lista 21 páginas, mas não os números. Estes são os do perfil genérico do
        // escpos_buffer, que tem quase as mesmas páginas. Faltam a japonesa, a árabe, a hebraica,
        // a grega, a turca, a Mazovia e as da Europa Oriental.
        paginas: &[
            (0, Pagina::Tabela(pagina::PC437)),
            (2, Pagina::Tabela(pagina::PC850)),
            (3, Pagina::Tabela(pagina::PC860)),
            (4, Pagina::Tabela(pagina::PC863)),
            (5, Pagina::Tabela(pagina::PC865)),
            (6, Pagina::Tabela(pagina::WPC1252)),
            (7, Pagina::Tabela(pagina::PC866)),
            (8, Pagina::Tabela(pagina::PC852)),
            (9, Pagina::Tabela(pagina::PC858)),
        ],
        altura_das_barras: 162,
        legenda_acima: false,
        // Avança de ponto em ponto, e não tem o `GS P`.
        meio_ponto: false,
    }],
};

/// A POS-58 genérica é a Dehan POS-58A, do manual do usuário (PD02-058): sem guilhotina e sem bip.
pub static GENERICO_POS58: Modelo = Modelo {
    nome: "Genérico POS-58",
    fabricante: "Genérico",
    chave: "generico-pos-58",
    papel: 464,
    // Estimativa, a mesma da i9: o manual não diz onde fica a serrilha.
    ate_guilhotina: 96,
    // A do `ESC 2`.
    altura_da_linha: 30,
    // 45 mm/s, metade da máxima do manual.
    velocidade: 360,
    guilhotina: false,
    gaveta: true,
    bip: ComandoDoBip::Nenhum,
    // O manual não traz o `GS I`: os números da i9, sem a guilhotina.
    identidade: [0x20, 0x00, 0x01],
    conjuntos: &[Conjunto {
        protocolo: Protocolo::EscPos,
        // 48 mm: 32 colunas na fonte A e 48 na menor, de 8×16.
        impressao: 384,
        fontes: [Fonte::A, Fonte::E],
        // Numeração própria. Faltam a 857 (3), a 861 (5) e a 862 (8).
        paginas: &[
            (0, Pagina::Tabela(pagina::PC437)),
            (1, Pagina::Tabela(pagina::PC850)),
            (2, Pagina::Tabela(pagina::PC852)),
            (4, Pagina::Tabela(pagina::PC860)),
            (6, Pagina::Tabela(pagina::PC863)),
            (7, Pagina::Tabela(pagina::PC858)),
        ],
        altura_das_barras: 50,
        legenda_acima: false,
        meio_ponto: false,
    }],
};

/// A POS-80 genérica segue o manual de comandos da família POS-80XX, a mesma da Elgin i8.
pub static GENERICO_POS80: Modelo = Modelo {
    nome: "Genérico POS-80",
    fabricante: "Genérico",
    chave: "generico-pos-80",
    papel: 640,
    // Estimativa, a mesma da i9: o manual não informa.
    ate_guilhotina: 96,
    // 1/6 de polegada, a do manual.
    altura_da_linha: 34,
    // 150 mm/s, a da i9: o manual não informa.
    velocidade: 1_200,
    guilhotina: true,
    gaveta: true,
    bip: ComandoDoBip::EscB,
    // O manual não traz o `GS I`: os números da i9.
    identidade: [0x20, 0x02, 0x01],
    conjuntos: &[Conjunto {
        protocolo: Protocolo::EscPos,
        // 72 mm: 48 colunas na fonte A e 64 na B. O manual dá 512 pontos, a largura da TM-T88 da
        // Epson, de onde o texto dele foi copiado.
        impressao: 576,
        fontes: [Fonte::A, Fonte::B],
        // A numeração da Epson. Faltam a japonesa, a da Europa Ocidental (6), a grega, a hebraica,
        // a 755, as iranianas e a letã.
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
        // O manual dá a unidade da TM-T88, 1/360 de polegada, que não cabe numa cabeça de 203 dpi.
        meio_ponto: false,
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

/// O modelo pelo nome, como se digita na linha de comando: sem diferença de maiúsculas, acentos,
/// espaços e hífens, e o fabricante pode faltar. "MP4200TH" é a Bematech MP-4200 TH.
pub fn procurar(pedido: &str) -> Result<&'static Modelo, String> {
    let pedido_simples = simplificar(pedido);
    let nomes = |modelos: &[&Modelo]| {
        let nomes: Vec<_> = modelos.iter().map(|m| m.nome).collect();
        nomes.join(", ")
    };
    let todos = || format!("Os modelos: {}.", nomes(&MODELOS));
    if pedido_simples.is_empty() {
        return Err(format!("Falta o nome do modelo. {}", todos()));
    }
    let achados: Vec<&'static Modelo> = MODELOS
        .into_iter()
        .filter(|m| {
            [m.nome, m.chave]
                .iter()
                .any(|n| simplificar(n).contains(&pedido_simples))
        })
        .collect();
    // O nome inteiro, com ou sem o fabricante, vale mais que um pedaço dele: "TM-T20" não seria
    // a mesma que uma "TM-T20X".
    let inteiros: Vec<&'static Modelo> = achados
        .iter()
        .copied()
        .filter(|m| {
            let sem_fabricante = m.nome.split_once(' ').map_or(m.nome, |(_, modelo)| modelo);
            [m.nome, m.chave, sem_fabricante]
                .iter()
                .any(|n| simplificar(n) == pedido_simples)
        })
        .collect();
    match (achados.as_slice(), inteiros.as_slice()) {
        ([modelo], _) | (_, [modelo]) => Ok(modelo),
        ([], _) => Err(format!("Não há o modelo \"{pedido}\". {}", todos())),
        _ => Err(format!(
            "\"{pedido}\" serve para mais de um modelo: {}.",
            nomes(&achados)
        )),
    }
}

/// Só as letras, sem acento e minúsculas, e os números.
fn simplificar(texto: &str) -> String {
    texto
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            _ => c,
        })
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_impressao_cabe_no_papel() {
        for modelo in MODELOS {
            assert_eq!(modelo.papel % 8, 0, "{} pontos por byte", modelo.nome);
            for conjunto in modelo.conjuntos {
                assert!(conjunto.impressao <= modelo.papel);
                assert_eq!(conjunto.impressao % 2, 0, "centralizada em pontos inteiros");
            }
        }
    }

    #[test]
    fn acha_o_modelo_pelo_nome() {
        for modelo in MODELOS {
            assert_eq!(procurar(modelo.nome), Ok(modelo));
            assert_eq!(procurar(modelo.chave), Ok(modelo));
        }
        for (pedido, modelo) in [
            ("MP-4200 TH", &BEMATECH_MP4200_TH),
            ("MP4200TH", &BEMATECH_MP4200_TH),
            ("mp4200", &BEMATECH_MP4200_TH),
            ("Bematech", &BEMATECH_MP4200_TH),
            ("i9", &ELGIN_I9),
            ("tm-t20", &EPSON_TM_T20),
            ("CMP20", &CITIZEN_CMP20),
            ("POS-58", &GENERICO_POS58),
            ("generico pos80", &GENERICO_POS80),
            ("  Genérico  POS-80 ", &GENERICO_POS80),
        ] {
            assert_eq!(procurar(pedido), Ok(modelo), "{pedido}");
        }
    }

    #[test]
    fn o_nome_que_nao_e_de_um_so_modelo() {
        let mais_de_um = procurar("POS").unwrap_err();
        assert!(
            mais_de_um.contains("Genérico POS-58, Genérico POS-80"),
            "{mais_de_um}"
        );
        assert!(
            procurar("20")
                .unwrap_err()
                .contains("Epson TM-T20, Citizen CMP-20")
        );
        let nenhum = procurar("TM-T88").unwrap_err();
        assert!(nenhum.contains("Não há o modelo \"TM-T88\""), "{nenhum}");
        assert!(nenhum.contains("Elgin i9, Bematech MP-4200 TH"), "{nenhum}");
        assert!(procurar(" - ").unwrap_err().starts_with("Falta o nome"));
    }
}
