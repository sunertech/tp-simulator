//! O que muda de uma impressora para outra.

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
}

pub const ELGIN_I9: Modelo = Modelo {
    nome: "Elgin i9",
    papel: 640,
    impressao: 576,
    // Estimativa (12 mm): o manual não informa. Medir em uma i9.
    ate_guilhotina: 96,
    // Estimativa (3,75 mm, o mais comum): também não consta no manual.
    altura_da_linha: 30,
};
