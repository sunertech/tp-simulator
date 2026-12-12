//! Transforma os bytes recebidos em comandos da impressora. Aqui fica o ESC/POS e o que os dois
//! conjuntos de comandos têm em comum; o ESC/Bema, que só a Bematech entende, está em `escbema.rs`.

use std::time::Duration;

use crate::barras::Tipo;
use crate::codigos::{Correcao, Pdf417, Qr};
use crate::escbema;
use crate::imagem::Imagem;
use crate::modelo::{ComandoDoBip, Conjunto, ELGIN_I9, Modelo, Protocolo};
use crate::pagina::Pagina;

pub const DLE: u8 = 0x10;
pub const ESC: u8 = 0x1B;
pub const FS: u8 = 0x1C;
pub const GS: u8 = 0x1D;

/// O resto de um comando maior que isso (1 MB) é tratado como texto.
const COMANDO_MAXIMO: usize = 1 << 20;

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
    /// 14×24 pontos: a normal da Bematech no ESC/POS.
    C,
    /// 10,5×24 pontos: a menor da Bematech no ESC/POS.
    D,
    /// 8×16 pontos: a menor da POS-58.
    E,
}

/// Letras com metade da altura, no alto ou no pé da linha.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Indice {
    #[default]
    Nenhum,
    Sobrescrito,
    Subscrito,
}

/// Como o bip toca: quantas vezes, e quanto tempo fica ligado e desligado em cada uma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bip {
    pub vezes: u8,
    pub ligado: Duration,
    pub desligado: Duration,
}

impl Bip {
    /// Um toque só, como o do BEL e o do ESC/Bema.
    pub fn um(ligado: Duration) -> Self {
        Bip {
            vezes: 1,
            ligado,
            desligado: Duration::ZERO,
        }
    }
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
    /// Letras inclinadas.
    Italico(bool),
    /// Espessura do traço. Zero tira o sublinhado.
    Sublinhado(usize),
    /// Letras brancas em fundo preto.
    Invertido(bool),
    /// Quantas vezes a letra aumenta.
    Tamanho {
        largura: usize,
        altura: usize,
    },
    /// Só a largura, sem mudar a altura.
    Largura(usize),
    /// Só a altura, sem mudar a largura.
    Altura(usize),
    /// Largura dupla até o fim da linha, ou não.
    LargaNaLinha(bool),
    /// Altura dupla até o fim da linha.
    AltaNaLinha,
    Indice(Indice),
    PaginaDeCodigo(Pagina),
    EntreLetras(usize),
    /// Sem valor, volta ao padrão da impressora.
    EntreLinhas(Option<usize>),
    /// As paradas, contadas em letras.
    Tabulacoes(Vec<u8>),
    /// Daqui em diante, escreve a tantos pontos da margem.
    IrPara(usize),
    /// Anda para a direita, ou para a esquerda se negativo.
    Andar(isize),
    /// Anda tantas letras para a direita.
    PularLetras(usize),
    Margem(usize),
    /// A margem, em letras.
    MargemEmLetras(usize),
    /// Largura da área impressa.
    Area(usize),
    /// Onde a linha acaba, em letras a partir da borda. Zero volta à largura toda.
    FimEmLetras(usize),
    Alinhar(Alinhamento),
    /// Esquece a linha que ainda não foi impressa.
    ApagarLinha,
    Reiniciar,
    /// Passa a usar este conjunto de comandos, com a configuração inicial dele se ele mudou.
    /// Gravado, é o que vale ao ligar.
    Conjunto {
        conjunto: &'static Conjunto,
        gravar: bool,
    },
    /// Uma imagem no meio do texto.
    ImagemNaLinha(Imagem),
    /// Guarda um logo. A chave é a que o programa escolheu.
    GravarLogo([u8; 2], Imagem),
    /// Imprime um logo, tantas vezes mais largo e mais alto.
    ImprimirLogo {
        chave: [u8; 2],
        largura: usize,
        altura: usize,
    },
    Barras {
        tipo: Tipo,
        dados: Vec<u8>,
    },
    AlturaDasBarras(usize),
    /// Largura da barra mais fina.
    ModuloDasBarras(usize),
    /// Espaço à esquerda das barras.
    MargemDasBarras(usize),
    /// Se escreve os dados acima e abaixo das barras.
    LegendaDasBarras {
        acima: bool,
        abaixo: bool,
    },
    FonteDaLegenda(Fonte),
    ModuloDoQr(usize),
    CorrecaoDoQr(u8),
    DadosDoQr(Vec<u8>),
    ImprimirQr,
    /// Imprime este QR Code, sem mudar a configuração.
    Qr(Qr),
    ColunasDoPdf417(usize),
    LinhasDoPdf417(usize),
    ModuloDoPdf417(usize),
    /// Altura de cada linha, em módulos.
    AlturaDoPdf417(usize),
    CorrecaoDoPdf417(Correcao),
    DadosDoPdf417(Vec<u8>),
    ImprimirPdf417,
    /// Imprime este PDF417, com a altura das linhas em pontos, sem mudar a configuração.
    Pdf417 {
        codigo: Pdf417,
        altura: usize,
    },
    /// Envia estes bytes a quem está imprimindo.
    Responder(&'static [u8]),
    /// Envia o fabricante, o modelo...
    Identificar(u8),
    /// Corta o papel onde a guilhotina está, sem avançar.
    Cortar,
    /// Avança até a guilhotina, mais estes pontos, e corta.
    AvancarECortar(usize),
    /// Abre a gaveta 1 (pino 2 do conector) ou a 2 (pino 5).
    AbrirGaveta(u8),
    /// Toca o aviso sonoro.
    Bipar(Bip),
    /// Comando ainda sem efeito.
    Ignorado(Vec<u8>),
}

/// Os bytes chegam em pedaços, então o comando incompleto fica guardado até o próximo.
pub struct Interpretador {
    modelo: &'static Modelo,
    estado: Estado,
    /// O conjunto de comandos em uso.
    conjunto: &'static Conjunto,
    /// O que vale ao ligar: o de fábrica, ou o que um programa gravou.
    gravado: &'static Conjunto,
    /// Para onde volta quem trocou de conjunto só por um tempo.
    anterior: &'static Conjunto,
    /// O `ESC z` do ESC/Bema: o CR também avança a linha.
    cr_avanca: bool,
}

#[derive(Default)]
pub enum Estado {
    #[default]
    Livre,
    /// Um comando começou e ainda faltam bytes.
    Comando(Vec<u8>),
    Faixa(Faixa),
}

impl Default for Interpretador {
    fn default() -> Self {
        Interpretador::novo(&ELGIN_I9)
    }
}

impl Interpretador {
    pub fn novo(modelo: &'static Modelo) -> Self {
        let conjunto = &modelo.conjuntos[0];
        Interpretador {
            modelo,
            estado: Estado::Livre,
            conjunto,
            gravado: conjunto,
            anterior: conjunto,
            cr_avanca: false,
        }
    }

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

    /// Ao ligar de novo, vale o conjunto de comandos gravado.
    pub fn desligar(&mut self) {
        self.interromper();
        (self.conjunto, self.anterior) = (self.gravado, self.gravado);
        self.cr_avanca = false;
    }

    fn bema(&self) -> bool {
        self.conjunto.protocolo == Protocolo::EscBema
    }

    fn byte(&mut self, b: u8, saida: &mut Vec<Comando>) {
        self.estado = match std::mem::take(&mut self.estado) {
            // O ESC/Bema não tem comandos com DLE.
            Estado::Livre if matches!(b, ESC | FS | GS) || b == DLE && !self.bema() => {
                Estado::Comando(vec![b])
            }
            Estado::Livre => {
                if b >= b' ' && b != 0x7F {
                    match saida.last_mut() {
                        Some(Comando::Texto(texto)) => texto.push(b),
                        _ => saida.push(Comando::Texto(vec![b])),
                    }
                } else if let Some(comando) = self.controle(b) {
                    saida.push(comando);
                }
                Estado::Livre
            }
            Estado::Comando(mut c) => {
                c.push(b);
                match self.tamanho(&c) {
                    COMANDO_MAXIMO.. => Estado::Livre,
                    tamanho if tamanho > c.len() => Estado::Comando(c),
                    _ => self.executar(c, saida),
                }
            }
            Estado::Faixa(mut faixa) => {
                faixa.byte(b, saida);
                faixa.continuar()
            }
        };
    }

    /// Os bytes abaixo do espaço. Os que não são comandos se perdem.
    fn controle(&self, b: u8) -> Option<Comando> {
        match (self.conjunto.protocolo, b) {
            (Protocolo::EscBema, _) => escbema::controle(b, self.cr_avanca, self.conjunto),
            (Protocolo::EscPos, b'\t') => Some(Comando::Tabular),
            (Protocolo::EscPos, b'\n') => Some(Comando::AvancarLinhas(1)),
            (Protocolo::EscPos, _) => None,
        }
    }

    /// Quantos bytes o comando tem, pelo que chegou dele até agora.
    fn tamanho(&self, c: &[u8]) -> usize {
        if let Some(tamanho) = self.configuracao(c) {
            return tamanho;
        }
        match self.conjunto.protocolo {
            Protocolo::EscPos if self.qr_da_bematech(c) => escbema::tamanho(c),
            Protocolo::EscPos if self.modelo.bip == ComandoDoBip::EscB => match c {
                [ESC, b'B', ..] => 4,
                [ESC, b'C', ..] => 5,
                _ => tamanho(c),
            },
            Protocolo::EscPos => tamanho(c),
            Protocolo::EscBema => escbema::tamanho(c),
        }
    }

    /// O QR Code do ESC/Bema, que os programas enviam à Bematech também no ESC/POS. O manual não
    /// traz QR Code, mas no ESC/POS o `Q` não é nenhum outro código.
    fn qr_da_bematech(&self, c: &[u8]) -> bool {
        self.modelo.bematech() && c.starts_with(&[GS, b'k', b'Q'])
    }

    /// O tamanho, se é um dos comandos de configuração da Bematech, que valem nos dois conjuntos.
    fn configuracao(&self, c: &[u8]) -> Option<usize> {
        self.modelo
            .bematech()
            .then(|| escbema::tamanho_da_configuracao(c))
            .flatten()
    }

    fn executar(&mut self, c: Vec<u8>, saida: &mut Vec<Comando>) -> Estado {
        if self.configuracao(&c).is_some() {
            saida.extend(self.configurar(c));
            return Estado::Livre;
        }
        match c[..] {
            [ESC, b'z', n] if self.bema() => {
                self.cr_avanca = n & 1 != 0;
                return Estado::Livre;
            }
            [ESC, b'@'] => self.cr_avanca = false,
            _ => {}
        }
        match self.conjunto.protocolo {
            Protocolo::EscPos if self.qr_da_bematech(&c) => {
                escbema::executar(c, saida, self.conjunto)
            }
            Protocolo::EscPos => executar(c, saida, self.modelo, self.conjunto),
            Protocolo::EscBema => escbema::executar(c, saida, self.conjunto),
        }
    }

    fn configurar(&mut self, c: Vec<u8>) -> Option<Comando> {
        let protocolo = match c[..] {
            [GS, 0xF9, b'5' | b' ', 0 | b'0'] => Some(Protocolo::EscBema),
            [GS, 0xF9, b'5' | b' ', 1 | b'1'] => Some(Protocolo::EscPos),
            [GS, 0xF9, 0x1F, _] => Some(self.anterior.protocolo),
            _ => None,
        };
        let escolhido = protocolo.and_then(|p| self.modelo.conjunto(p));
        match (c[1], c[2], escolhido) {
            // Este fica gravado.
            (0xF9, b'5', Some(conjunto)) => {
                self.gravado = conjunto;
                self.trocar(conjunto, true)
            }
            // Este vale até voltar com o próximo, ou até desligar.
            (0xF9, b' ', Some(conjunto)) => {
                self.anterior = self.conjunto;
                self.trocar(conjunto, false)
            }
            (0xF9, 0x1F, Some(conjunto)) => self.trocar(conjunto, false),
            (0xF9, b'C', _) => Some(Comando::Responder(if self.bema() { &[0] } else { &[1] })),
            (0xF8, b'1', _) => Some(Comando::Responder(escbema::estado(self.bema()))),
            (0xF9, b'\'', _) => escbema::informacao(c[3]).map(Comando::Responder),
            _ => Some(Comando::Ignorado(c)),
        }
    }

    /// A impressora só precisa saber se o conjunto mudou ou foi gravado.
    fn trocar(&mut self, conjunto: &'static Conjunto, gravar: bool) -> Option<Comando> {
        let mudou = conjunto.protocolo != self.conjunto.protocolo;
        if mudou {
            self.cr_avanca = false;
        }
        self.conjunto = conjunto;
        (mudou || gravar).then_some(Comando::Conjunto { conjunto, gravar })
    }
}

pub fn dois(baixo: u8, alto: u8) -> usize {
    u16::from_le_bytes([baixo, alto]).into()
}

pub fn alinhamento(n: u8) -> Alinhamento {
    match n {
        1 | b'1' => Alinhamento::Centro,
        2 | b'2' => Alinhamento::Direita,
        _ => Alinhamento::Esquerda,
    }
}

/// A página com este número no `ESC t`.
pub fn pagina(conjunto: &Conjunto, n: u8) -> Option<Pagina> {
    let paginas = conjunto.paginas.iter();
    paginas
        .copied()
        .find(|(numero, _)| *numero == n)
        .map(|(_, p)| p)
}

/// Quantos bytes o comando tem, pelo que chegou dele até agora.
pub fn tamanho(c: &[u8]) -> usize {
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
        [ESC | FS | GS, b'(', _, nl, nh, ..] => 5 + dois(nl, nh),
        [GS, b'8', _, a, b, c, d, ..] => 7 + u32::from_le_bytes([a, b, c, d]) as usize,
        [GS, b'8', ..] => 7,
        [ESC, b'*', modo, nl, nh, ..] => 5 + dois(nl, nh) * bytes_por_coluna(modo),
        [GS, b'*', x, y, ..] => 4 + usize::from(x) * usize::from(y) * 8,
        [FS, b'q', n, ref logos @ ..] => 3 + tamanho_dos_logos(n, logos),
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
        [FS, b'!' | b'-' | b'C' | b'W' | b'q', ..] => 3,
        _ => 2,
    }
}

fn bytes_por_coluna(modo: u8) -> usize {
    if modo < 32 { 1 } else { 3 }
}

/// Cada logo começa com as suas medidas.
fn tamanho_dos_logos(quantos: u8, logos: &[u8]) -> usize {
    let mut tamanho = 0;
    for _ in 0..quantos {
        let Some([xl, xh, yl, yh, ..]) = logos.get(tamanho..) else {
            return tamanho + 4;
        };
        tamanho += 4 + dois(*xl, *xh) * dois(*yl, *yh) * 8;
        if tamanho > logos.len() {
            return tamanho;
        }
    }
    tamanho
}

/// O tamanho do comando `c`, cujos `dados` acabam em zero ou ao chegar ao máximo.
pub fn ate_o_zero(c: &[u8], dados: &[u8], maximo: usize) -> usize {
    if dados.last() == Some(&0) || dados.len() == maximo {
        c.len()
    } else {
        c.len() + 1
    }
}

fn executar(
    c: Vec<u8>,
    saida: &mut Vec<Comando>,
    modelo: &Modelo,
    conjunto: &'static Conjunto,
) -> Estado {
    if let Some(estado) = imagem(&c, saida) {
        return estado;
    }
    let ligado = |n: u8| n & 1 != 0;
    let fonte = |n: u8| conjunto.fontes[usize::from(!matches!(n, 0 | b'0'))];
    // O avanço do papel, que em algumas impressoras se conta em meios pontos.
    let vertical = |n: u8| match conjunto.meio_ponto {
        true => usize::from(n).div_ceil(2),
        false => n.into(),
    };
    let comando = match c[..] {
        [GS, b'V', _, n] if modelo.guilhotina => Comando::AvancarECortar(vertical(n)),
        [GS, b'V', _] | [ESC, b'i' | b'm'] if modelo.guilhotina => Comando::Cortar,
        [ESC, b'd', n] => Comando::AvancarLinhas(n.into()),
        [ESC, b'J', n] => Comando::AvancarPontos(vertical(n)),
        [ESC, b'2'] => Comando::EntreLinhas(None),
        [ESC, b'3', n] => Comando::EntreLinhas(Some(vertical(n))),
        [ESC, b' ', n] => Comando::EntreLetras(n.into()),
        [ESC, b't', n] => match pagina(conjunto, n) {
            Some(pagina) => Comando::PaginaDeCodigo(pagina),
            None => Comando::Ignorado(c),
        },
        // Na Bematech escolhe a página de código, e não as letras de um país.
        [ESC, b'R', n] if modelo.bematech() => match escbema::pagina_do_esc_r(n) {
            Some(pagina) => Comando::PaginaDeCodigo(pagina),
            None => Comando::Ignorado(c),
        },
        // Vários estilos de uma vez, um por bit.
        [ESC, b'!', n] => {
            saida.push(Comando::Fonte(conjunto.fontes[usize::from(ligado(n))]));
            saida.push(Comando::Negrito(ligado(n >> 3)));
            saida.push(Comando::Tamanho {
                largura: if ligado(n >> 5) { 2 } else { 1 },
                altura: if ligado(n >> 4) { 2 } else { 1 },
            });
            Comando::Sublinhado((n >> 7).into())
        }
        [ESC, b'M', n] => Comando::Fonte(fonte(n)),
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
        [ESC, b'a', n] => Comando::Alinhar(alinhamento(n)),
        [ESC, b'@'] => Comando::Reiniciar,
        [GS, b'k', m @ 0..=6, ref dados @ .., 0] => barras(m, dados),
        [GS, b'k', m @ 65..=73, _, ref dados @ ..] => barras(m - 65, dados),
        [GS, b'h', n] => Comando::AlturaDasBarras(n.max(1).into()),
        [GS, b'w', n] => Comando::ModuloDasBarras(n.clamp(1, 6).into()),
        [GS, b'H', n] => Comando::LegendaDasBarras {
            acima: ligado(n),
            abaixo: ligado(n >> 1),
        },
        [GS, b'f', n] => Comando::FonteDaLegenda(fonte(n)),
        [GS, b'(', b'k', _, _, 48, ref parametros @ ..] => match pdf417(parametros) {
            Some(comando) => comando,
            None => Comando::Ignorado(c),
        },
        [GS, b'(', b'k', _, _, 49, ref parametros @ ..] => match *parametros {
            // O modelo 2, o único que se usa.
            [65, 50, _] => return Estado::Livre,
            [67, n] => Comando::ModuloDoQr(n.clamp(1, 16).into()),
            [69, n @ 48..=51] => Comando::CorrecaoDoQr(n - 48),
            [80, _, ref dados @ ..] => Comando::DadosDoQr(dados.to_vec()),
            [81, _] => Comando::ImprimirQr,
            _ => Comando::Ignorado(c),
        },
        [GS, b'(', b'L', _, _, 48, ref parametros @ ..]
        | [GS, b'8', b'L', _, _, _, _, 48, ref parametros @ ..] => match logo(parametros) {
            Some(comando) => comando,
            None => Comando::Ignorado(c),
        },
        // O servidor já respondeu.
        [DLE, 0x04, _] => return Estado::Livre,
        [ESC, b'p', m @ (0 | 1 | b'0' | b'1'), _, _] | [DLE, 0x14, 1, m @ (0 | 1), _]
            if modelo.gaveta =>
        {
            Comando::AbrirGaveta(1 + (m & 1))
        }
        // O bip da Elgin e da Bematech: quantas vezes (até 63), e o tempo ligado e desligado em
        // décimos de segundo.
        [ESC, b'(', b'A', 5, 0, b'a', b'd', vezes, ligado, desligado]
            if modelo.bip == ComandoDoBip::EscParenteses =>
        {
            match vezes {
                0 => return Estado::Livre,
                _ => Comando::Bipar(Bip {
                    vezes: vezes.min(63),
                    ligado: Duration::from_millis(100 * u64::from(ligado)),
                    desligado: Duration::from_millis(100 * u64::from(desligado)),
                }),
            }
        }
        // O bip das genéricas: quantas vezes (até 9), e quanto toca cada uma, em vezes de 50 ms.
        // O `ESC C` também pisca a luz, e só bipa se o último número pedir.
        [ESC, b'B', vezes @ 1..=255, tempo @ 1..=255] if modelo.bip == ComandoDoBip::EscB => {
            Comando::Bipar(bip_das_genericas(vezes.min(9), tempo.min(9)))
        }
        [ESC, b'C', vezes @ 1..=255, tempo @ 1..=255, 1 | 3]
            if modelo.bip == ComandoDoBip::EscB =>
        {
            Comando::Bipar(bip_das_genericas(vezes.min(20), tempo.min(20)))
        }
        [ESC, b'B' | b'C', ..] if modelo.bip == ComandoDoBip::EscB => return Estado::Livre,
        // Com papel, e com a gaveta fechada.
        [GS, b'r', 1 | b'1'] | [ESC, b'v'] => Comando::Responder(&[0]),
        [GS, b'r', 2 | b'2'] => Comando::Responder(&[1]),
        [GS, b'a', 0] => return Estado::Livre,
        [GS, b'a', _] => Comando::Responder(&[0x14, 0, 0, 0x0F]),
        [GS, b'I', n] => Comando::Identificar(n),
        _ => Comando::Ignorado(c),
    };
    saida.push(comando);
    Estado::Livre
}

/// Cada toque dura `tempo` vezes 50 ms, e a pausa entre eles também.
fn bip_das_genericas(vezes: u8, tempo: u8) -> Bip {
    let tempo = Duration::from_millis(50 * u64::from(tempo));
    Bip {
        vezes,
        ligado: tempo,
        desligado: tempo,
    }
}

/// As imagens e os logos, que são iguais nos dois conjuntos de comandos.
pub fn imagem(c: &[u8], saida: &mut Vec<Comando>) -> Option<Estado> {
    let ligado = |n: u8| n & 1 != 0;
    let comando = match *c {
        [GS, b'v', b'0', modo, xl, xh, yl, yh] => {
            let faixa = Faixa {
                modo,
                largura: dois(xl, xh),
                linhas: dois(yl, yh),
                linha: Vec::new(),
                pacote: Pacote::Controle,
            };
            return Some(faixa.continuar());
        }
        [FS, b'q', n, ref logos @ ..] => {
            let mut logos = logos;
            for n in 1..=n {
                if let [xl, xh, yl, yh, dados @ ..] = logos {
                    let (x, y) = (dois(*xl, *xh), dois(*yl, *yh));
                    let (dados, resto) = dados.split_at(x * y * 8);
                    let imagem = Imagem::em_colunas(y, dados);
                    saida.push(Comando::GravarLogo([0, n], imagem));
                    logos = resto;
                }
            }
            return Some(Estado::Livre);
        }
        [FS, b'p', n, m] => Comando::ImprimirLogo {
            chave: [0, n],
            largura: if ligado(m) { 2 } else { 1 },
            altura: if ligado(m >> 1) { 2 } else { 1 },
        },
        [GS, b'*', _, y, ref dados @ ..] => {
            Comando::GravarLogo(BAIXADO, Imagem::em_colunas(y.into(), dados))
        }
        [GS, b'/', m] => Comando::ImprimirLogo {
            chave: BAIXADO,
            largura: if ligado(m) { 2 } else { 1 },
            altura: if ligado(m >> 1) { 2 } else { 1 },
        },
        // 8 ou 24 pontos de altura. Os modos ímpares têm o dobro da resolução.
        [ESC, b'*', modo @ (0 | 1 | 32 | 33), _, _, ref dados @ ..] => {
            let bytes = bytes_por_coluna(modo);
            let imagem = Imagem::em_colunas(bytes, dados);
            Comando::ImagemNaLinha(imagem.ampliar(if ligado(modo) { 1 } else { 2 }, 3 / bytes))
        }
        _ => return None,
    };
    saida.push(comando);
    Some(Estado::Livre)
}

/// As chaves, entre os logos, das imagens que não são gravadas.
const BAIXADO: [u8; 2] = [1, 0];
const PROVISORIO: [u8; 2] = [1, 1];

/// Do 0 ao 8: UPC-A, UPC-E, EAN-13, EAN-8, Code 39, ITF, Codabar, Code 93 e Code 128.
pub fn barras(tipo: u8, dados: &[u8]) -> Comando {
    use Tipo::*;
    let tipos = [
        UpcA, UpcE, Ean13, Ean8, Code39, Itf, Codabar, Code93, Code128,
    ];
    Comando::Barras {
        tipo: tipos[usize::from(tipo)],
        dados: dados.to_vec(),
    }
}

fn pdf417(parametros: &[u8]) -> Option<Comando> {
    Some(match *parametros {
        [65, n] => Comando::ColunasDoPdf417(n.into()),
        [66, n] => Comando::LinhasDoPdf417(n.into()),
        [67, n] => Comando::ModuloDoPdf417(n.clamp(1, 8).into()),
        [68, n] => Comando::AlturaDoPdf417(n.clamp(1, 8).into()),
        [69, 48, n @ 48..=56] => Comando::CorrecaoDoPdf417(Correcao::Nivel(n - 48)),
        [69, 49, n @ 1..=40] => Comando::CorrecaoDoPdf417(Correcao::Proporcao(n.into())),
        [80, _, ref dados @ ..] => Comando::DadosDoPdf417(dados.to_vec()),
        [81, _] => Comando::ImprimirPdf417,
        _ => return None,
    })
}

fn logo(parametros: &[u8]) -> Option<Comando> {
    Some(match *parametros {
        [112, _, bx, by, _, xl, xh, _, _, ref dados @ ..] => {
            let imagem = Imagem::em_linhas(dois(xl, xh), dados);
            let imagem = imagem.ampliar(bx.clamp(1, 2).into(), by.clamp(1, 2).into());
            Comando::GravarLogo(PROVISORIO, imagem)
        }
        [2 | 50] => Comando::ImprimirLogo {
            chave: PROVISORIO,
            largura: 1,
            altura: 1,
        },
        // Só a primeira cor, as outras não existem no papel comum.
        [67 | 83, _, a, b, _, xl, xh, yl, yh, _, ref dados @ ..] => {
            let (largura, altura) = (dois(xl, xh), dois(yl, yh));
            let dados = &dados[..dados.len().min(largura.div_ceil(8) * altura)];
            Comando::GravarLogo([a, b], Imagem::em_linhas(largura, dados))
        }
        [68 | 84, _, a, b, _, xl, xh, yl, yh, _, ref dados @ ..] => {
            let (largura, altura) = (dois(xl, xh), dois(yl, yh).div_ceil(8));
            let dados = &dados[..dados.len().min(largura * altura)];
            Comando::GravarLogo([a, b], Imagem::em_colunas(altura, dados))
        }
        [69 | 85, a, b, x, y] => Comando::ImprimirLogo {
            chave: [a, b],
            largura: x.clamp(1, 2).into(),
            altura: y.clamp(1, 2).into(),
        },
        _ => return None,
    })
}

/// Os dados de um `GS v 0`.
pub struct Faixa {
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

impl Faixa {
    fn continuar(self) -> Estado {
        if self.largura == 0 || self.linhas == 0 {
            Estado::Livre
        } else {
            Estado::Faixa(self)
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
    use crate::modelo::{BEMATECH_MP4200_TH, CITIZEN_CMP20, GENERICO_POS58, GENERICO_POS80};
    use crate::pagina;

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
        assert!(!com_extras.iter().any(|c| matches!(c, Comando::Ignorado(_))));
        // O driver da i9 pede 3 toques de 0,2 s, com 0,1 s de silêncio entre eles.
        let bip = Bip {
            vezes: 3,
            ligado: Duration::from_millis(200),
            desligado: Duration::from_millis(100),
        };
        assert_eq!(
            com_extras[..2],
            [Comando::Bipar(bip), Comando::AbrirGaveta(1)]
        );
        assert!(!com_extras.iter().any(|c| matches!(c, Comando::Texto(_))));
    }

    #[test]
    fn bipa_nos_dois_conjuntos() {
        // Como o driver da i9 e o escpos_buffer enviam: vezes, tempo ligado e desligado.
        let pos = b"\x1B(A\x05\x00ad\x02\x02\x01";
        let duas_vezes = || {
            Comando::Bipar(Bip {
                vezes: 2,
                ligado: Duration::from_millis(200),
                desligado: Duration::from_millis(100),
            })
        };
        assert_eq!(ler(pos), [duas_vezes()]);
        let ms = |ms| Comando::Bipar(Bip::um(Duration::from_millis(ms)));
        assert!(
            ler(b"\x1B(A\x05\x00ad\x00\x02\x01").is_empty(),
            "nenhuma vez"
        );
        assert_eq!(
            na_bematech(&[b"\x1D\xF9 1", &pos[..]].concat())[1..],
            [duas_vezes()]
        );
        // Nunca mais que 63 vezes.
        assert!(matches!(
            ler(b"\x1B(A\x05\x00ad\xFF\x01\x01")[..],
            [Comando::Bipar(Bip { vezes: 63, .. })]
        ));
        // No ESC/Bema, o bip tem outro formato. O BEL a i9 não conhece.
        assert_eq!(na_bematech(b"\x1B(A\x04\x00\x01\x64\x00\x00"), [ms(100)]);
        assert_eq!(na_bematech(b"\x1B(A\x04\x001\x2C\x01\x00"), [ms(300)]);
        assert!(
            na_bematech(b"\x1B(A\x04\x000\x64\x00\x00").is_empty(),
            "desliga"
        );
        assert_eq!(na_bematech(b"\x07"), [ms(200)]);
        assert!(ler(b"\x07").is_empty());
    }

    fn no(modelo: &'static Modelo, bytes: &[u8]) -> Vec<Comando> {
        Interpretador::novo(modelo).receber(bytes)
    }

    #[test]
    fn a_pos_80_bipa_com_esc_b_e_esc_c() {
        let bip = |vezes, ms| {
            let tempo = Duration::from_millis(ms);
            Comando::Bipar(Bip {
                vezes,
                ligado: tempo,
                desligado: tempo,
            })
        };
        // Como o escpos_buffer bipa a Elgin i8, da mesma família. O `ESC C` com 2 só pisca a luz.
        let bytes = b"\x1BB\x02\x04\x1BC\x03\x02\x01\x1BC\x03\x02\x02\x1BB\x00\x01";
        assert_eq!(no(&GENERICO_POS80, bytes), [bip(2, 200), bip(3, 100)]);
        let elgin = no(&GENERICO_POS80, b"\x1B(A\x05\x00ad\x02\x02\x01");
        assert!(matches!(elgin[..], [Comando::Ignorado(_)]));
    }

    #[test]
    fn sem_guilhotina_gaveta_ou_bip_os_comandos_nao_fazem_nada() {
        let comandos = [
            &b"\x1DVB\x00"[..],
            b"\x1DV\x01",
            b"\x1Bm",
            b"\x1B(A\x05\x00ad\x02\x02\x01",
        ];
        for bytes in comandos {
            assert!(matches!(
                no(&GENERICO_POS58, bytes)[..],
                [Comando::Ignorado(_)]
            ));
        }
        for bytes in comandos
            .iter()
            .chain(&[&b"\x1Bp\x00\x19\x19"[..], b"\x10\x14\x01\x00\x05"])
        {
            assert!(matches!(
                no(&CITIZEN_CMP20, bytes)[..],
                [Comando::Ignorado(_)]
            ));
        }
        // A POS-58 tem gaveta.
        assert_eq!(
            no(&GENERICO_POS58, b"\x1Bp\x00\x19\x19"),
            [Comando::AbrirGaveta(1)]
        );
    }

    #[test]
    fn a_pos_58_numera_as_paginas_do_jeito_dela() {
        let pagina = |tabela| Comando::PaginaDeCodigo(Pagina::Tabela(tabela));
        let comandos = no(&GENERICO_POS58, b"\x1Bt\x01\x1Bt\x02\x1Bt\x07");
        let esperado = [pagina::PC850, pagina::PC852, pagina::PC858].map(pagina);
        assert_eq!(comandos, esperado);
        assert!(matches!(
            no(&GENERICO_POS58, b"\x1Bt\x10")[..],
            [Comando::Ignorado(_)]
        ));
    }

    #[test]
    fn abre_as_duas_gavetas() {
        let gavetas = [
            (&b"\x1Bp\x00\x19\x19"[..], 1),
            (b"\x1Bp0\x19\x19", 1),
            (b"\x1Bp\x01\x19\x19", 2),
            (b"\x1Bp1\x19\x19", 2),
            // Em tempo real, como o padrão da Epson.
            (b"\x10\x14\x01\x00\x01", 1),
            (b"\x10\x14\x01\x01\x01", 2),
        ];
        for (bytes, gaveta) in gavetas {
            assert_eq!(ler(bytes), [Comando::AbrirGaveta(gaveta)], "{bytes:02X?}");
        }
        assert!(matches!(
            ler(b"\x1Bp\x02\x19\x19")[..],
            [Comando::Ignorado(_)]
        ));
        // No ESC/Bema, um comando para cada gaveta, com o tempo do pulso.
        assert_eq!(
            na_bematech(b"\x1Bv\x78\x1B\x80\x40"),
            [Comando::AbrirGaveta(1), Comando::AbrirGaveta(2)]
        );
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

    /// Os dados dos comandos não podem sair como letras.
    #[test]
    fn dados_de_comandos_nao_viram_texto() {
        let ignorados: [&[u8]; 7] = [
            b"\x1D(k\x03\x001AB",
            b"\x1D8L\x03\x00\x00\x00ABC",
            b"\x1DkJ\x05ABCDE",
            b"\x1BWABCDEFGH",
            b"\x1BRA",
            b"\x1C.",
            b"\x10\x14ABC",
        ];
        for comando in ignorados {
            let saida = ler(&[comando, b"ok"].concat());
            let [Comando::Ignorado(_), texto] = &saida[..] else {
                panic!("{comando:02X?} virou {saida:02X?}");
            };
            assert_eq!(*texto, Comando::Texto(b"ok".into()));
        }
        // Um comando grande demais para ser verdade.
        let saida = ler(b"\x1D8L\xFF\xFF\xFF\xFFok");
        assert_eq!(saida, [Comando::Texto(b"ok".into())]);
    }

    #[test]
    fn le_os_codigos_de_barras() {
        let dados = |tipo, dados: &[u8]| Comando::Barras {
            tipo,
            dados: dados.into(),
        };
        assert_eq!(
            ler(b"\x1Dk\x04ABC\x00\x1DkI\x05{BABC\x1DkI\x00ok"),
            [
                dados(Tipo::Code39, b"ABC"),
                dados(Tipo::Code128, b"{BABC"),
                dados(Tipo::Code128, b""),
                Comando::Texto(b"ok".into()),
            ]
        );
        assert_eq!(
            ler(b"\x1Dh\x50\x1Dw\x02\x1DH\x02\x1Df\x01"),
            [
                Comando::AlturaDasBarras(80),
                Comando::ModuloDasBarras(2),
                Comando::LegendaDasBarras {
                    acima: false,
                    abaixo: true
                },
                Comando::FonteDaLegenda(Fonte::B),
            ]
        );
    }

    #[test]
    fn le_o_qr_e_o_pdf417() {
        let qr = b"\x1D(k\x03\x001C\x06\x1D(k\x03\x001E1\x1D(k\x05\x001P0ok\x1D(k\x03\x001Q0";
        assert_eq!(
            ler(qr),
            [
                Comando::ModuloDoQr(6),
                Comando::CorrecaoDoQr(1),
                Comando::DadosDoQr(b"ok".into()),
                Comando::ImprimirQr,
            ]
        );
        assert_eq!(
            ler(b"\x1D(k\x04\x000E02\x1D(k\x05\x000P0ok\x1D(k\x03\x000Q0"),
            [
                Comando::CorrecaoDoPdf417(Correcao::Nivel(2)),
                Comando::DadosDoPdf417(b"ok".into()),
                Comando::ImprimirPdf417,
            ]
        );
    }

    #[test]
    fn le_os_logos() {
        let seta = Imagem::em_linhas(2, &[0x80, 0xC0]);
        let colunas = [0xC0, 0x40, 0, 0, 0, 0, 0, 0];
        let gravar = |chave| Comando::GravarLogo(chave, Imagem::em_colunas(1, &colunas));
        let imprimir = |chave, largura, altura| Comando::ImprimirLogo {
            chave,
            largura,
            altura,
        };
        let logo = [&[1, 0, 1, 0][..], &colunas].concat();
        let dois_logos = [b"\x1Cq\x02", &logo[..], &logo, b"\x1Cp\x02\x03"].concat();
        assert_eq!(
            ler(&dois_logos),
            [gravar([0, 1]), gravar([0, 2]), imprimir([0, 2], 2, 2)]
        );
        let baixado = [b"\x1D*\x01\x01", &colunas[..], b"\x1D/\x00"].concat();
        assert_eq!(ler(&baixado), [gravar(BAIXADO), imprimir(BAIXADO, 1, 1)]);
        let provisorio = b"\x1D(L\x0C\x000p0\x01\x011\x02\x00\x02\x00\x80\xC0\x1D(L\x02\x0002";
        assert_eq!(
            ler(provisorio),
            [
                Comando::GravarLogo(PROVISORIO, seta.clone()),
                imprimir(PROVISORIO, 1, 1)
            ]
        );
        let gravado =
            b"\x1D8L\x0D\x00\x00\x000C0AB1\x02\x00\x02\x001\x80\xC0\x1D(L\x06\x000EAB\x02\x01";
        assert_eq!(
            ler(gravado),
            [Comando::GravarLogo(*b"AB", seta), imprimir(*b"AB", 2, 1)]
        );
    }

    const BEMA_PADRAO: &[u8] = include_bytes!("../tests/fixtures/bematech-mp4200/padrao.bin");

    fn na_bematech(bytes: &[u8]) -> Vec<Comando> {
        Interpretador::novo(&BEMATECH_MP4200_TH).receber(bytes)
    }

    fn conjunto(protocolo: Protocolo, gravar: bool) -> Comando {
        let conjunto = BEMATECH_MP4200_TH.conjunto(protocolo).unwrap();
        Comando::Conjunto { conjunto, gravar }
    }

    #[test]
    fn le_o_que_o_driver_da_bematech_envia() {
        let comandos = na_bematech(BEMA_PADRAO);
        assert_eq!(comandos[0], conjunto(Protocolo::EscPos, false));
        let conta = |f: fn(&Comando) -> bool| comandos.iter().filter(|c| f(c)).count();
        assert_eq!(conta(|c| matches!(c, Comando::ImagemNaLinha(_))), 418);
        assert_eq!(conta(|c| matches!(c, Comando::IrPara(_))), 441);
        // A faixa de 24 pontos avança 48 meios pontos.
        assert_eq!(conta(|c| *c == Comando::AvancarPontos(24)), 30);
        assert_eq!(conta(|c| *c == Comando::AvancarPontos(12)), 2);
        let fim = &comandos[comandos.len() - 5..];
        assert_eq!(
            fim,
            [
                Comando::AvancarLinhas(1),
                Comando::AvancarLinhas(1),
                Comando::AvancarECortar(1),
                Comando::AbrirGaveta(1),
                Comando::AbrirGaveta(2),
            ]
        );
        assert!(!comandos.iter().any(|c| matches!(c, Comando::Texto(_))));
    }

    #[test]
    fn na_bematech_da_no_mesmo_receber_tudo_junto_ou_byte_a_byte() {
        let texto = b"\x1BE\x0Eab\x14\x1B!\x30c\x1Bt8\xC3\xA7\x1DkQ\x02\x08\x00\x01\x03\x00ok\x00\x1D\xF9 1\x1BM\x01d";
        for amostra in [BEMA_PADRAO, texto] {
            let mut interpretador = Interpretador::novo(&BEMATECH_MP4200_TH);
            let mut aos_poucos: Vec<Comando> = Vec::new();
            // Byte a byte, o texto vem em pedaços.
            for comando in amostra.iter().flat_map(|b| interpretador.receber(&[*b])) {
                match (aos_poucos.last_mut(), comando) {
                    (Some(Comando::Texto(antes)), Comando::Texto(mais)) => antes.extend(mais),
                    (_, comando) => aos_poucos.push(comando),
                }
            }
            assert_eq!(aos_poucos, na_bematech(amostra));
        }
    }

    #[test]
    fn qr_code_do_esc_bema_tambem_no_esc_pos_da_bematech() {
        // Como o escpos_buffer envia com 42 colunas: passa para o ESC/POS e manda o QR do ESC/Bema.
        let bytes = [
            &b"\x1D\xF950\x1Bt\x02\x1D\xF951\x1BM\x00\x1Bt\x02\x1Ba1"[..],
            b"\x1DkQ\x02\x08\x00\x01\x05\x00ok\x00\r\n\x1Ba0",
        ]
        .concat();
        let comandos = na_bematech(&bytes);
        let qr = comandos.iter().find_map(|c| match c {
            Comando::Qr(qr) => Some(qr),
            _ => None,
        });
        assert_eq!(
            qr.map(|qr| (&qr.dados[..], qr.modulo)),
            Some((&b"ok"[..], 4))
        );
        assert!(!comandos.iter().any(|c| matches!(c, Comando::Texto(_))));
        // A i9 não conhece.
        assert!(matches!(ler(b"\x1DkQ")[..], [Comando::Ignorado(_)]));
    }

    #[test]
    fn troca_de_conjunto_de_comandos() {
        let mut bema = Interpretador::novo(&BEMATECH_MP4200_TH);
        // No ESC/Bema, o ESC E não tem parâmetro: o 1 é texto.
        let negrito = b"\x1BE1";
        assert_eq!(
            bema.receber(negrito),
            [Comando::Negrito(true), Comando::Texto(b"1".into())]
        );
        // Como o escpos_buffer troca para o ESC/POS e escolhe a fonte C.
        assert_eq!(
            bema.receber(b"\x1D\xF951\x1BM\x00"),
            [conjunto(Protocolo::EscPos, true), Comando::Fonte(Fonte::C)]
        );
        assert_eq!(bema.receber(negrito), [Comando::Negrito(true)]);
        // Gravar o que já está em uso não muda nada na impressora, mas grava.
        assert_eq!(
            bema.receber(b"\x1D\xF95\x01"),
            [conjunto(Protocolo::EscPos, true)]
        );
        // Só por um tempo, e de volta.
        assert_eq!(
            bema.receber(b"\x1D\xF9 0\x1D\xF9C\x00"),
            [
                conjunto(Protocolo::EscBema, false),
                Comando::Responder(&[0])
            ]
        );
        assert_eq!(
            bema.receber(b"\x1D\xF9\x1F1\x1D\xF9C\x00"),
            [conjunto(Protocolo::EscPos, false), Comando::Responder(&[1])]
        );
        // Desligada, volta ao gravado.
        bema.receber(b"\x1D\xF9 0");
        bema.desligar();
        assert_eq!(bema.receber(negrito), [Comando::Negrito(true)]);
        // O que não é 0 nem 1 não troca nada.
        let invalido = bema.receber(b"\x1D\xF95\x07");
        assert_eq!(invalido, [Comando::Ignorado(b"\x1D\xF95\x07".into())]);
        // A i9 não conhece estes comandos.
        let i9 = ler(b"\x1D\xF951");
        assert!(!i9.iter().any(|c| matches!(c, Comando::Conjunto { .. })));
    }

    #[test]
    fn no_esc_bema_os_dados_dos_comandos_nao_viram_texto() {
        let comandos: [&[u8]; 14] = [
            // Gaveta e bip, como o escpos_buffer envia.
            b"\x1Bvx",
            b"\x1B\x80\x40",
            b"\x1B(A\x04\x00\x01\x64\x00\x00",
            // Imagens de 8 e de 24 pontos.
            b"\x1BK\x02\x00AB",
            b"\x1B*!\x01\x00ABC",
            b"\x1Bf0\x05",
            b"\x1Bc\x10\x00",
            b"\x1DkQ\x00\x02\x00\x00\x02\x00AB",
            b"\x1Dk\x80\x00\x01\x01\x00\x02\x00AB",
            b"\x1Dk\x84\x01\x00",
            // Rede, que o simulador não muda.
            b"\x1D\xF9S\x01\x0A\x00\x00\x01\x03ABC",
            b"\x1D\xF9W\x00\x00\x00\x02\x01ABC",
            b"\x1D\xF7\x04\x00\x27ABCD",
            b"\x1D\xF9D\x01\x02",
        ];
        for comando in comandos {
            // O ETX não faz nada no simulador: separa o comando do texto.
            let saida = na_bematech(&[comando, b"\x03ok"].concat());
            let Some(Comando::Texto(texto)) = saida.last() else {
                panic!("{comando:02X?} virou {saida:02X?}");
            };
            assert_eq!(texto, b"ok", "{comando:02X?} virou {saida:02X?}");
            assert_eq!(saida.len(), 2, "{comando:02X?} virou {saida:02X?}");
        }
    }

    #[test]
    fn le_os_comandos_do_esc_bema() {
        assert_eq!(
            na_bematech(b"\x1B!\x88\x1B4\x1BS\x01\x1BT\x0F\x12\x1BW1\x1Bd0"),
            [
                Comando::Negrito(true),
                Comando::Altura(1),
                Comando::Largura(1),
                Comando::Sublinhado(1),
                Comando::Italico(true),
                Comando::Indice(Indice::Subscrito),
                Comando::Indice(Indice::Nenhum),
                Comando::Fonte(Fonte::B),
                Comando::Fonte(Fonte::A),
                Comando::Largura(2),
                Comando::Altura(1),
            ]
        );
        let barras = |tipo, dados: &[u8]| Comando::Barras {
            tipo,
            dados: dados.into(),
        };
        assert_eq!(
            na_bematech(b"\x1DkI\x0312a\x1DkI\x04{C12\x1Dk\x16123\x00\x1Dk\x82\x02\x34\x35"),
            [
                barras(Tipo::Code128, b"{B12a"),
                barras(Tipo::Code128, b"{C12"),
                barras(Tipo::Msi, b"123"),
                barras(Tipo::Msi, b"45"),
            ]
        );
        let qr = na_bematech(b"\x1DkQ\x03\x0B\x05\x02\x04\x00ab\x00\x00");
        let esperado = Qr {
            modulo: 5,
            correcao: 3,
            versao: 5,
            dados: b"ab".into(),
        };
        assert_eq!(qr, [Comando::Qr(esperado)]);
        // ENQ responde; o CR só avança com ESC z.
        assert_eq!(
            na_bematech(b"\x05a\rb\x1Bz1\rc"),
            [
                Comando::Responder(&[0x29]),
                Comando::Texto(b"ab".into()),
                Comando::AvancarLinhas(1),
                Comando::Texto(b"c".into()),
            ]
        );
    }
}
