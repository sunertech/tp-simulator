//! O papel impresso, em pontos, separado em cupons pelos cortes.

use std::collections::VecDeque;

use crate::modelo::Modelo;

/// Cada trecho vira uma imagem na tela. O último é refeito a cada quadro enquanto imprime, então não
/// pode ser grande.
pub const LINHAS_POR_TRECHO: usize = 80;

/// Uns 300 m de papel e 170 MB de memória. Daí em diante, o mais antigo se perde: sem limite, um
/// único pacote mandando avançar o papel milhares de vezes ocuparia toda a memória.
pub const MAXIMO_DE_TRECHOS: usize = 30_000;

pub struct Papel {
    modelo: &'static Modelo,
    trechos: Vec<Trecho>,
    proximo_id: u64,
    /// O que falta sair da impressora.
    saindo: VecDeque<Conteudo>,
}

pub struct Trecho {
    /// Não muda quando outros trechos entram ou saem.
    pub id: u64,
    /// A largura do papel em que saiu, em pontos.
    pub largura: usize,
    pub conteudo: Conteudo,
}

impl Trecho {
    fn linhas(&self) -> &[u8] {
        match &self.conteudo {
            Conteudo::Linhas(linhas) => linhas,
            Conteudo::Corte { .. } => &[],
        }
    }
}

pub enum Conteudo {
    /// Linhas de pontos, uma depois da outra, 8 pontos por byte.
    Linhas(Vec<u8>),
    /// Com `preso`, foi um corte parcial: um ponto segura os dois cupons. Sem ele, o papel foi
    /// destacado, ou é outro rolo.
    Corte { preso: bool },
}

/// Um cupom inteiro.
pub struct Cupom {
    /// Em pontos.
    pub largura: usize,
    /// Como em [`Conteudo::Linhas`].
    pub linhas: Vec<u8>,
}

impl Papel {
    pub fn novo(modelo: &'static Modelo) -> Self {
        let mut papel = Papel {
            modelo,
            trechos: Vec::new(),
            proximo_id: 0,
            saindo: VecDeque::new(),
        };
        // O papel já vai da cabeça até a guilhotina antes da primeira impressão.
        papel.adicionar(&vec![0; modelo.ate_guilhotina * papel.bytes_por_linha()]);
        papel
    }

    pub fn trechos(&self) -> &[Trecho] {
        &self.trechos
    }

    /// O último cupom com algo impresso ou, com `anteriores`, um de antes dele. Conta também o que
    /// ainda não foi cortado.
    pub fn cupom(&self, anteriores: usize) -> Option<Cupom> {
        let trechos = self.impressos().nth(anteriores)?;
        Some(Cupom {
            // Papel de outra largura começa sempre depois de um corte.
            largura: trechos.first()?.largura,
            linhas: trechos.iter().flat_map(Trecho::linhas).copied().collect(),
        })
    }

    /// Quantos cupons têm algo impresso.
    pub fn cupons(&self) -> usize {
        self.impressos().count()
    }

    /// Os cupons com algo impresso, do mais novo ao mais antigo.
    fn impressos(&self) -> impl Iterator<Item = &[Trecho]> {
        self.trechos
            .rsplit(|t| matches!(t.conteudo, Conteudo::Corte { .. }))
            .filter(|cupom| cupom.iter().flat_map(Trecho::linhas).any(|b| *b != 0))
    }

    fn bytes_por_linha(&self) -> usize {
        self.modelo.papel / 8
    }

    /// Imprime uma linha, com estes pontos pretos, contados da borda esquerda do papel. Os que
    /// passam da largura se perdem.
    pub fn imprimir(&mut self, pretos: impl Iterator<Item = usize>) {
        let mut linha = vec![0; self.bytes_por_linha()];
        for x in pretos.filter(|x| *x < self.modelo.papel) {
            linha[x / 8] |= 0x80 >> (x % 8);
        }
        self.sair(linha);
    }

    pub fn avancar(&mut self, linhas: usize) {
        self.sair(vec![0; linhas * self.bytes_por_linha()]);
    }

    /// Outra impressora. Com papel de outra largura, é outro rolo, que começa separado do de antes.
    pub fn trocar_modelo(&mut self, modelo: &'static Modelo) {
        let outro_rolo = modelo.papel != self.modelo.papel;
        self.modelo = modelo;
        if !outro_rolo {
            return;
        }
        match self.trechos.last_mut().map(|t| &mut t.conteudo) {
            Some(Conteudo::Corte { preso }) => *preso = false,
            Some(_) => self.novo_trecho(Conteudo::Corte { preso: false }),
            None => {}
        }
        self.adicionar(&vec![0; modelo.ate_guilhotina * self.bytes_por_linha()]);
    }

    /// Corta onde a guilhotina está, sem avançar. Sem guilhotina, é onde se destaca o papel.
    pub fn cortar(&mut self) {
        let preso = self.modelo.guilhotina;
        self.saindo.push_back(Conteudo::Corte { preso });
    }

    /// Se ainda falta papel sair.
    pub fn andando(&self) -> bool {
        !self.saindo.is_empty()
    }

    /// Desiste do que falta sair.
    pub fn parar(&mut self) {
        self.saindo.clear();
    }

    /// O papel sai, no máximo, por tantas linhas. Devolve quantas saíram.
    pub fn andar(&mut self, maximo: usize) -> usize {
        let largura = self.bytes_por_linha();
        let mut andou = 0;
        while andou < maximo
            && let Some(conteudo) = self.saindo.pop_front()
        {
            match conteudo {
                Conteudo::Linhas(mut linhas) => {
                    let cabe = (maximo - andou).saturating_mul(largura);
                    let depois = linhas.split_off(linhas.len().min(cabe));
                    self.adicionar(&linhas);
                    andou += linhas.len() / largura;
                    if !depois.is_empty() {
                        self.saindo.push_front(Conteudo::Linhas(depois));
                    }
                }
                Conteudo::Corte { preso } => self.guilhotina(preso),
            }
        }
        andou
    }

    fn sair(&mut self, mut linhas: Vec<u8>) {
        match self.saindo.back_mut() {
            Some(Conteudo::Linhas(l)) => l.append(&mut linhas),
            _ => self.saindo.push_back(Conteudo::Linhas(linhas)),
        }
    }

    fn guilhotina(&mut self, preso: bool) {
        // O papel entre a cabeça e a guilhotina fica preso ao próximo cupom.
        let resto = self.tirar_do_fim(self.modelo.ate_guilhotina);
        if matches!(self.trechos.last(), Some(t) if matches!(t.conteudo, Conteudo::Linhas(_))) {
            self.novo_trecho(Conteudo::Corte { preso });
        }
        self.adicionar(&resto);
    }

    fn novo_trecho(&mut self, conteudo: Conteudo) {
        if self.trechos.len() == MAXIMO_DE_TRECHOS {
            self.trechos.drain(..MAXIMO_DE_TRECHOS / 10);
        }
        self.trechos.push(Trecho {
            id: self.proximo_id,
            largura: self.modelo.papel,
            conteudo,
        });
        self.proximo_id += 1;
    }

    fn adicionar(&mut self, mut linhas: &[u8]) {
        let cheio = LINHAS_POR_TRECHO * self.bytes_por_linha();
        let largura = self.modelo.papel;
        while !linhas.is_empty() {
            match self.trechos.last_mut() {
                Some(Trecho {
                    conteudo: Conteudo::Linhas(l),
                    largura: deste,
                    ..
                }) if l.len() < cheio && *deste == largura => {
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
        let largura = self.modelo.papel;
        while tiradas.len() < total {
            let Some(Trecho {
                conteudo: Conteudo::Linhas(l),
                largura: deste,
                ..
            }) = self.trechos.last_mut()
            else {
                break;
            };
            if *deste != largura {
                break;
            }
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
    use crate::modelo::ELGIN_I9;

    #[test]
    fn acha_os_cupons_impressos_do_mais_novo_ao_mais_antigo() {
        let mut papel = Papel::novo(&ELGIN_I9);
        assert_eq!(papel.cupons(), 0);
        assert!(papel.cupom(0).is_none(), "só tem papel em branco");
        for x in [0, 8] {
            papel.imprimir([x].into_iter());
            // Mais que um trecho.
            papel.avancar(LINHAS_POR_TRECHO * 2 + ELGIN_I9.ate_guilhotina);
            papel.cortar();
        }
        papel.andar(usize::MAX);
        assert_eq!(papel.cupons(), 2, "o papel depois do corte está em branco");
        let coluna = |anteriores| {
            let cupom = papel.cupom(anteriores).unwrap();
            assert_eq!(cupom.largura, ELGIN_I9.papel);
            assert_eq!(cupom.linhas.len() % (cupom.largura / 8), 0);
            assert!(cupom.linhas.len() / (cupom.largura / 8) > LINHAS_POR_TRECHO * 2);
            cupom.linhas.iter().position(|b| *b != 0).unwrap() % (cupom.largura / 8)
        };
        assert_eq!((coluna(0), coluna(1)), (1, 0));
        assert!(papel.cupom(2).is_none());
        // O que ainda não foi cortado também conta.
        papel.imprimir([16].into_iter());
        papel.andar(usize::MAX);
        assert_eq!(papel.cupons(), 3);
    }
}
