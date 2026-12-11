//! O que muda de uma impressora para outra.

/// Medidas em pontos de impressão. A 203 dpi, 8 pontos são 1 mm.
pub struct Modelo {
    /// Largura do papel.
    pub papel: usize,
    /// Largura que a cabeça imprime, centralizada no papel.
    pub impressao: usize,
    /// Quanto o papel anda da cabeça até a guilhotina.
    pub ate_guilhotina: usize,
}

pub const ELGIN_I9: Modelo = Modelo {
    papel: 640,
    impressao: 576,
    // Estimativa (12 mm): o manual não informa. Medir em uma i9.
    ate_guilhotina: 96,
};
