//! O desenho das letras. A origem das fontes está em `fontes/LEIAME.md`.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::escpos::Fonte;

static A: LazyLock<Desenho> =
    LazyLock::new(|| ler(include_str!("../fontes/ter-u24b.bdf"), 24, 0, 0));
static B: LazyLock<Desenho> = LazyLock::new(|| ler(include_str!("../fontes/9x17.bdf"), 18, 0, 0));
// A mesma letra da A, com um ponto livre de cada lado.
static C: LazyLock<Desenho> =
    LazyLock::new(|| ler(include_str!("../fontes/ter-u24b.bdf"), 28, 1, 0));
// 22 linhas de pontos, embaixo, nas 24 da letra.
static D: LazyLock<Desenho> =
    LazyLock::new(|| ler(include_str!("../fontes/ter-u22b.bdf"), 21, 0, 2));
static E: LazyLock<Desenho> =
    LazyLock::new(|| ler(include_str!("../fontes/ter-u16b.bdf"), 16, 0, 0));

pub struct Desenho {
    /// Até onde a letra pode ter pontos.
    pub largura: usize,
    /// O espaço que cada letra ocupa na linha, em meios pontos: a fonte D tem 10,5 pontos.
    pub meios: usize,
    /// As linhas de pontos de cada letra, de cima para baixo. O ponto da esquerda é o bit mais alto.
    letras: HashMap<char, Vec<u16>>,
}

impl Desenho {
    pub fn de(fonte: Fonte) -> &'static Self {
        match fonte {
            Fonte::A => &A,
            Fonte::B => &B,
            Fonte::C => &C,
            Fonte::D => &D,
            Fonte::E => &E,
        }
    }

    pub fn letra(&self, letra: char) -> &[u16] {
        self.letras.get(&letra).unwrap_or(&self.letras[&' '])
    }

    /// A altura das letras.
    pub fn altura(&self) -> usize {
        self.letra(' ').len()
    }
}

/// Lê um arquivo BDF em que todas as letras ocupam a célula inteira. Cada uma vai tantos pontos para
/// a direita e ganha tantas linhas em branco em cima.
fn ler(bdf: &str, meios: usize, direita: u32, acima: usize) -> Desenho {
    let mut letras = HashMap::new();
    for bloco in bdf.split("ENCODING ").skip(1) {
        let codigo = bloco.lines().next().and_then(|l| l.parse().ok());
        let pontos = bloco
            .lines()
            .skip_while(|l| *l != "BITMAP")
            .skip(1)
            // Uma letra de até 8 pontos de largura tem um byte por linha.
            .map_while(|l| Some(u16::from_str_radix(l, 16).ok()? << (16 - 4 * l.len().min(4))));
        if let Some(letra) = codigo.and_then(char::from_u32) {
            let linhas = std::iter::repeat_n(0, acima).chain(pontos.map(|p| p >> direita));
            letras.insert(letra, linhas.collect());
        }
    }
    let largura = bdf
        .lines()
        .find_map(|l| l.strip_prefix("FONTBOUNDINGBOX "))
        .and_then(|l| l.split(' ').next()?.parse().ok())
        .unwrap_or(0)
        + direita as usize;
    Desenho {
        largura: largura.max(meios.div_ceil(2)),
        meios,
        letras,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modelo::MODELOS;
    use crate::pagina::{self, Pagina};

    #[test]
    fn as_fontes_tem_todas_as_letras_das_impressoras() {
        for (fonte, largura, altura) in [
            (Fonte::A, 12, 24),
            (Fonte::B, 9, 17),
            (Fonte::C, 14, 24),
            (Fonte::D, 11, 24),
            (Fonte::E, 8, 16),
        ] {
            let desenho = Desenho::de(fonte);
            assert_eq!((desenho.largura, desenho.altura()), (largura, altura));
            let conjuntos = MODELOS.iter().flat_map(|m| m.conjuntos);
            for (_, pagina) in conjuntos.flat_map(|c| c.paginas) {
                let Pagina::Tabela(tabela) = pagina else {
                    continue;
                };
                assert_eq!(tabela.chars().count(), 128);
                for byte in 0x20..=0xFF {
                    let letra = pagina::letra(tabela, byte);
                    let pontos = desenho.letras.get(&letra);
                    assert_eq!(pontos.map(Vec::len), Some(altura), "{letra}");
                }
            }
        }
    }

    #[test]
    fn a_fonte_c_e_a_a_com_espaco_dos_lados() {
        let (a, c) = (Desenho::de(Fonte::A), Desenho::de(Fonte::C));
        for letra in ['A', 'g', '─', 'Ç'] {
            let deslocada: Vec<u16> = a.letra(letra).iter().map(|p| p >> 1).collect();
            assert_eq!(c.letra(letra), deslocada);
        }
    }
}
