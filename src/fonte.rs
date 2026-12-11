//! O desenho das letras. A origem das fontes está em `fontes/LEIAME.md`.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::escpos::Fonte;

static A: LazyLock<Desenho> = LazyLock::new(|| ler(include_str!("../fontes/ter-u24b.bdf"), 12));
static B: LazyLock<Desenho> = LazyLock::new(|| ler(include_str!("../fontes/9x17.bdf"), 9));

pub struct Desenho {
    pub largura: usize,
    /// As linhas de pontos de cada letra, de cima para baixo. O ponto da esquerda é o bit mais alto.
    letras: HashMap<char, Vec<u16>>,
}

impl Desenho {
    pub fn de(fonte: Fonte) -> &'static Self {
        match fonte {
            Fonte::A => &A,
            Fonte::B => &B,
        }
    }

    pub fn letra(&self, letra: char) -> &[u16] {
        self.letras.get(&letra).unwrap_or(&self.letras[&' '])
    }
}

/// Lê um arquivo BDF em que todas as letras ocupam a célula inteira.
fn ler(bdf: &str, largura: usize) -> Desenho {
    let mut letras = HashMap::new();
    for bloco in bdf.split("ENCODING ").skip(1) {
        let codigo = bloco.lines().next().and_then(|l| l.parse().ok());
        let pontos = bloco
            .lines()
            .skip_while(|l| *l != "BITMAP")
            .skip(1)
            .map_while(|l| u16::from_str_radix(l, 16).ok());
        if let Some(letra) = codigo.and_then(char::from_u32) {
            letras.insert(letra, pontos.collect());
        }
    }
    Desenho { largura, letras }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modelo::ELGIN_I9;
    use crate::pagina;

    #[test]
    fn as_fontes_tem_todas_as_letras_da_impressora() {
        for (fonte, altura) in [(Fonte::A, 24), (Fonte::B, 17)] {
            let desenho = Desenho::de(fonte);
            for (_, pagina) in ELGIN_I9.paginas {
                assert_eq!(pagina.chars().count(), 128);
                for byte in 0x20..=0xFF {
                    let letra = pagina::letra(pagina, byte);
                    let pontos = desenho.letras.get(&letra);
                    assert_eq!(pontos.map(Vec::len), Some(altura), "{letra}");
                }
            }
        }
    }
}
