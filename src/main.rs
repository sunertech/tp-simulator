//! TPSimulator: simulador de impressora térmica de rede. O plano está em `docs/PLANO.md`.

#![forbid(unsafe_code)]

mod escpos;
mod modelo;
mod papel;
mod servidor;
mod view;

use std::io;

use rune::{App, AppSpec};

use crate::escpos::Interpretador;
use crate::modelo::ELGIN_I9;
use crate::papel::Papel;
use crate::servidor::Evento;

pub struct State {
    interpretador: Interpretador,
    pub papel: Papel,
    pub imagens: view::Imagens,
    /// Por que a impressora não está recebendo nada.
    pub aviso: Option<String>,
}

impl State {
    fn novo() -> Self {
        State {
            interpretador: Interpretador::default(),
            papel: Papel::novo(&ELGIN_I9),
            imagens: view::Imagens::default(),
            aviso: None,
        }
    }

    fn receber(&mut self, evento: Evento) {
        match evento {
            Evento::Dados(bytes) => {
                for comando in self.interpretador.receber(&bytes) {
                    self.papel.executar(comando);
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
        ..AppSpec::new("TPSimulator", (480.0, 760.0), State::novo, view::view)
    });
    let janela = app.handle();
    app.on_ready(move |_| {
        let impressora = janela.clone();
        let resultado = servidor::abrir(&endereco, move |evento| {
            impressora.update(move |s, _| s.receber(evento));
        });
        match resultado {
            Ok(aberta) => println!("Imprima em {aberta}"),
            Err(erro) => {
                let aviso = explicar(&endereco, &erro);
                eprintln!("{aviso}");
                janela.update(move |s, _| s.aviso = Some(aviso));
            }
        }
    })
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
