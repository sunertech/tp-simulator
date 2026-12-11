//! O que muda de uma impressora para outra.

use crate::pagina;

/// Medidas em pontos de impressão. A 203 dpi, 8 pontos são 1 mm.
pub struct Modelo {
    pub nome: &'static str,
    /// Largura do papel.
    pub papel: usize,
    /// Largura que a cabeça imprime, centralizada no papel.
    pub impressao: usize,
    /// Quanto o papel anda da cabeça até a guilhotina.
    pub ate_guilhotina: usize,
    /// Quanto o papel anda ao avançar uma linha.
    pub altura_da_linha: usize,
    /// Quantas linhas de pontos imprime por segundo.
    pub velocidade: usize,
    /// Os códigos de página, com o número que cada um tem no `ESC t`. O primeiro é o padrão.
    pub paginas: &'static [(u8, &'static str)],
}

pub const ELGIN_I9: Modelo = Modelo {
    nome: "Elgin i9",
    papel: 640,
    impressao: 576,
    // Estimativa (12 mm): o manual não informa. Medir em uma i9.
    ate_guilhotina: 96,
    // Estimativa (3,75 mm, o mais comum): também não consta no manual.
    altura_da_linha: 30,
    // 150 mm/s, uma estimativa: 300 mm/s é o máximo no manual, que não se alcança em um cupom curto.
    velocidade: 1_200,
    // Faltam a japonesa, as tailandesas e a árabe. Os números são os da Epson, porque o manual os
    // omite e lista as páginas na mesma ordem.
    paginas: &[
        (0, pagina::PC437),
        (2, pagina::PC850),
        (3, pagina::PC860),
        (4, pagina::PC863),
        (5, pagina::PC865),
        (16, pagina::WPC1252),
        (18, pagina::PC852),
        (19, pagina::PC858),
    ],
};
