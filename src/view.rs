//! A janela do simulador. Por enquanto só o fundo, sem cupom nem botões.

use rune::{Cx, El, col, tok};

use crate::State;

pub fn view(_: &State, _: &mut Cx<State>) -> El {
    col().w_full().h_full().fill(tok::theme(true).bg)
}
