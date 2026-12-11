//! O papel impresso, em pontos, separado em cupons pelos cortes.

use crate::escpos::{Alinhamento, Comando};
use crate::modelo::Modelo;

/// Cada trecho vira uma imagem na tela, então não pode ser grande demais.
const LINHAS_POR_TRECHO: usize = 240;

pub struct Papel {
    modelo: &'static Modelo,
    alinhamento: Alinhamento,
    trechos: Vec<Trecho>,
    proximo_id: u64,
}

pub struct Trecho {
    /// Não muda quando outros trechos entram ou saem.
    pub id: u64,
    pub conteudo: Conteudo,
}

pub enum Conteudo {
    /// Linhas de pontos, uma depois da outra, 8 pontos por byte.
    Linhas(Vec<u8>),
    Corte,
}

impl Papel {
    pub fn novo(modelo: &'static Modelo) -> Self {
        let mut papel = Papel {
            modelo,
            alinhamento: Alinhamento::default(),
            trechos: Vec::new(),
            proximo_id: 0,
        };
        // O papel já vai da cabeça até a guilhotina antes da primeira impressão.
        papel.avancar(modelo.ate_guilhotina);
        papel
    }

    pub fn modelo(&self) -> &'static Modelo {
        self.modelo
    }

    pub fn trechos(&self) -> &[Trecho] {
        &self.trechos
    }

    pub fn executar(&mut self, comando: Comando) {
        match comando {
            Comando::Linha {
                pontos,
                largura_dupla,
            } => self.imprimir(&pontos, largura_dupla),
            Comando::Alinhar(alinhamento) => self.alinhamento = alinhamento,
            Comando::Reiniciar => self.alinhamento = Alinhamento::default(),
            Comando::Cortar => self.cortar(),
            Comando::AvancarECortar(pontos) => {
                self.avancar(self.modelo.ate_guilhotina + pontos);
                self.cortar();
            }
            Comando::Texto(n) => eprintln!("{n} bytes de texto ignorados (só na etapa 3)"),
            Comando::Ignorado(c) => eprintln!("comando ignorado: {c:02X?}"),
        }
    }

    pub fn avancar_linha(&mut self) {
        self.avancar(self.modelo.altura_da_linha);
    }

    fn bytes_por_linha(&self) -> usize {
        self.modelo.impressao / 8
    }

    fn imprimir(&mut self, pontos: &[u8], largura_dupla: bool) {
        let escala = if largura_dupla { 2 } else { 1 };
        let largura = self.modelo.impressao;
        // O que passa da largura da cabeça se perde.
        let usada = (pontos.len() * 8 * escala).min(largura);
        let inicio = match self.alinhamento {
            Alinhamento::Esquerda => 0,
            Alinhamento::Centro => (largura - usada) / 2,
            Alinhamento::Direita => largura - usada,
        };
        let mut linha = vec![0; self.bytes_por_linha()];
        for x in 0..usada {
            let (de, para) = (x / escala, inicio + x);
            if pontos[de / 8] & (0x80 >> (de % 8)) != 0 {
                linha[para / 8] |= 0x80 >> (para % 8);
            }
        }
        self.adicionar(&linha);
    }

    fn avancar(&mut self, linhas: usize) {
        self.adicionar(&vec![0; linhas * self.bytes_por_linha()]);
    }

    fn cortar(&mut self) {
        // O papel entre a cabeça e a guilhotina fica preso ao próximo cupom.
        let resto = self.tirar_do_fim(self.modelo.ate_guilhotina);
        if matches!(self.trechos.last(), Some(t) if matches!(t.conteudo, Conteudo::Linhas(_))) {
            self.novo_trecho(Conteudo::Corte);
        }
        self.adicionar(&resto);
    }

    fn novo_trecho(&mut self, conteudo: Conteudo) {
        self.trechos.push(Trecho {
            id: self.proximo_id,
            conteudo,
        });
        self.proximo_id += 1;
    }

    fn adicionar(&mut self, mut linhas: &[u8]) {
        let cheio = LINHAS_POR_TRECHO * self.bytes_por_linha();
        while !linhas.is_empty() {
            match self.trechos.last_mut().map(|t| &mut t.conteudo) {
                Some(Conteudo::Linhas(l)) if l.len() < cheio => {
                    let (agora, depois) = linhas.split_at(linhas.len().min(cheio - l.len()));
                    l.extend_from_slice(agora);
                    linhas = depois;
                }
                _ => self.novo_trecho(Conteudo::Linhas(Vec::new())),
            }
        }
    }

    /// Tira as últimas linhas do cupom atual.
    fn tirar_do_fim(&mut self, linhas: usize) -> Vec<u8> {
        let total = linhas * self.bytes_por_linha();
        let mut tiradas = Vec::new();
        while tiradas.len() < total {
            let Some(Conteudo::Linhas(l)) = self.trechos.last_mut().map(|t| &mut t.conteudo) else {
                break;
            };
            let mut parte = l.split_off(l.len().saturating_sub(total - tiradas.len()));
            if l.is_empty() {
                self.trechos.pop();
            }
            parte.append(&mut tiradas);
            tiradas = parte;
        }
        tiradas
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escpos::Interpretador;
    use crate::modelo::ELGIN_I9;

    const PADRAO: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/padrao.bin");
    const SEM_CORTE: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/sem-corte.bin");
    const LARGURA: usize = 72;
    const ATE_GUILHOTINA: usize = ELGIN_I9.ate_guilhotina;

    fn imprimir(bytes: &[u8]) -> Papel {
        let mut papel = Papel::novo(&ELGIN_I9);
        for comando in Interpretador::default().receber(bytes) {
            papel.executar(comando);
        }
        papel
    }

    /// Os pontos de cada cupom, do mais antigo ao que ainda não foi cortado.
    fn cupons(papel: &Papel) -> Vec<Vec<u8>> {
        let mut cupons = vec![Vec::new()];
        for trecho in papel.trechos() {
            match &trecho.conteudo {
                Conteudo::Linhas(l) => cupons.last_mut().unwrap().extend_from_slice(l),
                Conteudo::Corte => cupons.push(Vec::new()),
            }
        }
        cupons
    }

    fn em_branco(linhas: usize) -> Vec<u8> {
        vec![0; linhas * LARGURA]
    }

    /// Monta a imagem esperada lendo o arquivo do driver sem passar pelo interpretador.
    fn pontos_do_driver(mut bytes: &[u8]) -> Vec<u8> {
        let mut imagem = Vec::new();
        while let [0x1D, b'v', b'0', 0, largura, 0, altura, 0, resto @ ..] = bytes {
            let (largura, altura) = (usize::from(*largura), usize::from(*altura));
            let (dados, depois) = resto.split_at(largura * altura);
            for linha in dados.chunks(largura) {
                imagem.extend_from_slice(linha);
                imagem.resize(imagem.len() + LARGURA - largura, 0);
            }
            bytes = depois;
        }
        imagem
    }

    #[test]
    fn imprime_exatamente_os_pontos_do_driver() {
        let cupons = cupons(&imprimir(PADRAO));
        let esperado = [em_branco(ATE_GUILHOTINA), pontos_do_driver(PADRAO)].concat();
        assert_eq!(cupons, [esperado, em_branco(ATE_GUILHOTINA)]);
    }

    #[test]
    fn cortar_sem_avancar_deixa_o_fim_no_proximo_cupom() {
        let mut papel = imprimir(SEM_CORTE);
        papel.executar(Comando::Cortar);
        let tudo = [em_branco(ATE_GUILHOTINA), pontos_do_driver(SEM_CORTE)].concat();
        let (antes, depois) = tudo.split_at(tudo.len() - ATE_GUILHOTINA * LARGURA);
        assert_eq!(cupons(&papel), [antes, depois]);
        assert!(depois.iter().any(|b| *b != 0));
    }

    #[test]
    fn cortar_duas_vezes_nao_cria_cupom_vazio() {
        let mut papel = imprimir(PADRAO);
        papel.executar(Comando::Cortar);
        assert_eq!(cupons(&papel).len(), 2);
    }

    #[test]
    fn cupom_longo_se_divide_sem_perder_linhas() {
        let imagem = SEM_CORTE.repeat(20);
        let papel = imprimir(&imagem);
        assert!(papel.trechos().len() > 5);
        for trecho in papel.trechos() {
            let Conteudo::Linhas(l) = &trecho.conteudo else {
                panic!("não houve corte");
            };
            assert!(l.len() <= LINHAS_POR_TRECHO * LARGURA);
        }
        let esperado = [em_branco(ATE_GUILHOTINA), pontos_do_driver(&imagem)].concat();
        assert_eq!(cupons(&papel), [esperado]);

        // O corte acontece no meio de um trecho que já estava cheio.
        let mut papel = papel;
        papel.executar(Comando::Cortar);
        assert_eq!(cupons(&papel).concat(), cupons(&imprimir(&imagem)).concat());
    }

    #[test]
    fn alinha_e_dobra_a_imagem() {
        let linha = |alinhamento, largura_dupla| {
            let mut papel = Papel::novo(&ELGIN_I9);
            papel.executar(Comando::Alinhar(alinhamento));
            papel.executar(Comando::Linha {
                pontos: vec![0b1100_0000, 0b0000_0011],
                largura_dupla,
            });
            cupons(&papel)[0][ATE_GUILHOTINA * LARGURA..].to_vec()
        };
        let com = |pontos: &[(usize, u8)]| {
            let mut linha = em_branco(1);
            for &(i, b) in pontos {
                linha[i] = b;
            }
            linha
        };
        assert_eq!(
            linha(Alinhamento::Esquerda, false),
            com(&[(0, 0xC0), (1, 3)])
        );
        assert_eq!(
            linha(Alinhamento::Centro, false),
            com(&[(35, 0xC0), (36, 3)])
        );
        assert_eq!(
            linha(Alinhamento::Direita, false),
            com(&[(70, 0xC0), (71, 3)])
        );
        assert_eq!(
            linha(Alinhamento::Esquerda, true),
            com(&[(0, 0xF0), (3, 0x0F)])
        );
    }

    #[test]
    fn o_que_passa_da_largura_se_perde() {
        let mut papel = Papel::novo(&ELGIN_I9);
        papel.executar(Comando::Linha {
            pontos: vec![0xFF; 100],
            largura_dupla: true,
        });
        assert_eq!(cupons(&papel)[0][ATE_GUILHOTINA * LARGURA..], [0xFF; 72]);
    }

    /// A porta fica aberta na rede: nada do que chegue pode derrubar o simulador.
    #[test]
    fn bytes_aleatorios_nao_derrubam() {
        let mut semente = 1u32;
        let mut sorteio = || {
            semente = semente.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (semente >> 16) as u8
        };
        let (mut papel, mut interpretador) = (Papel::novo(&ELGIN_I9), Interpretador::default());
        for _ in 0..2_000 {
            let mut bytes: Vec<u8> = (0..40).map(|_| sorteio()).collect();
            let comandos: [&[u8]; 4] = [b"\x1Dv0", b"\x1DV", b"\x1Ba", b"\x1B("];
            let comeco = comandos[usize::from(sorteio()) % comandos.len()];
            bytes.splice(0..0, comeco.iter().copied());
            // Imagens pequenas, para que cheguem a se completar.
            (bytes[4], bytes[5], bytes[7]) = (bytes[4] % 4, 0, 0);
            for comando in interpretador.receber(&bytes) {
                papel.executar(comando);
            }
            interpretador.interromper();
        }
        assert!(papel.trechos().len() > 10);
    }
}
