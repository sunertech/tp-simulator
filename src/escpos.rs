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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Fonte {
    /// 12×24 pontos.
    #[default]
    A,
    /// 9×17 pontos.
    B,
}

#[derive(Debug, PartialEq)]
pub enum Comando {
    /// Uma linha de pontos, 8 por byte, com o da esquerda no bit mais alto.
    Linha {
        pontos: Vec<u8>,
        largura_dupla: bool,
    },
    /// Os bytes do texto. Que letra cada um é depende da página de código.
    Texto(Vec<u8>),
    /// Vai até a próxima parada de tabulação.
    Tabular,
    /// Imprime a linha e avança o papel por tantas linhas.
    AvancarLinhas(usize),
    /// Imprime a linha e avança o papel por tantos pontos.
    AvancarPontos(usize),
    Fonte(Fonte),
    Negrito(bool),
    /// Espessura do traço. Zero tira o sublinhado.
    Sublinhado(usize),
    /// Letras brancas em fundo preto.
    Invertido(bool),
    /// Quantas vezes a letra aumenta.
    Tamanho {
        largura: usize,
        altura: usize,
    },
    PaginaDeCodigo(u8),
    EntreLetras(usize),
    /// Sem valor, volta ao padrão da impressora.
    EntreLinhas(Option<usize>),
    /// As paradas, contadas em letras.
    Tabulacoes(Vec<u8>),
    /// Daqui em diante, escreve a tantos pontos da margem.
    IrPara(usize),
    /// Anda para a direita, ou para a esquerda se negativo.
    Andar(isize),
    Margem(usize),
    /// Largura da área impressa.
    Area(usize),
    Alinhar(Alinhamento),
    Reiniciar,
    /// Corta o papel onde a guilhotina está, sem avançar.
    Cortar,
    /// Avança até a guilhotina, mais estes pontos, e corta.
    AvancarECortar(usize),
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
                match (b, saida.last_mut()) {
                    (b'\t', _) => saida.push(Comando::Tabular),
                    (b'\n', _) => saida.push(Comando::AvancarLinhas(1)),
                    (..b' ' | 0x7F, _) => {}
                    (_, Some(Comando::Texto(texto))) => texto.push(b),
                    _ => saida.push(Comando::Texto(vec![b])),
                }
                Estado::Livre
            }
            Estado::Comando(mut c) => {
                c.push(b);
                if c.len() >= tamanho(&c) {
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

/// Quantos bytes o comando tem, pelo que chegou dele até agora.
fn tamanho(c: &[u8]) -> usize {
    match *c {
        // Terminam em zero.
        [ESC, b'D', ref lista @ ..] => ate_o_zero(c, lista, 32),
        [GS, b'k', 0..=6, ref dados @ ..] => ate_o_zero(c, dados, 255),
        // Dizem quantos bytes vêm depois.
        [GS, b'k', 65..=79, n, ..] => 4 + usize::from(n),
        [GS, b'k', 65..=79] => 4,
        [DLE, 0x14, 8, ..] => 10,
        [ESC, b'W', ..] => 10,
        [GS, b'v', b'0', ..] => 8,
        [GS, b'8', ..] => 7,
        [DLE, 0x14, ..] | [ESC, b'p' | b'*', ..] | [GS, b'^' | b'z', ..] => 5,
        [ESC | FS | GS, b'(', ..] => 5,
        [GS, b'V', 65 | 66 | 97 | 98 | 103 | 104, ..] => 4,
        [ESC, b'$' | b'\\' | b'c', ..] => 4,
        [GS, b'$' | b'*' | b'L' | b'P' | b'W' | b'\\', ..] => 4,
        [FS, b'p' | b'S' | b'?', ..] => 4,
        [DLE, 0x04 | 0x05, ..] => 3,
        [ESC, b' ' | b'!' | b'%' | b'-' | b'3' | b'=' | b'?', ..] => 3,
        [
            ESC,
            b'E' | b'G' | b'J' | b'K' | b'M' | b'R' | b'T' | b'U' | b'V',
            ..,
        ] => 3,
        [ESC, b'a' | b'd' | b'e' | b'r' | b't' | b'u' | b'{', ..] => 3,
        [GS, b'!' | b'/' | b'B' | b'H' | b'I' | b'T' | b'V', ..] => 3,
        [
            GS,
            b'a' | b'b' | b'f' | b'h' | b'k' | b'r' | b'v' | b'w',
            ..,
        ] => 3,
        [FS, b'!' | b'-' | b'C' | b'W', ..] => 3,
        _ => 2,
    }
}

/// O tamanho do comando `c`, cujos `dados` acabam em zero ou ao chegar ao máximo.
fn ate_o_zero(c: &[u8], dados: &[u8], maximo: usize) -> usize {
    if dados.last() == Some(&0) || dados.len() == maximo {
        c.len()
    } else {
        c.len() + 1
    }
}

fn executar(c: Vec<u8>, saida: &mut Vec<Comando>) -> Estado {
    let ligado = |n: u8| n & 1 != 0;
    let dois = |baixo, alto| usize::from(u16::from_le_bytes([baixo, alto]));
    let comando = match c[..] {
        [GS, b'v', b'0', modo, xl, xh, yl, yh] => {
            return Imagem {
                modo,
                largura: dois(xl, xh),
                linhas: dois(yl, yh),
                linha: Vec::new(),
                pacote: Pacote::Controle,
            }
            .continuar();
        }
        [GS, b'V', _, n] => Comando::AvancarECortar(n.into()),
        [GS, b'V', _] | [ESC, b'i' | b'm'] => Comando::Cortar,
        [ESC, b'd', n] => Comando::AvancarLinhas(n.into()),
        [ESC, b'J', n] => Comando::AvancarPontos(n.into()),
        [ESC, b'2'] => Comando::EntreLinhas(None),
        [ESC, b'3', n] => Comando::EntreLinhas(Some(n.into())),
        [ESC, b' ', n] => Comando::EntreLetras(n.into()),
        [ESC, b't', n] => Comando::PaginaDeCodigo(n),
        // Vários estilos de uma vez, um por bit.
        [ESC, b'!', n] => {
            saida.push(Comando::Fonte(if ligado(n) { Fonte::B } else { Fonte::A }));
            saida.push(Comando::Negrito(ligado(n >> 3)));
            saida.push(Comando::Tamanho {
                largura: if ligado(n >> 5) { 2 } else { 1 },
                altura: if ligado(n >> 4) { 2 } else { 1 },
            });
            Comando::Sublinhado((n >> 7).into())
        }
        [ESC, b'M', n] => Comando::Fonte(match n {
            0 | b'0' => Fonte::A,
            _ => Fonte::B,
        }),
        [ESC, b'E' | b'G', n] => Comando::Negrito(ligado(n)),
        [ESC, b'-', n] => Comando::Sublinhado(match n {
            1 | b'1' => 1,
            2 | b'2' => 2,
            _ => 0,
        }),
        [GS, b'B', n] => Comando::Invertido(ligado(n)),
        [GS, b'!', n] => Comando::Tamanho {
            largura: usize::from(n >> 4 & 7) + 1,
            altura: usize::from(n & 7) + 1,
        },
        [ESC, b'D', ref paradas @ ..] => Comando::Tabulacoes(paradas.to_vec()),
        [ESC, b'$', nl, nh] => Comando::IrPara(dois(nl, nh)),
        [ESC, b'\\', nl, nh] => Comando::Andar(i16::from_le_bytes([nl, nh]).into()),
        [GS, b'L', nl, nh] => Comando::Margem(dois(nl, nh)),
        [GS, b'W', nl, nh] => Comando::Area(dois(nl, nh)),
        [ESC, b'a', n] => Comando::Alinhar(match n {
            1 | b'1' => Alinhamento::Centro,
            2 | b'2' => Alinhamento::Direita,
            _ => Alinhamento::Esquerda,
        }),
        [ESC, b'@'] => Comando::Reiniciar,
        // Os dados que vêm depois destes também são ignorados.
        [_, b'(', _, nl, nh] => {
            saida.push(Comando::Ignorado(c));
            return pular(dois(nl, nh));
        }
        [ESC, b'*', modo, nl, nh] => {
            saida.push(Comando::Ignorado(c));
            return pular(dois(nl, nh) * if modo >= 32 { 3 } else { 1 });
        }
        [GS, b'*', x, y] => {
            saida.push(Comando::Ignorado(c));
            return pular(usize::from(x) * usize::from(y) * 8);
        }
        [GS, b'8', _, a, b, d, e] => {
            saida.push(Comando::Ignorado(c));
            return pular(u32::from_le_bytes([a, b, d, e]) as usize);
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

    #[test]
    fn separa_o_texto_dos_comandos() {
        assert_eq!(
            ler(b"um\tdois\r\n\x1BE\x01tr\x88s\x07\x1Bd\x02"),
            [
                Comando::Texto(b"um".into()),
                Comando::Tabular,
                Comando::Texto(b"dois".into()),
                Comando::AvancarLinhas(1),
                Comando::Negrito(true),
                Comando::Texto(b"tr\x88s".into()),
                Comando::AvancarLinhas(2),
            ]
        );
    }

    /// Os dados dos comandos que ainda não fazem nada não podem sair como letras.
    #[test]
    fn dados_de_comandos_ignorados_nao_viram_texto() {
        let comandos: [&[u8]; 17] = [
            b"\x1D(k\x05\x001P0AB",
            b"\x1D8L\x03\x00\x00\x00ABC",
            b"\x1Dk\x04ABC\x00",
            b"\x1DkI\x05{BABC",
            b"\x1DkI\x00",
            b"\x1DhA",
            b"\x1DwA",
            b"\x1DHA",
            b"\x1DfA",
            b"\x1D*\x01\x01ABCDEFGH",
            b"\x1B*\x00\x03\x00ABC",
            b"\x1B*!\x02\x00ABCDEF",
            b"\x1BWABCDEFGH",
            b"\x1BRA",
            b"\x1C.",
            b"\x10\x04A",
            b"\x10\x14ABC",
        ];
        for comando in comandos {
            let saida = ler(&[comando, b"ok"].concat());
            let [Comando::Ignorado(_), texto] = &saida[..] else {
                panic!("{comando:02X?} virou {saida:02X?}");
            };
            assert_eq!(*texto, Comando::Texto(b"ok".into()));
        }
    }
}
