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
mod servidor;
mod view;

use std::io;
use std::time::Duration;

use rune::{App, AppSpec, Tx, WindowOptions};

use crate::escpos::Interpretador;
use crate::impressora::Impressora;
use crate::modelo::{ELGIN_I9, Modelo};
use crate::servidor::{Evento, Servidor};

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
}

impl State {
    fn novo(abrir_porta: impl Fn() -> Result<Servidor, String> + 'static) -> Self {
        State {
            interpretador: Interpretador::default(),
            impressora: Impressora::nova(&ELGIN_I9),
            andou_ate: None,
            imagens: view::Imagens::default(),
            abrir_porta: Box::new(abrir_porta),
            servidor: None,
            aviso: None,
            menu_aberto: false,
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
    faltam < linhas
}

fn main() {
    let endereco = match rune::extra_args() {
        [] => "0.0.0.0:9100".to_string(),
        [opcao, endereco] if opcao == "--listen" => endereco.clone(),
        _ => {
            eprintln!("Uso: tpsimulator [--listen ENDEREÇO:PORTA]");
            std::process::exit(2);
        }
    };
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
    .window_options(WindowOptions::default().borderless(true));
    let (impressora, janela) = (app.handle(), app.handle());
    app.init(move || {
        State::novo(move || {
            let impressora = impressora.clone();
            Servidor::abrir(&endereco, move || impressora.wake())
                .map_err(|erro| explicar(&endereco, &erro))
        })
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
