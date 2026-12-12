//! TPSimulator: simulador de impressora térmica de rede. O plano está em `docs/PLANO.md`.

#![forbid(unsafe_code)]
// No Windows, sem uma janela de console junto. Os testes continuam escrevendo no terminal.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod barras;
mod codigos;
mod controles;
mod escbema;
mod escpos;
mod fonte;
mod imagem;
mod impressora;
mod modelo;
mod pagina;
mod papel;
mod preferencias;
mod servidor;
mod som;
mod view;

use std::io;
use std::time::{Duration, Instant};

use rune::{App, AppSpec, Tx, WindowOptions, WindowPlacement};

use crate::escpos::Interpretador;
use crate::impressora::{Aviso, Impressora};
use crate::modelo::Modelo;
use crate::preferencias::Preferencias;
use crate::servidor::{Evento, Servidor};
use crate::som::Som;

/// Por quanto tempo a janela avisa que uma gaveta abriu ou que a impressora bipou.
const TEMPO_DO_AVISO: f64 = 4.0;
/// Quanto a janela fica parada antes de gravar o lugar dela: arrastar não grava a cada passo.
const ESPERA_PARA_GRAVAR: Duration = Duration::from_millis(500);

pub struct State {
    interpretador: Interpretador,
    pub impressora: Impressora,
    /// Até que momento o papel já andou. Sem valor, está parado.
    andou_ate: Option<f64>,
    pub imagens: view::Imagens,
    abrir_porta: Box<dyn Fn() -> Result<Servidor, String>>,
    /// Existe enquanto a impressora está ligada.
    pub servidor: Option<Servidor>,
    /// Por que a impressora não ligou.
    pub aviso: Option<String>,
    pub menu_aberto: bool,
    /// Até quando a janela mostra que a gaveta 1 e a 2 abriram.
    pub gavetas: [Option<f64>; 2],
    /// Até quando a janela mostra que a impressora bipou.
    pub bip: Option<f64>,
    som: Som,
    pub preferencias: Preferencias,
    /// Quando gravar as preferências que mudaram.
    gravar_em: Option<Instant>,
}

impl State {
    fn novo(
        abrir_porta: impl Fn() -> Result<Servidor, String> + 'static,
        preferencias: Preferencias,
        som: Som,
    ) -> Self {
        State {
            interpretador: Interpretador::novo(preferencias.modelo),
            impressora: Impressora::nova(preferencias.modelo),
            andou_ate: None,
            imagens: view::Imagens::default(),
            abrir_porta: Box::new(abrir_porta),
            servidor: None,
            aviso: None,
            menu_aberto: false,
            gavetas: [None; 2],
            bip: None,
            som,
            preferencias,
            gravar_em: None,
        }
    }

    pub fn ligar(&mut self) {
        match (self.abrir_porta)() {
            Ok(servidor) => {
                println!("Imprima em {}", servidor.endereco());
                self.servidor = Some(servidor);
                self.aviso = None;
            }
            Err(aviso) => {
                eprintln!("{aviso}");
                self.aviso = Some(aviso);
            }
        }
    }

    pub fn desligar(&mut self) {
        self.servidor = None;
        self.interpretador.desligar();
        self.impressora.desligar();
    }

    /// Os bytes que estavam pela metade se perdem, como ao trocar a impressora com o cabo ligado.
    pub fn trocar_modelo(&mut self, modelo: &'static Modelo) {
        self.interpretador = Interpretador::novo(modelo);
        self.impressora.trocar_modelo(modelo);
        self.preferencias.modelo = modelo;
        self.gravar_em = Some(Instant::now());
    }

    fn gravar_preferencias(&mut self) {
        self.gravar_em = None;
        if let Err(erro) = self.preferencias.gravar() {
            eprintln!("Não foi possível guardar o modelo e o lugar da janela: {erro}");
        }
    }

    fn receber(&mut self, evento: Evento) {
        match evento {
            Evento::Dados(bytes) => {
                for comando in self.interpretador.receber(&bytes) {
                    self.impressora.receber(comando);
                }
            }
            Evento::Fim => self.interpretador.interromper(),
        }
    }
}

/// Chamada a cada quadro: anda o papel o que a impressora andaria desde o quadro anterior. Devolve
/// se mudou alguma coisa.
fn passar_o_tempo(s: &mut State, agora: f64, tx: &mut Tx) -> bool {
    let velocidade = s.impressora.modelo().velocidade as f64;
    let andou_ate = s.andou_ate.unwrap_or(agora);
    let linhas = ((agora - andou_ate) * velocidade) as usize;
    let mut faltam = linhas;
    loop {
        faltam -= s.impressora.andar(faltam);
        if s.impressora.ocupada() {
            s.andou_ate = Some(andou_ate + linhas as f64 / velocidade);
            tx.wake_after(Duration::ZERO);
            break;
        }
        // Só busca mais depois de imprimir o que já tem.
        match s.servidor.as_ref().and_then(Servidor::receber) {
            Some(evento) => s.receber(evento),
            None => {
                s.andou_ate = None;
                break;
            }
        }
    }
    let respostas = s.impressora.respostas();
    if !respostas.is_empty()
        && let Some(servidor) = &s.servidor
    {
        servidor.responder(&respostas);
    }
    if let Some(quando) = s.gravar_em {
        match quando.checked_duration_since(Instant::now()) {
            Some(falta) if !falta.is_zero() => tx.wake_after(falta),
            _ => s.gravar_preferencias(),
        }
    }
    mostrar_avisos(s, agora, tx) || faltam < linhas
}

/// A janela mudou de lugar ou de tamanho. Grava quando ela parar.
fn mudou_de_lugar(s: &mut State, lugar: WindowPlacement, tx: &mut Tx) -> bool {
    if s.preferencias.mover(lugar) {
        s.gravar_em = Some(Instant::now() + ESPERA_PARA_GRAVAR);
        tx.wake_after(ESPERA_PARA_GRAVAR);
    }
    false
}

/// Grava o que ainda esperava a janela parar.
fn fechou(s: &mut State, _: &mut Tx) {
    if s.gravar_em.is_some() {
        s.gravar_preferencias();
    }
}

/// Avisa que uma gaveta abriu ou que a impressora bipou, e tira o aviso depois de um tempo.
/// Devolve se mudou alguma coisa.
fn mostrar_avisos(s: &mut State, agora: f64, tx: &mut Tx) -> bool {
    let mut mudou = false;
    for aviso in s.impressora.avisos() {
        let ate = match aviso {
            Aviso::Gaveta(n) => &mut s.gavetas[usize::from(n - 1)],
            Aviso::Bip(bip) => {
                s.som.tocar(bip);
                &mut s.bip
            }
        };
        *ate = Some(agora + TEMPO_DO_AVISO);
        mudou = true;
    }
    for ate in s.gavetas.iter_mut().chain([&mut s.bip]) {
        if ate.is_some_and(|ate| ate <= agora) {
            *ate = None;
            mudou = true;
        }
    }
    let proximo = s.gavetas.iter().chain([&s.bip]).flatten();
    if let Some(ate) = proximo.min_by(|a, b| a.total_cmp(b)) {
        tx.wake_after(Duration::from_secs_f64(ate - agora));
    }
    mudou
}

const USO: &str = "Uso: tpsimulator [--listen ENDEREÇO:PORTA] [--model MODELO]";

/// O que se pede na linha de comando.
#[derive(Debug, PartialEq)]
struct Opcoes {
    endereco: String,
    /// O simulador abre nele e guarda o lugar da janela num arquivo só dele.
    modelo: Option<&'static Modelo>,
}

fn ler_opcoes(argumentos: &[String]) -> Result<Opcoes, String> {
    let mut opcoes = Opcoes {
        endereco: "0.0.0.0:9100".to_string(),
        modelo: None,
    };
    let mut argumentos = argumentos.iter();
    while let Some(opcao) = argumentos.next() {
        match opcao.as_str() {
            "--listen" => {
                let endereco = argumentos
                    .next()
                    .ok_or("Falta o endereço depois de --listen.")?;
                opcoes.endereco = endereco.clone();
            }
            "--model" => {
                let nome = argumentos
                    .next()
                    .ok_or("Falta o modelo depois de --model.")?;
                opcoes.modelo = Some(modelo::procurar(nome)?);
            }
            _ => return Err(format!("Não há a opção \"{opcao}\".")),
        }
    }
    Ok(opcoes)
}

fn main() {
    let opcoes = ler_opcoes(rune::extra_args()).unwrap_or_else(|erro| {
        eprintln!("{erro}\n{USO}");
        std::process::exit(2);
    });
    let endereco = opcoes.endereco;
    let app = App::new(AppSpec {
        min_size: Some((480.0, 320.0)),
        poll: Some(passar_o_tempo),
        ..AppSpec::new(
            "TPSimulator",
            (480.0, 760.0),
            || unreachable!("o estado vem de App::init"),
            view::view,
        )
    })
    .window_options(WindowOptions::default().borderless(true))
    .on_placement(mudou_de_lugar)
    .on_close(fechou);
    let mut preferencias = preferencias::arquivo_padrao(opcoes.modelo)
        .map(Preferencias::ler)
        .unwrap_or_default();
    if let Some(modelo) = opcoes.modelo {
        preferencias.modelo = modelo;
    }
    let app = match preferencias.janela {
        Some(lugar) => app.window_placement(lugar),
        None => app,
    };
    let (impressora, janela) = (app.handle(), app.handle());
    app.init(move || {
        let abrir_porta = move || {
            let impressora = impressora.clone();
            Servidor::abrir(&endereco, move || impressora.wake())
                .map_err(|erro| explicar(&endereco, &erro))
        };
        State::novo(abrir_porta, preferencias, Som::novo())
    })
    .on_ready(move |_| janela.update(|s, _| s.ligar()))
    .run();
}

fn explicar(endereco: &str, erro: &io::Error) -> String {
    // O macOS só tem o 127.0.0.1: lá, a saída é outra porta.
    let outro = if cfg!(target_os = "macos") {
        "127.0.0.1:9101"
    } else {
        "127.0.0.2:9100"
    };
    match erro.kind() {
        io::ErrorKind::AddrInUse => format!(
            "{endereco} já está em uso. Feche o outro programa ou abra o simulador com \
             --listen {outro}"
        ),
        _ => format!("Não foi possível abrir {endereco}: {erro}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modelo::BEMATECH_MP4200_TH;

    fn ler(argumentos: &[&str]) -> Result<Opcoes, String> {
        let argumentos: Vec<String> = argumentos.iter().map(|a| a.to_string()).collect();
        ler_opcoes(&argumentos)
    }

    #[test]
    fn le_o_endereco_e_o_modelo() {
        let padrao = ler(&[]).unwrap();
        assert_eq!(
            (padrao.endereco.as_str(), padrao.modelo),
            ("0.0.0.0:9100", None)
        );
        let opcoes = ler(&["--listen", "0.0.0.0:9101", "--model", "MP4200TH"]).unwrap();
        assert_eq!(opcoes.endereco, "0.0.0.0:9101");
        assert_eq!(opcoes.modelo, Some(&BEMATECH_MP4200_TH));
        let ao_contrario = ler(&["--model", "MP-4200 TH", "--listen", "0.0.0.0:9101"]);
        assert_eq!(ao_contrario, Ok(opcoes));
    }

    #[test]
    fn o_que_nao_se_entende_na_linha_de_comando() {
        assert_eq!(
            ler(&["--listen"]).unwrap_err(),
            "Falta o endereço depois de --listen."
        );
        assert_eq!(
            ler(&["--model"]).unwrap_err(),
            "Falta o modelo depois de --model."
        );
        assert!(
            ler(&["--model", "TM-T88"])
                .unwrap_err()
                .starts_with("Não há o modelo")
        );
        assert_eq!(ler(&["9101"]).unwrap_err(), "Não há a opção \"9101\".");
    }
}
