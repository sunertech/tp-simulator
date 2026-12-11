//! Transforma os bytes recebidos em comandos da impressora.

const DLE: u8 = 0x10;
const ESC: u8 = 0x1B;
const FS: u8 = 0x1C;
const GS: u8 = 0x1D;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Alinhamento {
    #[default]
    Esquerda,
    Centro,
    Direita,
}

#[derive(Debug, PartialEq)]
pub enum Comando {
    /// Uma linha de pontos, 8 por byte, com o da esquerda no bit mais alto.
    Linha {
        pontos: Vec<u8>,
        largura_dupla: bool,
    },
    Alinhar(Alinhamento),
    Reiniciar,
    /// Corta o papel onde a guilhotina está, sem avançar.
    Cortar,
    /// Avança até a guilhotina, mais estes pontos, e corta.
    AvancarECortar(usize),
    /// Quantidade de bytes de texto, que ainda não é impresso.
    Texto(usize),
    /// Comando ainda sem efeito.
    Ignorado(Vec<u8>),
}

/// Os bytes chegam em pedaços, então o comando incompleto fica guardado até o próximo.
#[derive(Default)]
pub struct Interpretador {
    estado: Estado,
}

#[derive(Default)]
enum Estado {
    #[default]
    Livre,
    /// Um comando começou e ainda faltam bytes.
    Comando(Vec<u8>),
    Imagem(Imagem),
    /// Dados de um comando ignorado.
    Pular(usize),
}

impl Interpretador {
    pub fn receber(&mut self, bytes: &[u8]) -> Vec<Comando> {
        let mut saida = Vec::new();
        for &b in bytes {
            self.byte(b, &mut saida);
        }
        saida
    }

    /// Descarta o comando incompleto, para ele não engolir o início do próximo cupom.
    pub fn interromper(&mut self) {
        self.estado = Estado::Livre;
    }

    fn byte(&mut self, b: u8, saida: &mut Vec<Comando>) {
        self.estado = match std::mem::take(&mut self.estado) {
            Estado::Livre if matches!(b, DLE | ESC | FS | GS) => Estado::Comando(vec![b]),
            Estado::Livre => {
                match saida.last_mut() {
                    Some(Comando::Texto(n)) => *n += 1,
                    _ => saida.push(Comando::Texto(1)),
                }
                Estado::Livre
            }
            Estado::Comando(mut c) => {
                c.push(b);
                if completo(&c) {
                    executar(c, saida)
                } else {
                    Estado::Comando(c)
                }
            }
            Estado::Imagem(mut imagem) => {
                imagem.byte(b, saida);
                imagem.continuar()
            }
            Estado::Pular(n) => pular(n - 1),
        };
    }
}

fn pular(n: usize) -> Estado {
    if n == 0 {
        Estado::Livre
    } else {
        Estado::Pular(n)
    }
}

fn completo(c: &[u8]) -> bool {
    match c {
        [GS, b'v'] | [GS, b'V'] | [GS, b'V', 65 | 66] | [ESC, b'a'] => false,
        [GS, b'v', b'0', parametros @ ..] => parametros.len() == 5,
        [ESC, b'p', parametros @ ..] => parametros.len() == 3,
        [ESC | FS | GS, b'(', parametros @ ..] => parametros.len() == 3,
        _ => c.len() > 1,
    }
}

fn executar(c: Vec<u8>, saida: &mut Vec<Comando>) -> Estado {
    let comando = match c[..] {
        [GS, b'v', b'0', modo, xl, xh, yl, yh] => {
            return Imagem {
                modo,
                largura: u16::from_le_bytes([xl, xh]).into(),
                linhas: u16::from_le_bytes([yl, yh]).into(),
                linha: Vec::new(),
                pacote: Pacote::Controle,
            }
            .continuar();
        }
        [GS, b'V', 65 | 66, n] => Comando::AvancarECortar(n.into()),
        [GS, b'V', _] => Comando::Cortar,
        [ESC, b'a', n] => Comando::Alinhar(match n {
            1 | b'1' => Alinhamento::Centro,
            2 | b'2' => Alinhamento::Direita,
            _ => Alinhamento::Esquerda,
        }),
        [ESC, b'@'] => Comando::Reiniciar,
        [_, b'(', _, nl, nh] => {
            saida.push(Comando::Ignorado(c));
            return pular(u16::from_le_bytes([nl, nh]).into());
        }
        _ => Comando::Ignorado(c),
    };
    saida.push(comando);
    Estado::Livre
}

/// Os dados de um `GS v 0`.
struct Imagem {
    modo: u8,
    /// Bytes por linha.
    largura: usize,
    /// Linhas que faltam.
    linhas: usize,
    /// A linha que está chegando.
    linha: Vec<u8>,
    pacote: Pacote,
}

/// Onde estamos na compressão PackBits.
enum Pacote {
    Controle,
    Copiar(usize),
    Repetir(usize),
}

impl Imagem {
    fn continuar(self) -> Estado {
        if self.largura == 0 || self.linhas == 0 {
            Estado::Livre
        } else {
            Estado::Imagem(self)
        }
    }

    /// Modo 32, que só o driver da Elgin usa. O 48 ('0') é o modo normal em ASCII.
    fn comprimida(&self) -> bool {
        self.modo & 0x30 == 0x20
    }

    fn byte(&mut self, b: u8, saida: &mut Vec<Comando>) {
        if !self.comprimida() {
            self.ponto(b, saida);
            return;
        }
        self.pacote = match self.pacote {
            Pacote::Controle => match b {
                0..=127 => Pacote::Copiar(usize::from(b) + 1),
                128 => Pacote::Controle,
                129..=255 => Pacote::Repetir(257 - usize::from(b)),
            },
            Pacote::Copiar(n) => {
                self.ponto(b, saida);
                if n == 1 {
                    Pacote::Controle
                } else {
                    Pacote::Copiar(n - 1)
                }
            }
            Pacote::Repetir(n) => {
                for _ in 0..n {
                    self.ponto(b, saida);
                }
                Pacote::Controle
            }
        };
    }

    fn ponto(&mut self, b: u8, saida: &mut Vec<Comando>) {
        if self.linhas == 0 {
            return;
        }
        self.linha.push(b);
        if self.linha.len() < self.largura {
            return;
        }
        let pontos = std::mem::take(&mut self.linha);
        let largura_dupla = self.modo & 1 != 0;
        if self.modo & 2 != 0 {
            saida.push(Comando::Linha {
                pontos: pontos.clone(),
                largura_dupla,
            });
        }
        saida.push(Comando::Linha {
            pontos,
            largura_dupla,
        });
        self.linhas -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PADRAO: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/padrao.bin");
    const COMPRIMIDO: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/comprimido.bin");
    const GAVETA_E_BIP: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/gaveta-e-bip.bin");

    fn ler(bytes: &[u8]) -> Vec<Comando> {
        Interpretador::default().receber(bytes)
    }

    fn linhas(comandos: &[Comando]) -> Vec<&[u8]> {
        comandos
            .iter()
            .filter_map(|c| match c {
                Comando::Linha { pontos, .. } => Some(pontos.as_slice()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn le_o_que_o_driver_da_i9_envia() {
        let comandos = ler(PADRAO);
        assert_eq!(linhas(&comandos).len(), 18 + 5 + 9 + 10 + 14 + 11 + 23 + 4);
        assert_eq!(comandos.len(), 94 + 1);
        assert_eq!(comandos.last(), Some(&Comando::AvancarECortar(0)));
    }

    #[test]
    fn da_no_mesmo_receber_tudo_junto_ou_byte_a_byte() {
        for amostra in [PADRAO, COMPRIMIDO, GAVETA_E_BIP] {
            let mut interpretador = Interpretador::default();
            let aos_poucos: Vec<_> = amostra
                .iter()
                .flat_map(|b| interpretador.receber(&[*b]))
                .collect();
            assert_eq!(aos_poucos, ler(amostra));
        }
    }

    #[test]
    fn descomprime_a_imagem() {
        let (normal, comprimido) = (ler(PADRAO), ler(COMPRIMIDO));
        assert_eq!(comprimido.len(), normal.len());
        // Nas faixas finais o driver perde os últimos pontos de cada linha ao comprimir.
        for (a, b) in linhas(&normal).iter().zip(linhas(&comprimido)) {
            assert_eq!(a.len(), b.len());
            assert_eq!(a[..a.len() - 1], b[..b.len() - 1]);
        }
        assert_eq!(linhas(&normal)[..67], linhas(&comprimido)[..67]);
    }

    #[test]
    fn gaveta_e_bip_nao_estragam_a_imagem() {
        let (normal, com_extras) = (ler(PADRAO), ler(GAVETA_E_BIP));
        assert_eq!(linhas(&normal), linhas(&com_extras));
        let ignorados = com_extras
            .iter()
            .filter(|c| matches!(c, Comando::Ignorado(_)));
        assert_eq!(ignorados.count(), 2);
        assert!(!com_extras.iter().any(|c| matches!(c, Comando::Texto(_))));
    }

    #[test]
    fn comando_interrompido_nao_engole_o_proximo_cupom() {
        let mut interpretador = Interpretador::default();
        interpretador.receber(&PADRAO[..100]);
        interpretador.interromper();
        assert_eq!(interpretador.receber(PADRAO), ler(PADRAO));
    }

    #[test]
    fn imagem_vazia_nao_trava() {
        let vazia = [GS, b'v', b'0', 0, 0, 0, 9, 0];
        assert_eq!(ler(&[&vazia[..], PADRAO].concat()), ler(PADRAO));
    }

    #[test]
    fn repeticao_maior_que_a_imagem_para_no_fim_dela() {
        // 1 byte por 2 linhas, e um pacote que repete 128 vezes.
        let imagem = [GS, b'v', b'0', 32, 1, 0, 2, 0, 129, 0xFF];
        assert_eq!(linhas(&ler(&imagem)), [[0xFF], [0xFF]]);
    }

    #[test]
    fn modos_dobram_a_largura_e_a_altura() {
        let imagem = |modo| ler(&[GS, b'v', b'0', modo, 1, 0, 1, 0, 0xA0]);
        let linha = |largura_dupla| Comando::Linha {
            pontos: vec![0xA0],
            largura_dupla,
        };
        assert_eq!(imagem(0), [linha(false)]);
        assert_eq!(imagem(b'0'), [linha(false)]);
        assert_eq!(imagem(1), [linha(true)]);
        assert_eq!(imagem(2), [linha(false), linha(false)]);
        assert_eq!(imagem(3), [linha(true), linha(true)]);
    }
}
