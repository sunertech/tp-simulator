//! TPSimulator: simulador de impressora térmica de rede. O plano está em `docs/PLANO.md`.

#![forbid(unsafe_code)]

mod view;

use rune::AppSpec;

#[derive(Default)]
pub struct State;

fn main() {
    rune::run(AppSpec::new(
        "TPSimulator",
        (480.0, 760.0),
        State::default,
        view::view,
    ));
}
