//! Códigos de duas dimensões: QR Code e PDF417.

use std::sync::LazyLock;

use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};

/// Os módulos pretos de um código, linha a linha.
pub type Figura = Vec<Vec<bool>>;

#[derive(Debug, PartialEq)]
pub struct Qr {
    /// Largura de cada módulo, em pontos.
    pub modulo: usize,
    /// De 0 (menos) a 3 (mais).
    pub correcao: u8,
    /// A menor versão, de 1 a 40, que o código pode ter. Zero escolhe a que couber.
    pub versao: u8,
    pub dados: Vec<u8>,
}

impl Default for Qr {
    fn default() -> Self {
        Qr {
            modulo: 3,
            correcao: 0,
            versao: 0,
            dados: Vec::new(),
        }
    }
}

impl Qr {
    pub fn gerar(&self) -> Option<Figura> {
        if self.dados.is_empty() {
            return None;
        }
        // Só números, ou só números e maiúsculas, ocupam menos.
        let partes = match str::from_utf8(&self.dados) {
            Ok(texto) => QrSegment::make_segments(texto),
            Err(_) => vec![QrSegment::make_bytes(&self.dados)],
        };
        let correcao = match self.correcao {
            0 => QrCodeEcc::Low,
            1 => QrCodeEcc::Medium,
            2 => QrCodeEcc::Quartile,
            _ => QrCodeEcc::High,
        };
        let menor = Version::new(
            self.versao
                .clamp(Version::MIN.value(), Version::MAX.value()),
        );
        let maior = Version::MAX;
        let qr =
            QrCode::encode_segments_advanced(&partes, correcao, menor, maior, None::<Mask>, false);
        let qr = qr.ok()?;
        let linha = |y| (0..qr.size()).map(|x| qr.get_module(x, y)).collect();
        Some((0..qr.size()).map(linha).collect())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Correcao {
    /// De 0 a 8.
    Nivel(u8),
    /// Décimos da quantidade de dados.
    Proporcao(usize),
}

#[derive(Debug, PartialEq)]
pub struct Pdf417 {
    /// Zero escolhe sozinho.
    pub colunas: usize,
    /// Zero escolhe sozinho.
    pub linhas: usize,
    pub modulo: usize,
    /// Altura de cada linha, em módulos.
    pub altura: usize,
    pub correcao: Correcao,
    pub dados: Vec<u8>,
}

impl Default for Pdf417 {
    fn default() -> Self {
        Pdf417 {
            colunas: 0,
            linhas: 0,
            modulo: 3,
            altura: 3,
            correcao: Correcao::Proporcao(1),
            dados: Vec::new(),
        }
    }
}

impl Pdf417 {
    /// Para caber em tantos pontos de largura.
    pub fn gerar(&self, area: usize) -> Option<Figura> {
        let bytes = match self.dados.len() {
            0 => return None,
            1 => 1,
            n => n / 6 * 5 + n % 6,
        };
        // O primeiro código é a quantidade, e o segundo diz que vêm bytes.
        let dados = 2 + bytes;
        let nivel = match self.correcao {
            Correcao::Nivel(n) => n.min(8),
            Correcao::Proporcao(p) => match (dados * p).div_ceil(10) {
                0..=3 => 1,
                4..=10 => 2,
                11..=20 => 3,
                21..=45 => 4,
                46..=100 => 5,
                101..=200 => 6,
                201..=400 => 7,
                _ => 8,
            },
        };
        let total = dados + (2 << nivel);
        let largura = |colunas| colunas * 17 + 69;
        let linhas = |colunas: usize| total.div_ceil(colunas).max(self.linhas).max(3);
        let cabe = |colunas: usize| {
            let linhas = linhas(colunas);
            largura(colunas) * self.modulo <= area && linhas <= 90 && linhas * colunas <= 928
        };
        let colunas = if self.colunas > 0 {
            Some(self.colunas).filter(|c| *c <= 30 && cabe(*c))
        } else {
            // De preferência, com o dobro da largura na altura.
            let cabem = || (1..=30).filter(|c| cabe(*c));
            let deitado = |c: &usize| largura(*c) >= 2 * linhas(*c) * self.altura;
            cabem().find(deitado).or_else(|| cabem().next_back())
        }?;
        let linhas = linhas(colunas);
        let mut codigos = em_codigos(&self.dados, linhas * colunas - (2 << nivel));
        codigos.extend(correcao(&codigos, 2 << nivel));
        let [l, c, n] = [linhas - 1, colunas - 1, usize::from(nivel)];
        // Nas pontas de cada linha vão as medidas do código, que se alternam a cada três linhas.
        let medidas = [l / 3, n * 3 + l % 3, c];
        let desenhar = |(y, codigos): (usize, &[usize])| {
            let tabela = y % 3;
            let medida = |i: usize| SIMBOLOS[y / 3 * 30 + medidas[i % 3]][tabela];
            let mut linha: Vec<bool> = modulos(0b1_1111_1110_1010_1000, 17).collect();
            linha.extend(modulos(medida(tabela), 17));
            for codigo in codigos {
                linha.extend(modulos(SIMBOLOS[*codigo][tabela], 17));
            }
            linha.extend(modulos(medida(tabela + 2), 17));
            linha.extend(modulos(0b11_1111_1010_0010_1001, 18));
            linha
        };
        Some(codigos.chunks(colunas).enumerate().map(desenhar).collect())
    }
}

/// Os símbolos do PDF417, 17 módulos cada. Cada linha do código usa uma das três colunas.
static SIMBOLOS: LazyLock<Vec<[u32; 3]>> = LazyLock::new(|| {
    let simbolo = |s: &str| 0x10000 | u32::from_str_radix(s, 16).expect("hexadecimal");
    let linhas = include_str!("../fontes/pdf417.txt").lines();
    linhas
        .map(|linha| {
            let mut simbolos = linha.split(' ').map(simbolo);
            std::array::from_fn(|_| simbolos.next().expect("três símbolos"))
        })
        .collect()
});

fn modulos(bits: u32, quantos: u32) -> impl Iterator<Item = bool> {
    (0..quantos).rev().map(move |i| bits >> i & 1 != 0)
}

/// Os bytes em códigos de 0 a 928, completados até esta quantidade.
fn em_codigos(dados: &[u8], quantidade: usize) -> Vec<usize> {
    let seis = dados.len().is_multiple_of(6);
    let mut codigos = vec![quantidade, if seis { 924 } else { 901 }];
    // De seis em seis bytes, cabem em cinco códigos.
    let (grupos, resto) = dados.as_chunks::<6>();
    for grupo in grupos {
        let numero = grupo.iter().fold(0, |n, b| n << 8 | usize::from(*b));
        codigos.extend((0..5).rev().map(|i| numero / 900_usize.pow(i) % 900));
    }
    codigos.extend(resto.iter().map(|b| usize::from(*b)));
    codigos.resize(quantidade, 900);
    codigos
}

/// Os códigos de correção de erros, de Reed-Solomon.
fn correcao(codigos: &[usize], quantidade: usize) -> Vec<usize> {
    const PRIMO: usize = 929;
    // O polinômio (x - 3)(x - 3²)..., do maior expoente para o menor.
    let mut gerador = vec![0; quantidade + 1];
    gerador[0] = 1;
    let mut raiz = 1;
    for grau in 1..=quantidade {
        raiz = raiz * 3 % PRIMO;
        for i in (1..=grau).rev() {
            gerador[i] = (gerador[i] + (PRIMO - raiz) * gerador[i - 1]) % PRIMO;
        }
    }
    let mut resto = vec![0; quantidade];
    for codigo in codigos {
        let fator = (codigo + resto[0]) % PRIMO;
        resto.rotate_left(1);
        resto[quantidade - 1] = 0;
        for (r, g) in resto.iter_mut().zip(&gerador[1..]) {
            *r = (*r + (PRIMO - g) * fator) % PRIMO;
        }
    }
    resto.iter().map(|r| (PRIMO - r) % PRIMO).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qr(dados: &[u8], correcao: u8) -> Option<Figura> {
        let dados = dados.to_vec();
        Qr {
            correcao,
            dados,
            ..Qr::default()
        }
        .gerar()
    }

    #[test]
    fn o_qr_cresce_com_os_dados_e_a_correcao() {
        assert_eq!(qr(b"", 0), None);
        assert_eq!(qr(b"12345", 0).unwrap().len(), 21);
        assert_eq!(qr(b"https://exemplo.com.br", 0).unwrap().len(), 25);
        assert_eq!(qr(b"https://exemplo.com.br", 3).unwrap().len(), 29);
        assert_eq!(qr(b"a\xE7\xE3o", 0).unwrap().len(), 21);
        assert_eq!(qr(&[b'x'; 2_953], 0).unwrap().len(), 177);
        assert_eq!(qr(&[b'x'; 2_954], 0), None);
        // Com versão mínima, cresce mesmo com poucos dados: a versão 3 tem 29 módulos.
        let versao_3 = Qr {
            versao: 3,
            dados: b"12345".into(),
            ..Qr::default()
        };
        assert_eq!(versao_3.gerar().unwrap().len(), 29);
    }

    #[test]
    fn o_pdf417_cabe_na_largura() {
        for tamanho in 1..1_300 {
            let mut pdf417 = Pdf417 {
                dados: vec![b'x'; tamanho],
                ..Pdf417::default()
            };
            for (colunas, nivel) in [(0, 0), (0, 8), (1, 2), (5, 4), (30, 8)] {
                pdf417.colunas = colunas;
                pdf417.correcao = Correcao::Nivel(nivel);
                pdf417.modulo = 1 + tamanho % 3;
                if let Some(figura) = pdf417.gerar(576) {
                    assert!((3..=90).contains(&figura.len()));
                    assert!(figura[0].len() * pdf417.modulo <= 576);
                }
            }
        }
        let grande = Pdf417 {
            dados: vec![b'x'; 60_000],
            ..Pdf417::default()
        };
        assert_eq!(grande.gerar(576), None);
    }

    /// Os valores esperados vêm dos testes da biblioteca de onde saiu a tabela.
    #[test]
    fn correcao_de_erros_do_pdf417() {
        let codigos = [
            16, 902, 1, 278, 827, 900, 295, 902, 2, 326, 823, 544, 900, 149, 900, 900,
        ];
        assert_eq!(correcao(&codigos, 2), [156, 765]);
        assert_eq!(correcao(&codigos, 4), [168, 875, 63, 355]);
        assert_eq!(
            correcao(&codigos, 8),
            [628, 715, 393, 299, 863, 601, 169, 708]
        );
    }

    /// A referência foi impressa e lida por outro programa, o zxing.
    #[test]
    fn desenha_o_pdf417() {
        let pdf417 = Pdf417 {
            colunas: 2,
            correcao: Correcao::Nivel(1),
            dados: b"Cupom 42".into(),
            ..Pdf417::default()
        };
        let em_texto = |linha: &Vec<bool>| -> String {
            let numero = linha.iter().fold(0, |n, preto| n << 1 | u128::from(*preto));
            format!("{numero:026X}")
        };
        let figura = pdf417.gerar(576).unwrap();
        let linhas: Vec<String> = figura.iter().map(em_texto).collect();
        assert_eq!(
            linhas,
            [
                "7FAA3EAF9A83082117ABC3FA29",
                "7FAA3EA614FB0AF207A903FA29",
                "7FAA3ABF1993CE9FB6A7C3FA29",
                "7FAA35E7D73EEA660579E3FA29",
                "7FAA35C415E10BF587AE73FA29",
                "7FAA3D7A132E098177AF23FA29",
                "7FAA3A77D0890EC2369DE3FA29",
            ]
        );
    }
}
