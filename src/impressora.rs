//! Executa os comandos: guarda a configuração, monta cada linha e a imprime no papel.

use std::collections::{HashMap, VecDeque};

use crate::barras::{Barras, Tipo};
use crate::codigos::{Figura, Pdf417, Qr};
use crate::escpos::{Alinhamento, Bip, Comando, Fonte, Indice};
use crate::fonte::Desenho;
use crate::imagem::{self, Imagem};
use crate::modelo::{Conjunto, Modelo, Protocolo};
use crate::pagina::{self, Pagina};
use crate::papel::Papel;

/// O papel não anda mais que isso (1 m) de uma vez.
const AVANCO_MAXIMO: usize = 8_000;

/// Como cada logo tem até 1 MB, isto limita a memória que ocupam.
const MAXIMO_DE_LOGOS: usize = 64;

/// O que a impressora faz e não sai no papel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aviso {
    /// A gaveta 1 ou a 2 abriu.
    Gaveta(u8),
    Bip(Bip),
}

pub struct Impressora {
    modelo: &'static Modelo,
    /// O conjunto de comandos em uso.
    conjunto: &'static Conjunto,
    /// O que vale ao ligar.
    gravado: &'static Conjunto,
    /// Os comandos que esperam a vez.
    fila: VecDeque<Comando>,
    papel: Papel,
    config: Config,
    linha: Linha,
    /// O começo de uma letra em UTF-8 que ainda não chegou inteira.
    pendente: Vec<u8>,
    /// Ficam gravados mesmo ao desligar.
    logos: HashMap<[u8; 2], Imagem>,
    /// O que enviar a quem está imprimindo.
    respostas: Vec<u8>,
    /// O que a janela ainda não mostrou.
    avisos: Vec<Aviso>,
}

/// O que os comandos mudam. Dura até `ESC @` ou até desligar.
struct Config {
    fonte: Fonte,
    pagina: Pagina,
    negrito: bool,
    italico: bool,
    sublinhado: usize,
    invertido: bool,
    indice: Indice,
    largura: usize,
    altura: usize,
    /// Largura e altura dupla que só valem até o fim da linha.
    larga_na_linha: bool,
    alta_na_linha: bool,
    entre_letras: usize,
    entre_linhas: usize,
    alinhamento: Alinhamento,
    margem: usize,
    area: usize,
    /// Onde a linha acaba, a partir da borda esquerda.
    fim: usize,
    /// Em pontos, a partir da margem.
    tabulacoes: Vec<usize>,
    altura_das_barras: usize,
    modulo_das_barras: usize,
    margem_das_barras: usize,
    legenda_acima: bool,
    legenda_abaixo: bool,
    fonte_da_legenda: Fonte,
    qr: Qr,
    pdf417: Pdf417,
}

impl Config {
    fn padrao(modelo: &Modelo, conjunto: &Conjunto) -> Self {
        let letra = Desenho::de(conjunto.fontes[0]).meios / 2;
        Config {
            fonte: conjunto.fontes[0],
            pagina: conjunto.paginas[0].1,
            negrito: false,
            italico: false,
            sublinhado: 0,
            invertido: false,
            indice: Indice::Nenhum,
            largura: 1,
            altura: 1,
            larga_na_linha: false,
            alta_na_linha: false,
            entre_letras: 0,
            entre_linhas: modelo.altura_da_linha,
            alinhamento: Alinhamento::default(),
            margem: 0,
            area: conjunto.impressao,
            fim: conjunto.impressao,
            // A cada 8 letras.
            tabulacoes: (1..).map(|n| n * 8 * letra).take(32).collect(),
            altura_das_barras: conjunto.altura_das_barras,
            modulo_das_barras: 3,
            margem_das_barras: 0,
            legenda_acima: conjunto.legenda_acima,
            legenda_abaixo: false,
            fonte_da_legenda: conjunto.fontes[0],
            qr: Qr::default(),
            pdf417: Pdf417::default(),
        }
    }

    /// Quantas vezes a letra aumenta, na largura e na altura.
    fn escala(&self) -> (usize, usize) {
        let dobra = |na_linha: bool, n: usize| if na_linha { n.max(2) } else { n };
        (
            dobra(self.larga_na_linha, self.largura),
            dobra(self.alta_na_linha, self.altura),
        )
    }

    /// O espaço que uma letra ocupa na linha, em meios pontos.
    fn meios_da_letra(&self) -> usize {
        (Desenho::de(self.fonte).meios + 2 * self.entre_letras) * self.escala().0
    }

    /// Quantos pontos ocupam tantas letras.
    fn letras(&self, n: usize) -> usize {
        n * self.meios_da_letra() / 2
    }

    /// As linhas de pontos da letra, com os estilos que mudam o desenho dela.
    fn estilo(&self, pontos: &[u16]) -> Vec<u16> {
        let altura = pontos.len();
        let mut linhas = match self.indice {
            Indice::Nenhum => pontos.to_vec(),
            // Metade da altura, juntando as linhas duas a duas para não perder os traços finos.
            Indice::Sobrescrito | Indice::Subscrito => {
                let metade: Vec<u16> = pontos
                    .chunks(2)
                    .map(|par| par.iter().fold(0, |a, b| a | b))
                    .collect();
                let vazio = vec![0; altura - metade.len()];
                match self.indice {
                    Indice::Sobrescrito => [metade, vazio].concat(),
                    _ => [vazio, metade].concat(),
                }
            }
        };
        for (y, linha) in linhas.iter_mut().enumerate() {
            if self.italico {
                // O alto da letra vai até 3 pontos para a direita.
                *linha >>= (altura - 1 - y) / 6;
            }
            if self.negrito {
                *linha |= *linha >> 1;
            }
        }
        linhas
    }
}

impl Impressora {
    pub fn nova(modelo: &'static Modelo) -> Self {
        let conjunto = &modelo.conjuntos[0];
        Impressora {
            modelo,
            conjunto,
            gravado: conjunto,
            fila: VecDeque::new(),
            papel: Papel::novo(modelo),
            config: Config::padrao(modelo, conjunto),
            linha: Linha::default(),
            pendente: Vec::new(),
            logos: HashMap::new(),
            respostas: Vec::new(),
            avisos: Vec::new(),
        }
    }

    pub fn modelo(&self) -> &'static Modelo {
        self.modelo
    }

    pub fn conjunto(&self) -> &'static Conjunto {
        self.conjunto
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

    /// O que falta enviar a quem está imprimindo.
    pub fn respostas(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.respostas)
    }

    /// O que aconteceu desde a última vez, para a janela mostrar.
    pub fn avisos(&mut self) -> Vec<Aviso> {
        std::mem::take(&mut self.avisos)
    }

    /// Para onde estiver, e esquece o que faltava e a configuração. Liga de novo com o conjunto de
    /// comandos gravado.
    pub fn desligar(&mut self) {
        // A gravação vale mesmo que o comando ainda esperasse a vez.
        for comando in self.fila.drain(..) {
            if let Comando::Conjunto {
                conjunto,
                gravar: true,
            } = comando
            {
                self.gravado = conjunto;
            }
        }
        self.papel.parar();
        self.conjunto = self.gravado;
        self.reiniciar();
    }

    /// Outra impressora no lugar: o papel impresso fica, e o resto é dela.
    pub fn trocar_modelo(&mut self, modelo: &'static Modelo) {
        self.desligar();
        self.modelo = modelo;
        self.conjunto = &modelo.conjuntos[0];
        self.gravado = self.conjunto;
        self.papel.trocar_modelo(modelo);
        self.logos.clear();
        self.reiniciar();
    }

    fn reiniciar(&mut self) {
        self.config = Config::padrao(self.modelo, self.conjunto);
        self.linha = Linha::default();
        self.pendente.clear();
    }

    fn executar(&mut self, comando: Comando) {
        let config = &mut self.config;
        match comando {
            Comando::Texto(bytes) => {
                for letra in pagina::letras(config.pagina, &mut self.pendente, &bytes) {
                    self.escrever(letra);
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
            } => {
                self.terminar_linha();
                let escala = if largura_dupla { 2 } else { 1 };
                self.imprimir_faixa(&pontos, pontos.len() * 8, escala);
            }
            Comando::ImagemNaLinha(imagem) => self.encaixar(&imagem),
            Comando::GravarLogo(chave, imagem) => {
                if self.logos.len() < MAXIMO_DE_LOGOS || self.logos.contains_key(&chave) {
                    self.logos.insert(chave, imagem);
                }
            }
            Comando::ImprimirLogo {
                chave,
                largura,
                altura,
            } => match self.logos.get(&chave) {
                Some(logo) => {
                    let logo = logo.ampliar(1, altura);
                    self.terminar_linha();
                    for linha in logo.linhas() {
                        self.imprimir_faixa(linha, logo.largura, largura);
                    }
                }
                None => eprintln!("logo {chave:02X?} não gravado"),
            },
            Comando::Barras { tipo, dados } => self.imprimir_barras(tipo, &dados),
            Comando::AlturaDasBarras(pontos) => config.altura_das_barras = pontos,
            Comando::ModuloDasBarras(pontos) => config.modulo_das_barras = pontos,
            Comando::MargemDasBarras(pontos) => config.margem_das_barras = pontos,
            Comando::LegendaDasBarras { acima, abaixo } => {
                (config.legenda_acima, config.legenda_abaixo) = (acima, abaixo);
            }
            Comando::FonteDaLegenda(fonte) => config.fonte_da_legenda = fonte,
            Comando::ModuloDoQr(pontos) => config.qr.modulo = pontos,
            Comando::CorrecaoDoQr(nivel) => config.qr.correcao = nivel,
            Comando::DadosDoQr(dados) => config.qr.dados = dados,
            Comando::ImprimirQr => {
                let (figura, modulo) = (config.qr.gerar(), config.qr.modulo);
                self.imprimir_figura(figura, modulo, modulo);
            }
            Comando::Qr(qr) => self.imprimir_figura(qr.gerar(), qr.modulo, qr.modulo),
            Comando::ColunasDoPdf417(n) => config.pdf417.colunas = n,
            Comando::LinhasDoPdf417(n) => config.pdf417.linhas = n,
            Comando::ModuloDoPdf417(pontos) => config.pdf417.modulo = pontos,
            Comando::AlturaDoPdf417(modulos) => config.pdf417.altura = modulos,
            Comando::CorrecaoDoPdf417(correcao) => config.pdf417.correcao = correcao,
            Comando::DadosDoPdf417(dados) => config.pdf417.dados = dados,
            Comando::ImprimirPdf417 => {
                let figura = self.config.pdf417.gerar(self.area());
                let (modulo, altura) = (self.config.pdf417.modulo, self.config.pdf417.altura);
                self.imprimir_figura(figura, modulo, modulo * altura);
            }
            Comando::Pdf417 { mut codigo, altura } => {
                let area = self.area();
                // Com colunas demais para a largura, a impressora escolhe outras.
                let figura = codigo.gerar(area).or_else(|| {
                    codigo.colunas = 0;
                    codigo.gerar(area)
                });
                self.imprimir_figura(figura, codigo.modulo, altura);
            }
            Comando::Responder(bytes) => self.respostas.extend(bytes),
            Comando::AbrirGaveta(n) => self.avisos.push(Aviso::Gaveta(n)),
            Comando::Bipar(bip) => self.avisos.push(Aviso::Bip(bip)),
            Comando::Identificar(n) => self.identificar(n),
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
            Comando::Italico(sim) => config.italico = sim,
            Comando::Sublinhado(espessura) => config.sublinhado = espessura,
            Comando::Invertido(sim) => config.invertido = sim,
            Comando::Indice(indice) => config.indice = indice,
            Comando::Tamanho { largura, altura } => {
                (config.largura, config.altura) = (largura, altura);
            }
            Comando::Largura(n) => config.largura = n,
            Comando::Altura(n) => config.altura = n,
            Comando::LargaNaLinha(sim) => config.larga_na_linha = sim,
            Comando::AltaNaLinha => config.alta_na_linha = true,
            Comando::PaginaDeCodigo(pagina) => {
                config.pagina = pagina;
                self.pendente.clear();
            }
            Comando::EntreLetras(pontos) => config.entre_letras = pontos,
            Comando::EntreLinhas(pontos) => {
                config.entre_linhas = pontos.unwrap_or(self.modelo.altura_da_linha);
            }
            Comando::Tabulacoes(letras) => {
                let paradas = letras.iter().map(|n| config.letras((*n).into()));
                config.tabulacoes = paradas.filter(|p| *p > 0).collect();
            }
            Comando::IrPara(x) => self.ir_para(x),
            Comando::Andar(pontos) => {
                if let Some(x) = self.linha.x.checked_add_signed(pontos) {
                    self.ir_para(x);
                }
            }
            Comando::PularLetras(n) => {
                let x = self.linha.x + self.config.letras(n);
                self.ir_para(x);
            }
            // No ESC/POS, estes três só valem no começo da linha.
            Comando::Alinhar(_) | Comando::Margem(_) | Comando::Area(_)
                if self.conjunto.protocolo == Protocolo::EscPos && !self.linha.vazia() => {}
            Comando::Alinhar(alinhamento) => config.alinhamento = alinhamento,
            Comando::Margem(pontos) => config.margem = pontos.min(self.conjunto.impressao),
            Comando::MargemEmLetras(n) => {
                config.margem = config.letras(n).min(self.conjunto.impressao);
            }
            Comando::Area(pontos) => config.area = pontos,
            Comando::FimEmLetras(0) => config.fim = self.conjunto.impressao,
            Comando::FimEmLetras(n) => config.fim = config.letras(n),
            Comando::ApagarLinha => self.linha = Linha::default(),
            Comando::Reiniciar => self.reiniciar(),
            Comando::Conjunto { conjunto, gravar } => {
                if gravar {
                    self.gravado = conjunto;
                }
                if conjunto.protocolo != self.conjunto.protocolo {
                    self.conjunto = conjunto;
                    self.reiniciar();
                }
            }
            Comando::Ignorado(c) => eprintln!("comando ignorado: {c:02X?}"),
        }
    }

    /// A largura em que se imprime, em pontos.
    fn area(&self) -> usize {
        let config = &self.config;
        let cabe = self.conjunto.impressao.saturating_sub(config.margem);
        let ate_o_fim = config.fim.saturating_sub(config.margem);
        config.area.min(cabe).min(ate_o_fim)
    }

    /// Onde começa, na largura de impressão, o que tem esta largura.
    fn inicio(&self, largura: usize) -> usize {
        let sobra = self.area().saturating_sub(largura);
        self.config.margem
            + match self.config.alinhamento {
                Alinhamento::Esquerda => 0,
                Alinhamento::Centro => sobra / 2,
                Alinhamento::Direita => sobra,
            }
    }

    /// Imprime uma linha de pontos. A cabeça fica no meio do papel, e o que passa dela se perde.
    fn no_papel(&mut self, pretos: impl Iterator<Item = usize>) {
        let largura = self.conjunto.impressao;
        let cabeca = (self.modelo.papel - largura) / 2;
        self.papel
            .imprimir(pretos.filter(|x| *x < largura).map(|x| cabeca + x));
    }

    fn ir_para(&mut self, x: usize) {
        if x <= self.area() {
            self.linha.andar_ate(x);
        }
    }

    fn escrever(&mut self, letra: char) {
        let meios = self.config.meios_da_letra();
        if self.linha.x > 0 && self.linha.meios() + meios > self.area() * 2 {
            self.terminar_linha();
        }
        let config = &self.config;
        let desenho = Desenho::de(config.fonte);
        let (largura, altura) = config.escala();
        let linhas = config.estilo(desenho.letra(letra));
        // Onde vão o fundo do invertido e o sublinhado. A letra inclinada pode passar daí.
        let celula = (desenho.largura + config.entre_letras) * largura;
        let alcance = celula.max(16 * largura);
        let inicio = self.linha.x;
        for (y, linha) in linhas.iter().rev().enumerate() {
            let sublinhado = y < config.sublinhado && !config.invertido;
            for x in 0..alcance {
                let da_letra = linha.checked_shl((x / largura) as u32).unwrap_or(0) & 0x8000 != 0;
                let preto = match x < celula {
                    true => (da_letra || sublinhado) != config.invertido,
                    false => da_letra && !config.invertido,
                };
                if preto {
                    for v in 0..altura {
                        self.linha.ponto(inicio + x, y * altura + v);
                    }
                }
            }
        }
        self.linha.reservar(linhas.len() * altura);
        self.linha.avancar_meios(meios);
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
            self.no_papel(pretos.map(|(x, _)| inicio + x));
        }
        let avanco = avanco.min(AVANCO_MAXIMO);
        self.papel
            .avancar(avanco.saturating_sub(linha.pontos.len()));
        (self.config.larga_na_linha, self.config.alta_na_linha) = (false, false);
    }

    /// Imprime uma linha de pontos, tantas vezes mais larga.
    fn imprimir_faixa(&mut self, pontos: &[u8], largura: usize, escala: usize) {
        // O que passa da área se perde.
        let largura = (largura * escala).min(self.area());
        let inicio = self.inicio(largura);
        let pretos = (0..largura).filter(|x| imagem::preto(pontos, x / escala));
        self.no_papel(pretos.map(|x| inicio + x));
    }

    /// Põe a imagem na linha, depois do que já foi escrito.
    fn encaixar(&mut self, imagem: &Imagem) {
        let inicio = self.linha.x;
        let largura = imagem.largura.min(self.area().saturating_sub(inicio));
        for (y, pontos) in imagem.linhas().rev().enumerate() {
            for x in (0..largura).filter(|x| imagem::preto(pontos, *x)) {
                self.linha.ponto(inicio + x, y);
            }
            self.linha.reservar(y + 1);
            self.linha.andar_ate(inicio + largura);
        }
    }

    fn imprimir_barras(&mut self, tipo: Tipo, dados: &[u8]) {
        let config = &self.config;
        let Some(barras) = Barras::gerar(tipo, dados, config.modulo_das_barras) else {
            eprintln!("código de barras {tipo:?} com dados inválidos: {dados:02X?}");
            return;
        };
        let mut linha = Vec::new();
        for (i, largura) in barras.larguras.iter().enumerate() {
            linha.resize(linha.len() + largura, i % 2 == 0);
        }
        let largura = linha.len();
        let legenda = self.escrever_legenda(&barras.legenda, largura);
        let mut linhas = Vec::new();
        if config.legenda_acima {
            linhas.extend(legenda.iter().map(|l| (l.clone(), 1)));
        }
        linhas.push((linha, config.altura_das_barras));
        if config.legenda_abaixo {
            linhas.extend(legenda.iter().map(|l| (l.clone(), 1)));
        }
        // A margem das barras é um espaço antes de tudo.
        let margem = config.margem_das_barras;
        for (linha, _) in &mut linhas {
            linha.splice(0..0, std::iter::repeat_n(false, margem));
        }
        self.imprimir_codigo(margem + largura, &linhas);
    }

    /// As linhas de pontos do texto, centralizado nesta largura.
    fn escrever_legenda(&self, texto: &str, largura: usize) -> Figura {
        let desenho = Desenho::de(self.config.fonte_da_legenda);
        let ocupa = (texto.chars().count() * desenho.meios).div_ceil(2);
        let inicio = largura.saturating_sub(ocupa) / 2;
        let mut linhas = vec![vec![false; inicio]; desenho.altura()];
        for (i, letra) in texto.chars().enumerate() {
            let esquerda = inicio + i * desenho.meios / 2;
            for (linha, pontos) in linhas.iter_mut().zip(desenho.letra(letra)) {
                linha.resize(linha.len().max(esquerda + desenho.largura), false);
                for x in (0..desenho.largura).filter(|x| pontos & (0x8000 >> x) != 0) {
                    linha[esquerda + x] = true;
                }
            }
        }
        linhas
    }

    /// Imprime um código de duas dimensões, com módulos deste tamanho.
    fn imprimir_figura(&mut self, figura: Option<Figura>, largura: usize, altura: usize) {
        let Some(figura) = figura else {
            eprintln!("código vazio ou com dados demais");
            return;
        };
        let ampliar = |linha: &Vec<bool>| {
            let pontos = linha.iter().flat_map(|p| std::iter::repeat_n(*p, largura));
            (pontos.collect(), altura)
        };
        let linhas: Vec<(Vec<bool>, usize)> = figura.iter().map(ampliar).collect();
        self.imprimir_codigo(linhas[0].0.len(), &linhas);
    }

    /// Imprime linhas de pontos, cada uma repetida tantas vezes. Se não cabem, não imprime nada.
    fn imprimir_codigo(&mut self, largura: usize, linhas: &[(Vec<bool>, usize)]) {
        self.terminar_linha();
        if largura > self.area() {
            eprintln!("código largo demais: {largura} pontos");
            return;
        }
        let inicio = self.inicio(largura);
        for (linha, vezes) in linhas {
            for _ in 0..*vezes {
                let pretos = linha.iter().enumerate().filter(|(_, preto)| **preto);
                self.no_papel(pretos.map(|(x, _)| inicio + x));
            }
        }
    }

    fn identificar(&mut self, n: u8) {
        let fabricante = self.modelo.fabricante;
        let modelo = self.modelo.nome.split_once(' ').unwrap_or_default().1;
        let [id, acessorios, versao] = self.modelo.identidade;
        let texto = match n {
            1 | b'1' => return self.respostas.push(id),
            2 | b'2' => return self.respostas.push(acessorios),
            3 | b'3' => return self.respostas.push(versao),
            65 => env!("CARGO_PKG_VERSION"),
            66 => fabricante,
            67 => modelo,
            68 => "SIMULADOR",
            _ => return,
        };
        self.respostas.extend(format!("_{texto}\0").bytes());
    }
}

/// A linha que está sendo montada. Só vai para o papel quando termina.
#[derive(Default)]
struct Linha {
    /// Debaixo para cima, porque letras de alturas diferentes se alinham embaixo.
    pontos: Vec<Vec<bool>>,
    /// Onde entra a próxima letra.
    x: usize,
    /// Se ela entra meio ponto depois de `x`: a fonte D tem 10,5 pontos de largura.
    meio: bool,
    /// Até onde já se escreveu.
    largura: usize,
}

impl Linha {
    fn vazia(&self) -> bool {
        self.largura == 0
    }

    fn andar_ate(&mut self, x: usize) {
        self.x = x;
        self.meio = false;
        self.largura = self.largura.max(x);
    }

    /// Onde entra a próxima letra, em meios pontos.
    fn meios(&self) -> usize {
        self.x * 2 + usize::from(self.meio)
    }

    fn avancar_meios(&mut self, meios: usize) {
        let fim = self.meios() + meios;
        self.andar_ate(fim.div_ceil(2));
        (self.x, self.meio) = (fim / 2, fim % 2 == 1);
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
    use crate::codigos::Correcao;
    use crate::escpos::Interpretador;
    use crate::modelo::{BEMATECH_MP4200_TH, ELGIN_I9, EPSON_TM_T20, GENERICO_POS58, MODELOS};
    use crate::papel::{Conteudo, LINHAS_POR_TRECHO, MAXIMO_DE_TRECHOS};

    const PADRAO: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/padrao.bin");
    const CUPOM: &[u8] = include_bytes!("../tests/fixtures/texto/cupom.bin");
    const SEM_CORTE: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/sem-corte.bin");
    /// Bytes por linha de papel.
    const LARGURA: usize = 80;
    /// Onde a cabeça da i9 começa, em bytes.
    const CABECA: usize = 4;
    const ATE_GUILHOTINA: usize = ELGIN_I9.ate_guilhotina;

    /// Executa na hora, sem esperar o papel sair.
    fn executar(impressora: &mut Impressora, comando: Comando) {
        impressora.receber(comando);
        impressora.andar(usize::MAX);
    }

    fn imprimir(bytes: &[u8]) -> Impressora {
        imprimir_na(&ELGIN_I9, bytes)
    }

    fn imprimir_na(modelo: &'static Modelo, bytes: &[u8]) -> Impressora {
        let mut impressora = Impressora::nova(modelo);
        for comando in Interpretador::novo(modelo).receber(bytes) {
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
                Conteudo::Corte { .. } => cupons.push(Vec::new()),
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
                imagem.resize(imagem.len() + CABECA, 0);
                imagem.extend_from_slice(linha);
                imagem.resize(imagem.len() + LARGURA - CABECA - largura, 0);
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
                linha[CABECA + i] = b;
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
        let linha = &cupons(&impressora)[0][ATE_GUILHOTINA * LARGURA..];
        assert_eq!(linha, [&[0; 4][..], &[0xFF; 72], &[0; 4]].concat());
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
    struct Impresso {
        pontos: Vec<u8>,
        /// Bytes por linha de papel.
        bytes: usize,
        /// A largura de impressão, centralizada no papel.
        largura: usize,
    }

    impl Impresso {
        fn de(bytes: &[u8]) -> Self {
            Impresso::do_papel(&imprimir(bytes))
        }

        /// Na Bematech, que liga no ESC/Bema.
        fn na_bematech(bytes: &[u8]) -> Self {
            Impresso::do_papel(&imprimir_na(&BEMATECH_MP4200_TH, bytes))
        }

        fn na_epson(bytes: &[u8]) -> Self {
            Impresso::do_papel(&imprimir_na(&EPSON_TM_T20, bytes))
        }

        /// Com a largura de impressão do conjunto de comandos em uso.
        fn do_papel(impressora: &Impressora) -> Self {
            let modelo = impressora.modelo();
            let bytes = modelo.papel / 8;
            let pontos = cupons(impressora)[0][modelo.ate_guilhotina * bytes..].to_vec();
            let largura = impressora.conjunto.impressao;
            Impresso {
                pontos,
                bytes,
                largura,
            }
        }

        fn altura(&self) -> usize {
            self.pontos.len() / self.bytes
        }

        /// Contando da borda esquerda da impressão.
        fn preto(&self, x: usize, y: usize) -> bool {
            let x = x + (self.bytes * 8 - self.largura) / 2;
            self.pontos[y * self.bytes + x / 8] & (0x80 >> (x % 8)) != 0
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
                let conjuntos = MODELOS.iter().flat_map(|m| m.conjuntos);
                let tabelas = conjuntos
                    .flat_map(|c| c.paginas)
                    .filter_map(|(_, p)| match p {
                        Pagina::Tabela(tabela) => Some(*tabela),
                        Pagina::Utf8 => None,
                    });
                let letras = tabelas.flat_map(|t| (0x20..=0xFF).map(|b| pagina::letra(t, b)));
                let mut iguais = letras.filter(|l| desenho.letra(*l) == impressa);
                iguais.next().unwrap_or('?')
            };
            let celulas = (inicio..).step_by(desenho.largura);
            let cabem = (self.largura - inicio) / desenho.largura;
            let texto: String = celulas.take(cabem).map(reconhecer).collect();
            texto.trim_end().to_string()
        }

        fn linha(&self, topo: usize) -> String {
            self.ler(0, topo, Fonte::A)
        }
    }

    #[test]
    fn cupom_de_48_colunas_com_acentos_sai_alinhado() {
        // A TM-T20 tem as fontes, a largura e a página padrão da i9.
        for cupom in [Impresso::de(CUPOM), Impresso::na_epson(CUPOM)] {
            cupom_alinhado(cupom);
        }
    }

    fn cupom_alinhado(cupom: Impresso) {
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
        assert_eq!(Impresso::de(um).pontos, Impresso::de(outro).pontos);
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
        for modelo in MODELOS {
            texto_aleatorio_nao_derruba_a(modelo);
        }
    }

    fn texto_aleatorio_nao_derruba_a(modelo: &'static Modelo) {
        let mut semente = 7u32;
        let mut sorteio = || {
            semente = semente.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (semente >> 16) as u8
        };
        let (mut impressora, mut interpretador) =
            (Impressora::nova(modelo), Interpretador::novo(modelo));
        // Códigos, logos e imagens, com os parâmetros no lugar certo, e as trocas de conjunto de
        // comandos da Bematech.
        let especiais: [&[u8]; 16] = [
            b"\x1D(k\x03\x001C",
            b"\x1D(k\x09\x001P0",
            b"\x1D(k\x03\x001Q",
            b"\x1D(k\x09\x000P0",
            b"\x1D(k\x03\x000Q",
            b"\x1D(L\x10\x000p0\x02\x021\x10\x00",
            b"\x1D(L\x02\x0002",
            b"\x1B*!\x05\x00",
            b"\x1DkQ\x01\x06\x00\x02\x0C\x00",
            b"\x1Dk\x80\x02\x03\x02\x00\x0C\x00",
            b"\x1Dk\x15",
            b"\x1BK\x0C\x00",
            b"\x1D\xF951",
            b"\x1D\xF950",
            b"\x1D\xF9 1",
            b"\x1D\xF9\x1F1",
        ];
        for _ in 0..4_000 {
            let prefixo = [0x10, 0x1B, 0x1C, 0x1D][usize::from(sorteio() % 4)];
            let letra = b' ' + sorteio() % 95;
            let mut bytes = vec![prefixo, letra, sorteio(), sorteio() % 4];
            match sorteio() % 8 {
                0..=3 => bytes = especiais[usize::from(sorteio() % 16)].to_vec(),
                4 => bytes = vec![0x1D, b'k', 65 + sorteio() % 9, 12],
                _ => {}
            }
            let digitos = sorteio() % 2 == 0;
            bytes.extend((0..12).map(|_| match sorteio() {
                b if digitos => b'0' + b % 10,
                b => b,
            }));
            // De vez em quando, tudo volta ao normal.
            if sorteio() % 16 == 0 {
                bytes.extend(b"\x1B@");
            }
            bytes.extend((0..sorteio() % 60).map(|_| sorteio()));
            for comando in interpretador.receber(&bytes) {
                executar(&mut impressora, comando);
            }
            interpretador.interromper();
            if sorteio() % 64 == 0 {
                interpretador.desligar();
                impressora.desligar();
            }
        }
        assert!(impressora.papel.trechos().len() > 10, "{}", modelo.nome);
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
        let impresso = Impresso::do_papel(&impressora);
        assert_eq!(impresso.altura(), 40 + 30);
        assert_eq!(impresso.linha(40), "D");
    }

    const CODIGOS: &[u8] = include_bytes!("../tests/fixtures/texto/codigos.bin");

    #[test]
    fn imprime_codigo_de_barras_com_legenda() {
        let bytes = b"x\x1Dh\x0A\x1Dw\x02\x1DH\x02\x1Ba\x01\x1DkC\x0C789100031550";
        let impresso = Impresso::de(bytes);
        // O texto, as barras e a legenda.
        assert_eq!(impresso.altura(), 30 + 10 + 24);
        assert_eq!(impresso.linha(0), "x");
        let barras = Barras::gerar(Tipo::Ean13, b"789100031550", 2).unwrap();
        // O alinhamento veio no meio da linha, quando é tarde: fica à esquerda.
        for y in 30..40 {
            let mut x = 0;
            for (i, largura) in barras.larguras.iter().enumerate() {
                assert!((x..x + largura).all(|x| impresso.preto(x, y) == (i % 2 == 0)));
                x += largura;
            }
            assert_eq!(x, 95 * 2);
        }
        let inicio_da_legenda = (95 * 2 - 13 * 12) / 2;
        assert_eq!(
            impresso.ler(inicio_da_legenda, 40, Fonte::A),
            "7891000315507"
        );
    }

    #[test]
    fn legenda_acima_abaixo_e_menor() {
        let altura = |config: &[u8]| {
            let bytes = [b"\x1Dh\x0A", config, b"\x1DkD\x079638507"].concat();
            Impresso::de(&bytes).altura()
        };
        assert_eq!(altura(b"\x1DH\x00"), 10);
        assert_eq!(altura(b"\x1DH\x01"), 10 + 24);
        assert_eq!(altura(b"\x1DH\x03"), 10 + 2 * 24);
        assert_eq!(altura(b"\x1DH\x02\x1Df\x01"), 10 + 17);
    }

    #[test]
    fn codigo_invalido_ou_largo_demais_nao_sai() {
        for bytes in [
            &b"\x1DkC\x03123"[..],
            b"\x1Dw\x06\x1DkH\x14ABCDEFGHIJKLMNOPQRST",
            b"\x1D(k\x03\x001Q0",
            b"\x1D(k\x03\x000Q0",
            b"\x1Cp\x01\x00",
        ] {
            assert_eq!(Impresso::de(bytes).altura(), 0);
        }
    }

    #[test]
    fn imprime_qr_centralizado() {
        let impresso =
            Impresso::de(b"\x1Ba\x01\x1D(k\x03\x001C\x04\x1D(k\x08\x001P012345\x1D(k\x03\x001Q0");
        let lado = 21 * 4;
        assert_eq!(impresso.altura(), lado);
        let qr = Qr {
            dados: b"12345".into(),
            ..Qr::default()
        };
        let figura = qr.gerar().unwrap();
        let inicio = (576 - lado) / 2;
        for (x, y) in (0..lado).flat_map(|y| (0..lado).map(move |x| (x, y))) {
            assert_eq!(impresso.preto(inicio + x, y), figura[y / 4][x / 4]);
        }
        assert!(!impresso.preto(inicio - 1, 0));
    }

    #[test]
    fn imprime_pdf417() {
        let bytes =
            b"\x1D(k\x03\x000C\x02\x1D(k\x03\x000D\x05\x1D(k\x08\x000P0cupom\x1D(k\x03\x000Q0";
        let impresso = Impresso::de(bytes);
        let pdf417 = Pdf417 {
            modulo: 2,
            altura: 5,
            dados: b"cupom".into(),
            ..Pdf417::default()
        };
        let figura = pdf417.gerar(576).unwrap();
        assert_eq!(impresso.altura(), figura.len() * 10);
        for (y, linha) in figura.iter().enumerate() {
            for (x, preto) in linha.iter().enumerate() {
                assert_eq!(impresso.preto(x * 2 + 1, y * 10 + 9), *preto);
            }
        }
    }

    #[test]
    fn imagem_no_meio_do_texto() {
        // Duas colunas de 24 pontos: uma preta, outra só com o ponto de baixo.
        let impresso = Impresso::de(b"A\x1B*!\x02\x00\xFF\xFF\xFF\x00\x00\x01B\n");
        assert_eq!(impresso.altura(), 30);
        assert_eq!(impresso.ler(0, 0, Fonte::A).chars().next(), Some('A'));
        assert_eq!(impresso.ler(14, 0, Fonte::A), "B");
        for y in 0..24 {
            assert!(impresso.preto(12, y));
            assert_eq!(impresso.preto(13, y), y == 23);
        }
        // Com 8 pontos e metade da resolução, cada ponto vira 2 por 3.
        let impresso = Impresso::de(b"\x1B*\x00\x01\x00\x80\n");
        for (x, y) in (0..30).flat_map(|y| (0..576).map(move |x| (x, y))) {
            assert_eq!(impresso.preto(x, y), x < 2 && y < 3);
        }
        // Com 24 pontos e metade da resolução, 2 por 1.
        let impresso = Impresso::de(b"\x1B* \x01\x00\x00\x00\x01\n");
        assert!((0..4).all(|x| impresso.preto(x, 23) == (x < 2)));
        assert_eq!(impresso.altura(), 30);
        // O que passa da área se perde.
        let larga = [b"\x1B*\x01\xE8\x03", &[0xFF; 1_000][..], b"\n"].concat();
        assert_eq!(Impresso::de(&larga).altura(), 30);
    }

    #[test]
    fn logo_gravado_continua_depois_de_desligar() {
        let mut impressora = imprimir(b"\x1D(L\x0C\x000C0AB1\x08\x00\x01\x001\x81");
        impressora.desligar();
        let imprimir = b"\x1Ba\x02\x1D(L\x06\x000EAB\x02\x03";
        for comando in Interpretador::default().receber(imprimir) {
            executar(&mut impressora, comando);
        }
        let impresso = Impresso::do_papel(&impressora);
        assert_eq!(impresso.altura(), 2, "a ampliação vai só até 2");
        for (x, y) in (0..2).flat_map(|y| (0..576).map(move |x| (x, y))) {
            assert_eq!(impresso.preto(x, y), matches!(x, 560 | 561 | 574 | 575));
        }
    }

    #[test]
    fn responde_as_consultas() {
        let respostas = |bytes| imprimir(bytes).respostas();
        assert_eq!(respostas(b"\x1Dr\x01\x1Dr2"), [0, 1]);
        assert_eq!(respostas(b"\x1Da\xFF"), [0x14, 0, 0, 0x0F]);
        assert_eq!(respostas(b"\x1DIB\x1DIC"), b"_Elgin\0_i9\0");
        assert_eq!(respostas(b"texto\n\x10\x04\x01"), b"");
    }

    #[test]
    fn a_gaveta_abre_na_vez_dela() {
        let mut impressora = Impressora::nova(&ELGIN_I9);
        for comando in
            Interpretador::default().receber(b"texto\n\x1Bp\x01\x19\x19\x1Bp\x00\x19\x19")
        {
            impressora.receber(comando);
        }
        assert!(impressora.avisos().is_empty());
        impressora.andar(usize::MAX);
        assert_eq!(impressora.avisos(), [Aviso::Gaveta(2), Aviso::Gaveta(1)]);
        assert!(impressora.avisos().is_empty(), "cada uma abre uma vez");
    }

    #[test]
    fn cupom_com_todos_os_codigos() {
        let cupom = Impresso::de(CODIGOS);
        // Logo, título, 8 linhas de texto... até a última, encostada no corte.
        let ultima = cupom.altura() - 30;
        assert_eq!(
            cupom.ler(84, ultima, Fonte::A),
            "Cupom de exemplo, sem valor fiscal"
        );
    }

    const BEMA_PADRAO: &[u8] = include_bytes!("../tests/fixtures/bematech-mp4200/padrao.bin");
    const BEMA_SEM_CORTE: &[u8] = include_bytes!("../tests/fixtures/bematech-mp4200/sem-corte.bin");
    const BEMA_POR_PAGINA: &[u8] =
        include_bytes!("../tests/fixtures/bematech-mp4200/corte-por-pagina.bin");
    /// A altura da linha da Bematech: 1/6 de polegada.
    const LINHA_BEMA: usize = 34;

    /// A imagem do driver da Bematech, montada sem o interpretador. Cada faixa tem 24 pontos de
    /// altura e é feita de pedaços: o `ESC $` diz onde começa cada um, e o `ESC * 33` traz as
    /// colunas. O `ESC J` avança em meios pontos e, como diz o manual, volta ao começo da linha.
    /// Por isso a última letra de algumas linhas, cuja posição o driver envia antes do `ESC J` e as
    /// colunas depois, sai à esquerda.
    fn pontos_do_driver_da_bematech(mut bytes: &[u8]) -> Vec<u8> {
        let cabeca = (640 - 588) / 2;
        let mut imagem = Vec::new();
        let (mut faixa, mut vazia, mut x) = (em_branco(24), true, 0);
        while let [b, resto @ ..] = bytes {
            bytes = match (*b, resto) {
                (0x1B, [b'$', nl, nh, depois @ ..]) => {
                    x = usize::from(u16::from_le_bytes([*nl, *nh]));
                    depois
                }
                (0x1B, [b'*', 33, nl, nh, depois @ ..]) => {
                    let n = usize::from(u16::from_le_bytes([*nl, *nh]));
                    let (colunas, depois) = depois.split_at(3 * n);
                    for (c, coluna) in colunas.chunks(3).enumerate() {
                        for y in (0..24).filter(|y| coluna[y / 8] & (0x80 >> (y % 8)) != 0) {
                            if x + c < 588 {
                                let x = cabeca + x + c;
                                faixa[y * LARGURA + x / 8] |= 0x80 >> (x % 8);
                            }
                        }
                    }
                    (x, vazia) = (x + n, false);
                    depois
                }
                (0x1B, [b'J', n, depois @ ..]) => {
                    let avanco = usize::from(*n) / 2;
                    if vazia {
                        imagem.extend(em_branco(avanco));
                    } else {
                        imagem.append(&mut faixa);
                        imagem.extend(em_branco(avanco.saturating_sub(24)));
                    }
                    (faixa, vazia, x) = (em_branco(24), true, 0);
                    depois
                }
                _ => resto,
            };
        }
        imagem
    }

    #[test]
    fn imprime_exatamente_os_pontos_do_driver_da_bematech() {
        let imagem = pontos_do_driver_da_bematech(BEMA_PADRAO);
        let inicio = em_branco(ATE_GUILHOTINA);
        // Duas linhas, e o corte 1 ponto (2 meios pontos) depois da guilhotina.
        let fim = em_branco(2 * LINHA_BEMA + 1);
        let impressora = imprimir_na(&BEMATECH_MP4200_TH, BEMA_PADRAO);
        assert_eq!(
            cupons(&impressora),
            [[&inicio[..], &imagem, &fim].concat(), inicio.clone()]
        );
        // O driver troca para o ESC/POS só enquanto a impressora estiver ligada.
        assert_eq!(impressora.conjunto.protocolo, Protocolo::EscPos);
        assert_eq!(impressora.gravado.protocolo, Protocolo::EscBema);

        let sem_corte = imprimir_na(&BEMATECH_MP4200_TH, BEMA_SEM_CORTE);
        assert_eq!(cupons(&sem_corte), [[&inicio[..], &imagem].concat()]);
        let por_pagina = imprimir_na(&BEMATECH_MP4200_TH, BEMA_POR_PAGINA);
        let fim = em_branco(LINHA_BEMA + 1);
        assert_eq!(
            cupons(&por_pagina),
            [[&inicio[..], &imagem, &fim].concat(), inicio]
        );
    }

    #[test]
    fn bematech_imprime_o_cupom_do_driver_e_volta_ao_esc_bema_ao_desligar() {
        let mut impressora = imprimir_na(&BEMATECH_MP4200_TH, BEMA_PADRAO);
        impressora.desligar();
        assert_eq!(impressora.conjunto.protocolo, Protocolo::EscBema);
        // O ESC/Bema não tem ESC M: o 1 sai como texto, na fonte de 12 pontos.
        executar(&mut impressora, Comando::Texto(b"A".into()));
        assert_eq!(impressora.config.fonte, Fonte::A);
    }

    #[test]
    fn cupom_de_exemplo_do_esc_bema() {
        let bytes = include_bytes!("../tests/fixtures/texto/bematech.bin");
        let comandos = Interpretador::novo(&BEMATECH_MP4200_TH).receber(bytes);
        let ignorados: Vec<_> = comandos
            .iter()
            .filter(|c| matches!(c, Comando::Ignorado(_)))
            .collect();
        assert_eq!(ignorados, [] as [&Comando; 0]);
        // Em UTF-8, com 50 colunas, a condensada de 67 e o texto centralizado.
        let cupom = Impresso::na_bematech(bytes);
        let esperado = [
            (184, "1 x Pão francês com maçã                     12,50"),
            (218, "2 x Café à moda da avó                       17,00"),
            (252, "1 x Água sem gás                              5,00"),
            (286, "3 x Pão de queijo mineiro                    13,50"),
            (388, "Cartão de débito                             48,00"),
        ];
        for (topo, texto) in esperado {
            assert_eq!(cupom.linha(topo), texto);
        }
        let condensada = |topo| cupom.ler(0, topo, Fonte::B);
        assert_eq!(condensada(490), "1234567890".repeat(6) + "1234567");
        assert_eq!(
            condensada(524),
            "Condensada: 67 colunas. Ação, coração, pêssego."
        );
        let centro = |texto: &str| (608 - 12 * texto.chars().count()) / 2;
        let endereco = "Praça da Conceição, 100 - Centro";
        assert_eq!(cupom.ler(centro(endereco), 48, Fonte::A), endereco);
        let fim = "Cupom de exemplo sem valor fiscal";
        assert_eq!(cupom.ler(centro(fim), 880, Fonte::A), fim);
    }

    #[test]
    fn bematech_tem_50_67_25_e_33_colunas_no_esc_bema() {
        // Uma letra a mais do que cabe: ela vai sozinha para a segunda linha.
        for (estilo, colunas, largura) in [
            (&b""[..], 50, 12),
            (b"\x0F", 67, 9),
            (b"\x1BW\x01", 25, 24),
            (b"\x0F\x1BW1", 33, 18),
        ] {
            let x = vec![b'x'; colunas + 1];
            let impresso = Impresso::na_bematech(&[estilo, &x, b"\n"].concat());
            assert_eq!(impresso.altura(), 2 * LINHA_BEMA);
            assert_eq!(impresso.largura, 608);
            let ate = |topo: usize| {
                let pretos = (0..608).filter(|x| (topo..topo + 24).any(|y| impresso.preto(*x, y)));
                pretos.max().unwrap()
            };
            assert!(ate(0) >= (colunas - 1) * largura, "{colunas} colunas");
            assert!(ate(LINHA_BEMA) < largura, "{colunas} colunas");
        }
        let normal = Impresso::na_bematech(&[&[b'x'; 50][..], b"\n"].concat());
        assert_eq!(normal.linha(0), "x".repeat(50));
        let condensada = Impresso::na_bematech(&[b"\x0F", &[b'x'; 67][..], b"\n"].concat());
        assert_eq!(condensada.ler(0, 0, Fonte::B), "x".repeat(67));
    }

    #[test]
    fn bematech_tem_42_e_56_colunas_no_esc_pos() {
        let pos = |bytes: &[u8]| Impresso::na_bematech(&[b"\x1D\xF95\x31", bytes].concat());
        let normal = pos(&[&[b'x'; 43][..], b"\n"].concat());
        assert_eq!(normal.largura, 588);
        assert_eq!(normal.ler(0, 0, Fonte::C), "x".repeat(42));
        assert_eq!(normal.ler(0, LINHA_BEMA, Fonte::C), "x");
        // A fonte D tem 10,5 pontos: 56 letras ocupam a largura toda, e a 57ª vai para baixo.
        let menor = pos(&[b"\x1BM\x01", &[b'x'; 57][..], b"\n"].concat());
        assert_eq!(menor.altura(), 2 * LINHA_BEMA);
        let x = Desenho::de(Fonte::D).letra('x');
        let primeira_coluna = x.iter().map(|l| l.leading_zeros()).min().unwrap() as usize;
        // A letra 55 começa em 55 × 10,5 = 577,5: no ponto 577.
        let ultima = (0..24).any(|y| menor.preto(577 + primeira_coluna, y));
        assert!(ultima, "a 56ª letra está na primeira linha");
        let sozinha = (0..588).filter(|x| (0..24).any(|y| menor.preto(*x, LINHA_BEMA + y)));
        assert!(sozinha.max().unwrap() < 11, "só uma letra na segunda linha");
    }

    #[test]
    fn estilos_do_esc_bema() {
        let normal = Impresso::na_bematech(b"A\n");
        // ESC E e ESC F, sem parâmetro.
        let negrito = Impresso::na_bematech(b"\x1BEA\x1BFA\n");
        for (x, y) in (0..24).flat_map(|y| (0..12).map(move |x| (x, y))) {
            let vizinho = x > 0 && normal.preto(x - 1, y);
            assert_eq!(negrito.preto(x, y), normal.preto(x, y) || vizinho);
            assert_eq!(negrito.preto(12 + x, y), normal.preto(x, y));
        }
        // Itálico: o alto da letra vai para a direita, o pé fica.
        let italico = Impresso::na_bematech(b"\x1B4A\x1B5\n");
        for x in 0..12 {
            assert_eq!(italico.preto(x, 23), normal.preto(x, 23));
            assert_eq!(italico.preto(x + 3, 0), normal.preto(x, 0));
        }
        // Sobrescrito no alto, subscrito no pé, com metade da altura.
        let sobrescrito = Impresso::na_bematech(b"\x1BS\x00A\x1BT\n");
        let subscrito = Impresso::na_bematech(b"\x1BS\x01A\x1BT\n");
        let alto = |i: &Impresso, linhas: std::ops::Range<usize>| {
            linhas
                .flat_map(|y| (0..12).map(move |x| (x, y)))
                .any(|(x, y)| i.preto(x, y))
        };
        assert!(alto(&sobrescrito, 0..12) && !alto(&sobrescrito, 12..24));
        assert!(!alto(&subscrito, 0..12) && alto(&subscrito, 12..24));
        // ESC ! 0x30: largura e altura dupla, como no exemplo do escpos_buffer.
        let grande = Impresso::na_bematech(b"\x1B!\x30A\n");
        for (x, y) in (0..48).flat_map(|y| (0..24).map(move |x| (x, y))) {
            assert_eq!(grande.preto(x, y), normal.preto(x / 2, y / 2));
        }
    }

    #[test]
    fn largura_e_altura_dupla_so_ate_o_fim_da_linha() {
        let normal = Impresso::na_bematech(b"AB\n");
        // SO e ESC V: só nesta linha.
        let dobrada = Impresso::na_bematech(b"\x0E\x1BVAB\nAB\n");
        assert_eq!(dobrada.altura(), 48 + LINHA_BEMA);
        for (x, y) in (0..24).flat_map(|y| (0..24).map(move |x| (x, y))) {
            assert_eq!(dobrada.preto(x, 48 + y), normal.preto(x, y));
            assert_eq!(dobrada.preto(2 * x, 2 * y), normal.preto(x, y));
        }
        // DC4 desfaz o SO no meio da linha.
        let desfeita = Impresso::na_bematech(b"\x0EA\x14B\n");
        assert!(
            (0..24).all(|y| (0..12).all(|x| desfeita.preto(24 + x, y) == normal.preto(12 + x, y)))
        );
        // ESC W e ESC d duram até desligar.
        let persistente = Impresso::na_bematech(b"\x1BW1\x1Bd1AB\nAB\n");
        assert_eq!(persistente.altura(), 2 * 48);
    }

    #[test]
    fn texto_em_utf8_e_nas_paginas_da_bematech() {
        let utf8 = Impresso::na_bematech("\x1Bt\x08ação € Ünico\n".as_bytes());
        assert_eq!(utf8.linha(0), "ação € Ünico");
        // Também com o número em ASCII.
        let ascii = Impresso::na_bematech("\x1Bt8ação\n".as_bytes());
        assert_eq!(ascii.linha(0), "ação");
        // No ESC/Bema, o 3 é a PC437; no ESC/POS, a PC860.
        assert_eq!(Impresso::na_bematech(b"\x1Bt\x03\x84\n").linha(0), "ä");
        let pos = Impresso::na_bematech(b"\x1D\xF95\x01\x1Bt\x03\x84\n");
        assert_eq!(pos.ler(0, 0, Fonte::C), "ã");
        // A padrão é a PC850, e o ESC R também escolhe a página.
        assert_eq!(Impresso::na_bematech(b"\xC6\n").linha(0), "ã");
        assert_eq!(Impresso::na_bematech(b"\x1BR\x00\x84\n").linha(0), "ä");
        // O mesmo texto em PC866 e em UTF-8. Ler não daria certo: o р tem o desenho do p.
        let cirilico = Impresso::na_bematech(b"\x1Bt\x06\x8F\xE0\xA8\xA2\xA5\xE2\n");
        let em_utf8 = Impresso::na_bematech("\x1Bt\x08Привет\n".as_bytes());
        assert_eq!(cirilico.pontos, em_utf8.pontos);
        assert_ne!(cirilico.pontos, Impresso::na_bematech(b"\n").pontos);
    }

    #[test]
    fn posicao_e_margens_do_esc_bema() {
        // ESC f 0 pula letras, ESC $ vai a um ponto da linha.
        assert_eq!(Impresso::na_bematech(b"A\x1Bf0\x02B\n").linha(0), "A  B");
        assert_eq!(
            Impresso::na_bematech(b"A\x1B$\x30\x00B\n").linha(0),
            "A   B"
        );
        // Margem esquerda de 2 letras e direita em 6: 4 letras por linha.
        let estreita = Impresso::na_bematech(b"\x1Bl\x02\x1BQ\x06123456\n");
        assert_eq!(estreita.linha(0), "  1234");
        assert_eq!(estreita.linha(LINHA_BEMA), "  56");
        // O alinhamento vale para a linha toda, mesmo no meio dela.
        let centro = Impresso::na_bematech(b"AB\x1Ba\x01\n");
        assert_eq!(centro.ler((608 - 24) / 2, 0, Fonte::A), "AB");
    }

    #[test]
    fn avanco_e_linha_apagada_no_esc_bema() {
        let altura = |bytes: &[u8]| Impresso::na_bematech(bytes).altura();
        assert_eq!(altura(b"\n"), LINHA_BEMA);
        // ESC J conta a partir de 48; ESC A, de 0,375 mm.
        assert_eq!(altura(b"\x1BJ\x48"), 24);
        assert_eq!(altura(b"\x1BA\x14"), 60);
        assert_eq!(altura(b"\x1BA\x05"), 0);
        // ESC 3 em 1/144 de polegada: 72 é meia polegada.
        assert_eq!(altura(b"\x1B3\x48A\n"), 102);
        // O CR só avança depois do ESC z.
        assert_eq!(Impresso::na_bematech(b"A\rB\n").linha(0), "AB");
        assert_eq!(altura(b"\x1Bz\x01A\rB\r"), 2 * LINHA_BEMA);
        // CAN esquece a linha.
        assert_eq!(Impresso::na_bematech(b"abc\x18def\n").linha(0), "def");
    }

    #[test]
    fn qr_code_do_esc_bema() {
        // Como o escpos_buffer envia: o tamanho conta o zero e um fim de linha.
        let url = b"https://github.com/grandchef/escpos-buffer";
        let bytes = [
            &b"\x1D\xF950\x1Bt\x02\x1Ba\x31\x1DkQ\x02\x08\x00\x01\x2D\x00"[..],
            url,
            b"\x00\r\n\x1Ba\x30",
        ]
        .concat();
        let impresso = Impresso::na_bematech(&bytes);
        let qr = Qr {
            modulo: 4,
            correcao: 2,
            versao: 0,
            dados: url.to_vec(),
        };
        let figura = qr.gerar().unwrap();
        let lado = figura.len() * 4;
        assert_eq!(impresso.altura(), lado);
        let inicio = (608 - lado) / 2;
        for (x, y) in (0..lado).flat_map(|y| (0..lado).map(move |x| (x, y))) {
            assert_eq!(impresso.preto(inicio + x, y), figura[y / 4][x / 4]);
        }
    }

    #[test]
    fn codigos_de_barras_do_esc_bema() {
        // A legenda vai acima das barras sem ninguém pedir, com 162 pontos de altura.
        let ean = Impresso::na_bematech(b"\x1DkC\x0C789100031550");
        assert_eq!(ean.altura(), 24 + 162);
        let barras = Barras::gerar(Tipo::Ean13, b"789100031550", 3).unwrap();
        let inicio_da_legenda = (95 * 3 - 13 * 12) / 2;
        assert_eq!(ean.ler(inicio_da_legenda, 0, Fonte::A), "7891000315507");
        assert!(ean.preto(0, 24) && !ean.preto(barras.larguras[0], 24));
        // A margem das barras vem antes delas.
        let com_margem = Impresso::na_bematech(b"\x1DH\x00\x1Dk\x84\x10\x00\x1DkC\x0C789100031550");
        assert!(!com_margem.preto(15, 0) && com_margem.preto(16, 0));
        // ISBN, MSI e Plessey, que o ESC/POS não tem.
        for bytes in [
            &b"\x1Dk\x151-56592-292-X 90000\x00"[..],
            b"\x1Dk\x161234567\x00",
            b"\x1Dk\x83\x0412AB",
        ] {
            assert!(Impresso::na_bematech(bytes).altura() > 162, "{bytes:02X?}");
        }
        // O PDF417 com tudo num comando só: linhas de 4 pontos e módulo de 2.
        let pdf417 = Impresso::na_bematech(b"\x1DH\x00\x1Dk\x80\x02\x04\x02\x00\x05\x00cupom");
        let codigo = Pdf417 {
            modulo: 2,
            altura: 2,
            correcao: Correcao::Nivel(2),
            dados: b"cupom".to_vec(),
            ..Pdf417::default()
        };
        let figura = codigo.gerar(576).unwrap();
        assert_eq!(pdf417.altura(), figura.len() * 4);
        for (y, linha) in figura.iter().enumerate() {
            for (x, preto) in linha.iter().enumerate() {
                assert_eq!(pdf417.preto(x * 2, y * 4 + 3), *preto);
            }
        }
    }

    #[test]
    fn na_pos_58_cabem_32_letras_e_48_na_menor() {
        let bytes = [
            &b"x".repeat(33)[..],
            b"\n\x1B!\x01",
            &b"y".repeat(49),
            b"\n",
        ];
        let impresso = Impresso::do_papel(&imprimir_na(&GENERICO_POS58, &bytes.concat()));
        assert_eq!(impresso.linha(0), "x".repeat(32));
        assert_eq!(impresso.linha(30), "x");
        assert_eq!(impresso.ler(0, 60, Fonte::E), "y".repeat(48));
        assert_eq!(impresso.ler(0, 90, Fonte::E), "y");
    }

    #[test]
    fn sem_guilhotina_o_papel_se_destaca() {
        // Os comandos de corte não fazem nada, e o botão destaca o cupom, sem ponto que o prenda.
        let mut impressora = imprimir_na(&GENERICO_POS58, b"A\n\x1DVB\x00\x1Bm");
        assert_eq!(cupons(&impressora).len(), 1);
        executar(&mut impressora, Comando::AvancarECortar(0));
        assert_eq!(cupons(&impressora).len(), 2);
        let cortes = impressora.papel.trechos().iter().map(|t| &t.conteudo);
        let mut cortes = cortes.filter(|c| matches!(c, Conteudo::Corte { .. }));
        assert!(matches!(
            cortes.next(),
            Some(Conteudo::Corte { preso: false })
        ));
    }

    #[test]
    fn na_epson_o_papel_anda_em_meios_pontos() {
        let altura = |bytes: &[u8]| Impresso::na_epson(bytes).altura();
        assert_eq!(altura(b"\n"), 30);
        assert_eq!(altura(b"A\x1BJ\x64"), 50);
        assert_eq!(altura(b"\x1B3\x3CA\n\x1B2A\n"), 30 + 30);
        // Corta 10,5 mm abaixo da cabeça, depois de avançar mais 20 meios pontos.
        let impressora = imprimir_na(&EPSON_TM_T20, b"A\n\x1DVB\x14");
        let cupom = &cupons(&impressora)[0];
        assert_eq!(cupom.len() / LARGURA, 84 + 30 + 10);
    }

    #[test]
    fn consultas_da_epson() {
        let respostas = |bytes| imprimir_na(&EPSON_TM_T20, bytes).respostas();
        let esperado = [&b"_EPSON\0_TM-T20\0"[..], &[0x20, 0x02]];
        assert_eq!(respostas(b"\x1DIB\x1DIC\x1DI\x01\x1DI2"), esperado.concat());
    }

    #[test]
    fn consultas_da_bematech() {
        let respostas = |bytes| imprimir_na(&BEMATECH_MP4200_TH, bytes).respostas();
        assert_eq!(respostas(b"\x05"), [0x29]);
        assert_eq!(respostas(b"\x1D\xF9C\x00"), [0]);
        assert_eq!(respostas(b"\x1D\xF8\x31"), [0x90, 0x81, 0x90, 0x91, 0x10]);
        assert_eq!(respostas(b"\x1D\xF9\x27\x30"), b"MP-4200 TH");
        // No ESC/POS: o modelo pelo GS I, e o ENQ não é comando.
        let pos = b"\x1D\xF9 1\x1D\xF9C\x00\x1D\xF8\x31\x05\x1DIB\x1DIC\x1DI\x01";
        let esperado = [
            &[1, 0x90, 0x81, 0x90, 0xD1, 0x10][..],
            b"_Bematech\0_MP-4200 TH\0",
            &[0x55],
        ];
        assert_eq!(respostas(pos), esperado.concat());
    }
}
