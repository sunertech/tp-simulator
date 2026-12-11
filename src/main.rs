//! TPSimulator: simulador de impressora térmica de rede. O plano está em `docs/PLANO.md`.

#![forbid(unsafe_code)]

mod controles;
mod escpos;
mod fonte;
mod impressora;
mod modelo;
mod pagina;
mod papel;
mod servidor;
mod view;

use std::io;

use rune::{App, AppSpec, WindowOptions};

use crate::escpos::{Comando, Interpretador};
use crate::impressora::Impressora;
use crate::modelo::ELGIN_I9;
use crate::servidor::{Evento, Servidor};

pub struct State {
    interpretador: Interpretador,
    pub impressora: Impressora,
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
                // Ligar esquece o que os programas tinham configurado.
                self.interpretador.interromper();
                self.impressora.executar(Comando::Reiniciar);
            }
            Err(aviso) => {
                eprintln!("{aviso}");
                self.aviso = Some(aviso);
            }
        }
    }

    pub fn desligar(&mut self) {
        self.servidor = None;
    }

    fn receber(&mut self, evento: Evento) {
        match evento {
            Evento::Dados(bytes) => {
                for comando in self.interpretador.receber(&bytes) {
                    self.impressora.executar(comando);
                }
            }
            Evento::Fim => self.interpretador.interromper(),
        }
    }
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
            Servidor::abrir(&endereco, move |evento| {
                impressora.update(move |s: &mut State, _| s.receber(evento));
            })
            .map_err(|erro| explicar(&endereco, &erro))
        })
    })
    .on_ready(move |_| janela.update(|s, _| s.ligar()))
    .run();
}

fn explicar(endereco: &str, erro: &io::Error) -> String {
    match erro.kind() {
        io::ErrorKind::AddrInUse => format!(
            "{endereco} já está em uso. Feche o outro programa ou abra o simulador com \
             --listen 127.0.0.2:9100"
        ),
        _ => format!("Não foi possível abrir {endereco}: {erro}"),
    }
}
