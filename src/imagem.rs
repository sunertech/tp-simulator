//! Uma imagem em pontos.

#[derive(Clone, Debug, PartialEq)]
pub struct Imagem {
    /// Em pontos.
    pub largura: usize,
    /// Cada linha ocupa bytes inteiros, 8 pontos por byte, com o da esquerda no bit mais alto.
    pontos: Vec<u8>,
}

impl Imagem {
    pub fn em_linhas(largura: usize, pontos: &[u8]) -> Self {
        Imagem {
            largura: largura.max(1),
            pontos: pontos.to_vec(),
        }
    }

    /// A partir de colunas com tantos bytes, com o ponto de cima no bit mais alto.
    pub fn em_colunas(altura: usize, colunas: &[u8]) -> Self {
        let altura = altura.max(1);
        let largura = colunas.len().div_ceil(altura).max(1);
        let bytes = largura.div_ceil(8);
        let mut pontos = vec![0; bytes * altura * 8];
        for (x, coluna) in colunas.chunks(altura).enumerate() {
            for y in 0..coluna.len() * 8 {
                if coluna[y / 8] & (0x80 >> (y % 8)) != 0 {
                    pontos[y * bytes + x / 8] |= 0x80 >> (x % 8);
                }
            }
        }
        Imagem { largura, pontos }
    }

    /// Tantas vezes mais larga e mais alta.
    pub fn ampliar(&self, largura: usize, altura: usize) -> Self {
        let mut pontos = Vec::new();
        let nova = self.largura * largura;
        for linha in self.linhas() {
            let mut ampliada = vec![0; nova.div_ceil(8)];
            for x in (0..nova).filter(|x| preto(linha, x / largura)) {
                ampliada[x / 8] |= 0x80 >> (x % 8);
            }
            pontos.extend(ampliada.repeat(altura));
        }
        Imagem {
            largura: nova,
            pontos,
        }
    }

    /// As linhas de pontos, de cima para baixo.
    pub fn linhas(&self) -> impl DoubleEndedIterator<Item = &[u8]> {
        self.pontos.chunks(self.largura.div_ceil(8))
    }
}

/// Se o ponto desta linha é preto.
pub fn preto(linha: &[u8], x: usize) -> bool {
    let byte = linha.get(x / 8).copied().unwrap_or(0);
    byte & (0x80 >> (x % 8)) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colunas_viram_linhas() {
        // Duas colunas de 16 pontos: a primeira toda preta, a segunda só em cima e embaixo.
        let imagem = Imagem::em_colunas(2, &[0xFF, 0xFF, 0x80, 0x01]);
        let mut esperado = vec![0x80; 16];
        (esperado[0], esperado[15]) = (0xC0, 0xC0);
        assert_eq!(imagem, Imagem::em_linhas(2, &esperado));
    }

    #[test]
    fn amplia() {
        let imagem = Imagem::em_linhas(8, &[0b1010_0000, 0b0000_0001]);
        let grande = Imagem::em_linhas(
            16,
            &[
                0b1100_1100,
                0,
                0b1100_1100,
                0,
                0b1100_1100,
                0,
                0,
                0b11,
                0,
                0b11,
                0,
                0b11,
            ],
        );
        assert_eq!(imagem.ampliar(2, 3), grande);
    }
}
