//! Executa os comandos: guarda a configuração, monta cada linha e a imprime no papel.

use std::collections::VecDeque;

use crate::escpos::{Alinhamento, Comando, Fonte};
use crate::fonte::Desenho;
use crate::modelo::Modelo;
use crate::pagina;
use crate::papel::Papel;

/// O papel não anda mais que isso (1 m) de uma vez.
const AVANCO_MAXIMO: usize = 8_000;

pub struct Impressora {
    modelo: &'static Modelo,
    /// Os comandos que esperam a vez.
    fila: VecDeque<Comando>,
    papel: Papel,
    config: Config,
    linha: Linha,
}

/// O que os comandos mudam. Dura até `ESC @` ou até desligar.
struct Config {
    fonte: Fonte,
    /// As letras dos bytes a partir de 80.
    pagina: &'static str,
    negrito: bool,
    sublinhado: usize,
    invertido: bool,
    largura: usize,
    altura: usize,
    entre_letras: usize,
    entre_linhas: usize,
    alinhamento: Alinhamento,
    margem: usize,
    area: usize,
    /// Em pontos, a partir da margem.
    tabulacoes: Vec<usize>,
}

impl Config {
    fn padrao(modelo: &Modelo) -> Self {
        Config {
            fonte: Fonte::default(),
            pagina: modelo.paginas[0].1,
            negrito: false,
            sublinhado: 0,
            invertido: false,
            largura: 1,
            altura: 1,
            entre_letras: 0,
            entre_linhas: modelo.altura_da_linha,
            alinhamento: Alinhamento::default(),
            margem: 0,
            area: modelo.impressao,
            // A cada 8 letras.
            tabulacoes: (1..).map(|n| n * 8 * 12).take(32).collect(),
        }
    }

    fn largura_da_letra(&self) -> usize {
        (Desenho::de(self.fonte).largura + self.entre_letras) * self.largura
    }
}

impl Impressora {
    pub fn nova(modelo: &'static Modelo) -> Self {
        Impressora {
            modelo,
            fila: VecDeque::new(),
            papel: Papel::novo(modelo),
            config: Config::padrao(modelo),
            linha: Linha::default(),
        }
    }

    pub fn modelo(&self) -> &'static Modelo {
        self.modelo
    }

    pub fn papel(&self) -> &Papel {
        &self.papel
    }

    /// O comando espera a vez: a impressora só o executa depois de imprimir o que veio antes.
    pub fn receber(&mut self, comando: Comando) {
        self.fila.push_back(comando);
    }

    /// Se ainda tem o que imprimir.
    pub fn ocupada(&self) -> bool {
        !self.fila.is_empty() || self.papel.andando()
    }

    /// Executa os comandos até o papel andar por tantas linhas. Devolve quantas andou.
    pub fn andar(&mut self, maximo: usize) -> usize {
        let mut andou = 0;
        while andou < maximo {
            andou += self.papel.andar(maximo - andou);
            if andou < maximo {
                match self.fila.pop_front() {
                    Some(comando) => self.executar(comando),
                    None => break,
                }
            }
        }
        andou
    }

    /// Para onde estiver, e esquece o que faltava e a configuração.
    pub fn desligar(&mut self) {
        self.fila.clear();
        self.papel.parar();
        self.reiniciar();
    }

    fn reiniciar(&mut self) {
        self.config = Config::padrao(self.modelo);
        self.linha = Linha::default();
    }

    fn executar(&mut self, comando: Comando) {
        let config = &mut self.config;
        match comando {
            Comando::Texto(bytes) => {
                for byte in bytes {
                    self.escrever(pagina::letra(self.config.pagina, byte));
                }
            }
            Comando::Tabular => {
                let aqui = self.linha.x;
                if let Some(parada) = config.tabulacoes.iter().copied().find(|p| *p > aqui) {
                    self.ir_para(parada);
                }
            }
            Comando::AvancarLinhas(n) => self.imprimir_linha(n * self.config.entre_linhas),
            Comando::AvancarPontos(n) => self.imprimir_linha(n),
            Comando::Linha {
                pontos,
                largura_dupla,
            } => self.imprimir_imagem(&pontos, largura_dupla),
            Comando::Cortar => {
                self.terminar_linha();
                self.papel.cortar();
            }
            Comando::AvancarECortar(pontos) => {
                self.terminar_linha();
                self.papel.avancar(self.modelo.ate_guilhotina + pontos);
                self.papel.cortar();
            }
            Comando::Fonte(fonte) => config.fonte = fonte,
            Comando::Negrito(sim) => config.negrito = sim,
            Comando::Sublinhado(espessura) => config.sublinhado = espessura,
            Comando::Invertido(sim) => config.invertido = sim,
            Comando::Tamanho { largura, altura } => {
                (config.largura, config.altura) = (largura, altura);
            }
            Comando::PaginaDeCodigo(n) => {
                match self.modelo.paginas.iter().find(|(numero, _)| *numero == n) {
                    Some((_, pagina)) => config.pagina = pagina,
                    None => eprintln!("página de código {n} ignorada"),
                }
            }
            Comando::EntreLetras(pontos) => config.entre_letras = pontos,
            Comando::EntreLinhas(pontos) => {
                config.entre_linhas = pontos.unwrap_or(self.modelo.altura_da_linha);
            }
            Comando::Tabulacoes(letras) => {
                let letra = config.largura_da_letra();
                let paradas = letras.iter().map(|n| usize::from(*n) * letra);
                config.tabulacoes = paradas.filter(|p| *p > 0).collect();
            }
            Comando::IrPara(x) => self.ir_para(x),
            Comando::Andar(pontos) => {
                if let Some(x) = self.linha.x.checked_add_signed(pontos) {
                    self.ir_para(x);
                }
            }
            // Estes três só valem no começo da linha.
            Comando::Alinhar(_) | Comando::Margem(_) | Comando::Area(_) if !self.linha.vazia() => {}
            Comando::Alinhar(alinhamento) => config.alinhamento = alinhamento,
            Comando::Margem(pontos) => config.margem = pontos.min(self.modelo.impressao),
            Comando::Area(pontos) => config.area = pontos,
            Comando::Reiniciar => self.reiniciar(),
            Comando::Ignorado(c) => eprintln!("comando ignorado: {c:02X?}"),
        }
    }

    /// A largura em que se imprime, em pontos.
    fn area(&self) -> usize {
        let cabe = self.modelo.impressao - self.config.margem;
        self.config.area.min(cabe)
    }

    /// Onde começa, na cabeça de impressão, o que tem esta largura.
    fn inicio(&self, largura: usize) -> usize {
        let sobra = self.area().saturating_sub(largura);
        self.config.margem
            + match self.config.alinhamento {
                Alinhamento::Esquerda => 0,
                Alinhamento::Centro => sobra / 2,
                Alinhamento::Direita => sobra,
            }
    }

    fn ir_para(&mut self, x: usize) {
        if x <= self.area() {
            self.linha.andar_ate(x);
        }
    }

    fn escrever(&mut self, letra: char) {
        let largura = self.config.largura_da_letra();
        if self.linha.x > 0 && self.linha.x + largura > self.area() {
            self.terminar_linha();
        }
        let config = &self.config;
        let pontos = Desenho::de(config.fonte).letra(letra);
        for (y, linha) in pontos.iter().rev().enumerate() {
            let negrito = if config.negrito { linha >> 1 } else { 0 };
            let sublinhado = y < config.sublinhado && !config.invertido;
            let linha = linha | negrito;
            for x in 0..largura {
                // Depois da letra vem o espaço até a próxima.
                let da_letra = linha.checked_shl((x / config.largura) as u32).unwrap_or(0);
                let preto = da_letra & 0x8000 != 0 || sublinhado;
                if preto != config.invertido {
                    for v in 0..config.altura {
                        self.linha.ponto(self.linha.x + x, y * config.altura + v);
                    }
                }
            }
        }
        self.linha.reservar(pontos.len() * config.altura);
        self.linha.andar_ate(self.linha.x + largura);
    }

    /// Imprime a linha se houver alguma, como faria o `\n`.
    fn terminar_linha(&mut self) {
        if !self.linha.vazia() {
            self.imprimir_linha(self.config.entre_linhas);
        }
    }

    /// Imprime a linha e avança o papel, contando desde o topo dela.
    fn imprimir_linha(&mut self, avanco: usize) {
        let linha = std::mem::take(&mut self.linha);
        let inicio = self.inicio(linha.largura);
        for pontos in linha.pontos.iter().rev() {
            let pretos = pontos.iter().enumerate().filter(|(_, preto)| **preto);
            self.papel.imprimir(pretos.map(|(x, _)| inicio + x));
        }
        let avanco = avanco.min(AVANCO_MAXIMO);
        self.papel
            .avancar(avanco.saturating_sub(linha.pontos.len()));
    }

    fn imprimir_imagem(&mut self, pontos: &[u8], largura_dupla: bool) {
        self.terminar_linha();
        let escala = if largura_dupla { 2 } else { 1 };
        // O que passa da área se perde.
        let largura = (pontos.len() * 8 * escala).min(self.area());
        let inicio = self.inicio(largura);
        let preto = |x: &usize| pontos[x / escala / 8] & (0x80 >> (x / escala % 8)) != 0;
        self.papel
            .imprimir((0..largura).filter(preto).map(|x| inicio + x));
    }
}

/// A linha que está sendo montada. Só vai para o papel quando termina.
#[derive(Default)]
struct Linha {
    /// Debaixo para cima, porque letras de alturas diferentes se alinham embaixo.
    pontos: Vec<Vec<bool>>,
    /// Onde entra a próxima letra.
    x: usize,
    /// Até onde já se escreveu.
    largura: usize,
}

impl Linha {
    fn vazia(&self) -> bool {
        self.largura == 0
    }

    fn andar_ate(&mut self, x: usize) {
        self.x = x;
        self.largura = self.largura.max(x);
    }

    fn reservar(&mut self, altura: usize) {
        if self.pontos.len() < altura {
            self.pontos.resize(altura, Vec::new());
        }
    }

    fn ponto(&mut self, x: usize, y: usize) {
        self.reservar(y + 1);
        let linha = &mut self.pontos[y];
        if linha.len() <= x {
            linha.resize(x + 1, false);
        }
        linha[x] = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escpos::Interpretador;
    use crate::modelo::ELGIN_I9;
    use crate::papel::{Conteudo, LINHAS_POR_TRECHO, MAXIMO_DE_TRECHOS};

    const PADRAO: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/padrao.bin");
    const CUPOM: &[u8] = include_bytes!("../tests/fixtures/texto/cupom.bin");
    const SEM_CORTE: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/sem-corte.bin");
    const LARGURA: usize = 72;
    const ATE_GUILHOTINA: usize = ELGIN_I9.ate_guilhotina;

    /// Executa na hora, sem esperar o papel sair.
    fn executar(impressora: &mut Impressora, comando: Comando) {
        impressora.receber(comando);
        impressora.andar(usize::MAX);
    }

    fn imprimir(bytes: &[u8]) -> Impressora {
        let mut impressora = Impressora::nova(&ELGIN_I9);
        for comando in Interpretador::default().receber(bytes) {
            executar(&mut impressora, comando);
        }
        impressora
    }

    /// Os pontos de cada cupom, do mais antigo ao que ainda não foi cortado.
    fn cupons(impressora: &Impressora) -> Vec<Vec<u8>> {
        let mut cupons = vec![Vec::new()];
        for trecho in impressora.papel.trechos() {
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
        let mut impressora = imprimir(SEM_CORTE);
        executar(&mut impressora, Comando::Cortar);
        let tudo = [em_branco(ATE_GUILHOTINA), pontos_do_driver(SEM_CORTE)].concat();
        let (antes, depois) = tudo.split_at(tudo.len() - ATE_GUILHOTINA * LARGURA);
        assert_eq!(cupons(&impressora), [antes, depois]);
        assert!(depois.iter().any(|b| *b != 0));
    }

    #[test]
    fn cortar_duas_vezes_nao_cria_cupom_vazio() {
        let mut impressora = imprimir(PADRAO);
        executar(&mut impressora, Comando::Cortar);
        assert_eq!(cupons(&impressora).len(), 2);
    }

    #[test]
    fn cupom_longo_se_divide_sem_perder_linhas() {
        let imagem = SEM_CORTE.repeat(20);
        let impressora = imprimir(&imagem);
        assert!(impressora.papel.trechos().len() > 5);
        for trecho in impressora.papel.trechos() {
            let Conteudo::Linhas(l) = &trecho.conteudo else {
                panic!("não houve corte");
            };
            assert!(l.len() <= LINHAS_POR_TRECHO * LARGURA);
        }
        let esperado = [em_branco(ATE_GUILHOTINA), pontos_do_driver(&imagem)].concat();
        assert_eq!(cupons(&impressora), [esperado]);

        // O corte acontece no meio de um trecho que já estava cheio.
        let mut impressora = impressora;
        executar(&mut impressora, Comando::Cortar);
        assert_eq!(
            cupons(&impressora).concat(),
            cupons(&imprimir(&imagem)).concat()
        );
    }

    #[test]
    fn alinha_e_dobra_a_imagem() {
        let linha = |alinhamento, largura_dupla| {
            let mut impressora = Impressora::nova(&ELGIN_I9);
            executar(&mut impressora, Comando::Alinhar(alinhamento));
            executar(
                &mut impressora,
                Comando::Linha {
                    pontos: vec![0b1100_0000, 0b0000_0011],
                    largura_dupla,
                },
            );
            cupons(&impressora)[0][ATE_GUILHOTINA * LARGURA..].to_vec()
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
        let mut impressora = Impressora::nova(&ELGIN_I9);
        executar(
            &mut impressora,
            Comando::Linha {
                pontos: vec![0xFF; 100],
                largura_dupla: true,
            },
        );
        assert_eq!(
            cupons(&impressora)[0][ATE_GUILHOTINA * LARGURA..],
            [0xFF; 72]
        );
    }

    /// A porta fica aberta na rede: nada do que chegue pode derrubar o simulador.
    #[test]
    fn bytes_aleatorios_nao_derrubam() {
        let mut semente = 1u32;
        let mut sorteio = || {
            semente = semente.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (semente >> 16) as u8
        };
        let (mut impressora, mut interpretador) =
            (Impressora::nova(&ELGIN_I9), Interpretador::default());
        for _ in 0..2_000 {
            let mut bytes: Vec<u8> = (0..40).map(|_| sorteio()).collect();
            let comandos: [&[u8]; 4] = [b"\x1Dv0", b"\x1DV", b"\x1Ba", b"\x1B("];
            let comeco = comandos[usize::from(sorteio()) % comandos.len()];
            bytes.splice(0..0, comeco.iter().copied());
            // Imagens pequenas, para que cheguem a se completar.
            (bytes[4], bytes[5], bytes[7]) = (bytes[4] % 4, 0, 0);
            for comando in interpretador.receber(&bytes) {
                executar(&mut impressora, comando);
            }
            interpretador.interromper();
        }
        assert!(impressora.papel.trechos().len() > 10);
    }

    /// O que foi impresso, sem o papel que já estava lá.
    struct Impresso(Vec<u8>);

    impl Impresso {
        fn de(bytes: &[u8]) -> Self {
            let cupons = cupons(&imprimir(bytes));
            Impresso(cupons[0][ATE_GUILHOTINA * LARGURA..].to_vec())
        }

        fn altura(&self) -> usize {
            self.0.len() / LARGURA
        }

        fn preto(&self, x: usize, y: usize) -> bool {
            self.0[y * LARGURA + x / 8] & (0x80 >> (x % 8)) != 0
        }

        /// Reconhece as letras impressas a partir deste ponto. Um `?` não se parece com nenhuma.
        fn ler(&self, inicio: usize, topo: usize, fonte: Fonte) -> String {
            let desenho = Desenho::de(fonte);
            let altura = desenho.letra(' ').len();
            let reconhecer = |x: usize| {
                let impressa: Vec<u16> = (topo..topo + altura)
                    .map(|y| {
                        (0..desenho.largura)
                            .filter(|i| self.preto(x + i, y))
                            .fold(0, |linha, i| linha | 0x8000 >> i)
                    })
                    .collect();
                let letras = ELGIN_I9
                    .paginas
                    .iter()
                    .flat_map(|(_, pagina)| (0x20..=0xFF).map(|byte| pagina::letra(pagina, byte)));
                let mut iguais = letras.filter(|l| desenho.letra(*l) == impressa);
                iguais.next().unwrap_or('?')
            };
            let celulas = (inicio..).step_by(desenho.largura);
            let cabem = (LARGURA * 8 - inicio) / desenho.largura;
            let texto: String = celulas.take(cabem).map(reconhecer).collect();
            texto.trim_end().to_string()
        }

        fn linha(&self, topo: usize) -> String {
            self.ler(0, topo, Fonte::A)
        }
    }

    #[test]
    fn cupom_de_48_colunas_com_acentos_sai_alinhado() {
        let cupom = Impresso::de(CUPOM);
        let esperado = [
            (48, "        Praça da Conceição, 100 - Centro"),
            (108, "────────────────────────────────────────────────"),
            (168, "1 x Pão francês com maçã                   12,50"),
            (198, "2 x Café à moda da avó                     17,00"),
            (228, "1 x Água sem gás                            5,00"),
            (258, "3 x Pão de queijo mineiro                  13,50"),
            (366, "Cartão de débito                           48,00"),
            (456, "troco não disponível; é só retirar no balcão."),
            (636, "WPC1252: ação, coração, “aspas” e € 10,00"),
            (666, "PC860:   ação, coração, avô, pêssego"),
        ];
        for (topo, texto) in esperado {
            assert_eq!(cupom.linha(topo), texto);
        }
        assert_eq!(
            cupom.ler(0, 606, Fonte::B),
            "Fonte menor: 64 colunas. Ação, coração, pêssego, Ünico, àéîõú."
        );
    }

    #[test]
    fn o_texto_nao_depende_de_como_os_bytes_chegam() {
        let (mut impressora, mut interpretador) =
            (Impressora::nova(&ELGIN_I9), Interpretador::default());
        for byte in CUPOM {
            for comando in interpretador.receber(&[*byte]) {
                executar(&mut impressora, comando);
            }
        }
        assert_eq!(cupons(&impressora), cupons(&imprimir(CUPOM)));
    }

    #[test]
    fn o_que_nao_cabe_vai_para_a_linha_de_baixo() {
        let a = Impresso::de(&[&[b'x'; 49][..], b"\n"].concat());
        assert_eq!(a.linha(0), "x".repeat(48));
        assert_eq!(a.linha(30), "x");
        assert_eq!(a.altura(), 60);

        let b = Impresso::de(&[b"\x1BM\x01", &[b'x'; 65][..], b"\n"].concat());
        assert_eq!(b.ler(0, 0, Fonte::B), "x".repeat(64));
        assert_eq!(b.ler(0, 30, Fonte::B), "x");

        // Largura dupla: metade das colunas.
        let dupla = Impresso::de(&[b"\x1D!\x10", &[b'x'; 24][..], b"\n"].concat());
        assert_eq!(dupla.altura(), 30);
    }

    #[test]
    fn aumenta_a_letra() {
        let (normal, grande) = (Impresso::de(b"A\n"), Impresso::de(b"\x1D!\x21A\n"));
        for (x, y) in (0..48).flat_map(|y| (0..36).map(move |x| (x, y))) {
            assert_eq!(grande.preto(x, y), normal.preto(x / 3, y / 2));
        }
        // O mesmo pelo comando que junta vários estilos.
        let (um, outro) = (b"\x1D!\x11\x1BE\x01A\n", b"\x1B!\x38A\n");
        assert_eq!(Impresso::de(um).0, Impresso::de(outro).0);
    }

    #[test]
    fn letras_de_alturas_diferentes_se_alinham_embaixo() {
        let impresso = Impresso::de(b"\x1D!\x01A\x1D!\x00B\x1BM\x01C\n");
        assert_eq!(impresso.ler(12, 24, Fonte::A), "B?");
        assert_eq!(impresso.ler(24, 31, Fonte::B), "C");
        assert!((0..24).all(|y| (12..33).all(|x| !impresso.preto(x, y))));
    }

    #[test]
    fn negrito_sublinhado_e_invertido() {
        let normal = Impresso::de(b"A\n");
        let negrito = Impresso::de(b"\x1BE\x01A\x1BE\x00A\n");
        let sublinhado = Impresso::de(b"\x1B-\x02A\x1B-\x00A\n");
        let invertido = Impresso::de(b"\x1DB\x01A\x1DB\x00A\n");
        for (x, y) in (0..24).flat_map(|y| (0..12).map(move |x| (x, y))) {
            let preto = normal.preto(x, y);
            let vizinho = x > 0 && normal.preto(x - 1, y);
            assert_eq!(negrito.preto(x, y), preto || vizinho);
            assert_eq!(sublinhado.preto(x, y), preto || y >= 22);
            assert_eq!(invertido.preto(x, y), !preto);
            for estilo in [&negrito, &sublinhado, &invertido] {
                assert_eq!(estilo.preto(12 + x, y), preto, "voltou ao normal");
            }
        }
    }

    #[test]
    fn alinha_o_texto() {
        let centro = Impresso::de(b"\x1Ba\x01AB\n");
        assert_eq!(centro.ler(276, 0, Fonte::A), "AB");
        let direita = Impresso::de(b"\x1Ba\x02AB\n");
        assert_eq!(direita.ler(552, 0, Fonte::A), "AB");
        // No meio da linha já é tarde.
        let tarde = Impresso::de(b"A\x1Ba\x02B\n");
        assert_eq!(tarde.linha(0), "AB");
    }

    #[test]
    fn margem_area_e_posicao() {
        let estreito = Impresso::de(b"\x1DL\x18\x00\x1DW\x3C\x00123456\n");
        assert_eq!(estreito.linha(0), "  12345");
        assert_eq!(estreito.linha(30), "  6");
        // Ao centro da área, e não do papel.
        let centro = Impresso::de(b"\x1DL\x18\x00\x1DW\x3C\x00\x1Ba\x01123\n");
        assert_eq!(centro.linha(0), "   123");

        let pulou = Impresso::de(b"A\x1B$\x78\x00B\x1B\\\xE8\xFFC\n");
        assert_eq!(pulou.linha(0), "A        CB");
        let longe_demais = Impresso::de(b"A\x1B$\xFF\xFFB\n");
        assert_eq!(longe_demais.linha(0), "AB");
        // Uma área em que não cabe nem uma letra não trava.
        Impresso::de(b"\x1DW\x00\x00ABC\n\x1DL\xFF\xFFABC\n");
    }

    #[test]
    fn tabulacoes() {
        let padrao = Impresso::de(b"a\tb\tc\n");
        assert_eq!(padrao.linha(0), "a       b       c");
        let seguidas = Impresso::de(b"\t\ta\n");
        assert_eq!(seguidas.linha(0), format!("{}a", " ".repeat(16)));
        let escolhidas = Impresso::de(b"\x1BD\x03\x06\x00a\tb\tc\td\n");
        assert_eq!(escolhidas.linha(0), "a  b  cd");
        let nenhuma = Impresso::de(b"\x1BD\x00a\tb\n");
        assert_eq!(nenhuma.linha(0), "ab");
    }

    #[test]
    fn avanco_do_papel() {
        let altura = |bytes: &[u8]| Impresso::de(bytes).altura();
        assert_eq!(altura(b"\n"), 30);
        assert_eq!(altura(b"A\r\n"), 30);
        assert_eq!(altura(b"A\x1Bd\x03"), 90);
        assert_eq!(altura(b"A\x1BJ\x32"), 50);
        assert_eq!(altura(b"\x1B3\x3CA\n\x1B2A\n"), 60 + 30);
        // O papel anda ao menos a altura da letra.
        assert_eq!(altura(b"A\x1BJ\x01"), 24);
        assert_eq!(altura(b"\x1D!\x01A\n"), 48);
        assert_eq!(altura(b"A"), 0, "a linha ainda não terminou");
        assert_eq!(altura(b"\x1B3\xFF\x1Bd\xFF"), AVANCO_MAXIMO);
    }

    #[test]
    fn imagem_e_corte_terminam_a_linha() {
        let impresso = Impresso::de(b"A\x1Dv0\x00\x01\x00\x01\x00\xFF");
        assert_eq!(impresso.linha(0), "A");
        assert_eq!(impresso.altura(), 31);
        let cortado = Impresso::de(b"A\x1DVB\x00");
        assert_eq!(cortado.linha(0), "A");
    }

    #[test]
    fn reiniciar_esquece_a_configuracao_e_a_linha() {
        let impresso = Impresso::de(b"\x1D!\x11\x1Ba\x02\x1BE\x01ABC\x1B@D\n");
        assert_eq!(impresso.linha(0), "D");
        assert_eq!(impresso.altura(), 30);
    }

    #[test]
    fn historico_tem_limite() {
        let mut impressora = Impressora::nova(&ELGIN_I9);
        for _ in 0..MAXIMO_DE_TRECHOS {
            executar(&mut impressora, Comando::AvancarPontos(LINHAS_POR_TRECHO));
        }
        let trechos = impressora.papel.trechos();
        assert!(trechos.len() <= MAXIMO_DE_TRECHOS);
        assert!(trechos.len() >= MAXIMO_DE_TRECHOS * 9 / 10);
    }

    #[test]
    fn texto_aleatorio_nao_derruba() {
        let mut semente = 7u32;
        let mut sorteio = || {
            semente = semente.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (semente >> 16) as u8
        };
        let (mut impressora, mut interpretador) =
            (Impressora::nova(&ELGIN_I9), Interpretador::default());
        for _ in 0..3_000 {
            let prefixo = [0x10, 0x1B, 0x1C, 0x1D][usize::from(sorteio() % 4)];
            let letra = b' ' + sorteio() % 95;
            let mut bytes = vec![prefixo, letra, sorteio(), sorteio() % 4];
            // De vez em quando, tudo volta ao normal.
            if sorteio() % 16 == 0 {
                bytes.extend(b"\x1B@");
            }
            bytes.extend((0..sorteio() % 60).map(|_| sorteio()));
            for comando in interpretador.receber(&bytes) {
                executar(&mut impressora, comando);
            }
            interpretador.interromper();
        }
        assert!(impressora.papel.trechos().len() > 10);
    }

    #[test]
    fn o_papel_sai_aos_poucos() {
        let mut impressora = Impressora::nova(&ELGIN_I9);
        for comando in Interpretador::default().receber(b"A\n\x1DVB\x00B\n") {
            impressora.receber(comando);
        }
        let no_papel = |i: &Impressora| {
            let alturas = cupons(i).into_iter().map(|c| c.len() / LARGURA);
            alturas.collect::<Vec<_>>()
        };
        assert_eq!(no_papel(&impressora), [96], "nada saiu ainda");
        assert_eq!(impressora.andar(10), 10);
        assert_eq!(no_papel(&impressora), [96 + 10]);
        assert_eq!(impressora.andar(100), 100);
        assert_eq!(
            no_papel(&impressora),
            [96 + 110],
            "ainda não chegou ao corte"
        );
        assert!(impressora.ocupada());
        // 30 da linha e 96 até a guilhotina, o corte, e mais 30 da outra linha.
        assert_eq!(impressora.andar(1_000), 30 + 96 + 30 - 110);
        assert_eq!(no_papel(&impressora), [96 + 30, 96 + 30]);
        assert!(!impressora.ocupada());
    }

    #[test]
    fn desligar_para_no_meio_do_cupom() {
        let mut impressora = Impressora::nova(&ELGIN_I9);
        for comando in Interpretador::default().receber(b"\x1Ba\x02A\nB\nC") {
            impressora.receber(comando);
        }
        impressora.andar(40);
        impressora.desligar();
        assert!(!impressora.ocupada());
        // Ligada de novo, não imprime o que faltava nem lembra do alinhamento.
        executar(&mut impressora, Comando::Texto(b"D".into()));
        executar(&mut impressora, Comando::AvancarLinhas(1));
        let tudo = &cupons(&impressora)[0][ATE_GUILHOTINA * LARGURA..];
        let impresso = Impresso(tudo.to_vec());
        assert_eq!(impresso.altura(), 40 + 30);
        assert_eq!(impresso.linha(40), "D");
    }
}
