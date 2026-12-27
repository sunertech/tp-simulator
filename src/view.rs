//! A janela: o papel impresso, com rolagem, e os controles por cima.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::{Color, Cx, El, GrowthSpec, Pixels, ScrollSpec, col, el};

use crate::State;
use crate::controles;
use crate::papel::{Conteudo, Trecho};

/// Tamanho de um ponto impresso na tela. Um trecho cheio dá uma altura inteira (56), o que evita
/// riscos entre uma imagem e outra.
const ESCALA: f32 = 0.7;
/// A chave do elemento que rola.
pub const ROLAGEM: &str = "rolagem";

const ALTURA_DO_CORTE: f32 = 12.0;
/// Mais que isso, as imagens que saíram da tela são descartadas.
const MAXIMO_DE_IMAGENS: usize = 200;

const COR_DO_PAPEL: [u8; 4] = [0xF8, 0xF8, 0xF5, 0xFF];
const COR_DA_TINTA: [u8; 4] = [0x1B, 0x1B, 0x1E, 0xFF];

/// As imagens dos trechos que estão na tela, com quantos bytes cada trecho tinha.
pub type Imagens = RefCell<HashMap<u64, (usize, Pixels)>>;

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    let papel = col()
        .key("papel")
        .w_full()
        .pt(16.0)
        .growth(GrowthSpec::default())
        .instant_changes()
        .virtual_rows(
            s.impressora.papel().trechos().len(),
            100.0,
            |s: &State, i| s.impressora.papel().trechos()[i].id.to_string().into(),
            desenhar,
        )
        .virtual_row_heights(|s: &State, i| altura(s, &s.impressora.papel().trechos()[i]));
    let rolagem = col()
        .key(ROLAGEM)
        .w_full()
        .shrink()
        .scroll(ScrollSpec::stick_bottom())
        .child(papel);
    // Com pouco papel, ele fica encostado embaixo, de onde sai.
    let mut janela = col()
        .key("janela")
        .w_full()
        .h_full()
        .justify_end()
        .fill(cor("#24262A"))
        .hover_group()
        .on_hover_change(|s: &mut State, dentro, _| s.menu_aberto &= dentro)
        .child(rolagem);
    // Embaixo do papel, que sobe para ela caber.
    if let Some(gavetas) = controles::gavetas(s) {
        janela = janela.child(gavetas);
    }
    if let Some(aviso) = &s.aviso {
        janela = janela.child(controles::aviso(aviso));
    }
    janela = janela.child(controles::avisos(s));
    janela = janela
        .child(controles::barra(s))
        .child(controles::botoes(s));
    if s.menu_aberto {
        janela = janela.child(controles::menu(s));
    }
    janela.children(controles::bordas())
}

fn desenhar(s: &State, i: usize) -> El {
    let trecho = &s.impressora.papel().trechos()[i];
    let largura = trecho.largura as f32 * ESCALA;
    let linha = el()
        .w_full()
        .h(altura(s, trecho))
        .justify_center()
        .items_start();
    match &trecho.conteudo {
        Conteudo::Linhas(linhas) => {
            let altura_da_imagem = quantas(trecho, linhas) as f32 * ESCALA;
            let imagem = el()
                .size(largura, altura_da_imagem)
                .pixels(&imagem(s, trecho, linhas));
            linha.child(
                el().size(largura, altura(s, trecho))
                    .justify_center()
                    .items_start()
                    .fill(cor("#F8F8F5"))
                    .child(imagem),
            )
        }
        // Corte parcial: um ponto no meio segura os dois cupons.
        Conteudo::Corte { preso: true } => {
            linha.child(el().size(8.0, ALTURA_DO_CORTE).fill(cor("#F8F8F5")))
        }
        Conteudo::Corte { preso: false } => linha,
    }
}

fn quantas(trecho: &Trecho, linhas: &[u8]) -> usize {
    linhas.len() / (trecho.largura / 8)
}

fn altura(_: &State, trecho: &Trecho) -> f32 {
    match &trecho.conteudo {
        Conteudo::Linhas(linhas) => (quantas(trecho, linhas) as f32 * ESCALA).ceil(),
        Conteudo::Corte { .. } => ALTURA_DO_CORTE,
    }
}

fn imagem(s: &State, trecho: &Trecho, linhas: &[u8]) -> Pixels {
    let id = trecho.id;
    let mut imagens = s.imagens.borrow_mut();
    if let Some((bytes, imagem)) = imagens.get(&id)
        && *bytes == linhas.len()
    {
        return imagem.clone();
    }
    if imagens.len() >= MAXIMO_DE_IMAGENS {
        imagens.clear();
    }
    let (largura, altura) = (trecho.largura as u32, quantas(trecho, linhas) as u32);
    let imagem = Pixels::from_rgba(largura, altura, em_rgba(linhas));
    imagens.insert(id, (linhas.len(), imagem.clone()));
    imagem
}

/// Linhas de pontos, 8 por byte, nas cores do papel e da tinta.
pub fn em_rgba(linhas: &[u8]) -> Vec<u8> {
    linhas
        .iter()
        .flat_map(|byte| (0..8).map(move |bit| byte & (0x80 >> bit) != 0))
        .flat_map(|ponto| if ponto { COR_DA_TINTA } else { COR_DO_PAPEL })
        .collect()
}

pub fn cor(hex: &str) -> Color {
    rune::color::hex(hex).expect("cor válida")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modelo::ELGIN_I9;
    use crate::preferencias::Preferencias;
    use crate::servidor::Evento;
    use crate::som::Som;
    use rune::{Env, Runtime, WheelEvent};

    const PADRAO: &[u8] = include_bytes!("../tests/fixtures/elgin-i9/padrao.bin");
    const JANELA: (f32, f32) = (480.0, 760.0);

    fn imprimir(rt: &mut Runtime<State>, cupons: usize) {
        rt.update(|s, _| s.receber(Evento::Dados(PADRAO.repeat(cupons))));
        esperar(rt);
    }

    fn esperar(rt: &mut Runtime<State>) {
        while rt.state.impressora.ocupada() {
            rt.frame(1.0 / 60.0);
        }
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
    }

    fn abrir() -> Runtime<State> {
        let mut rt = Runtime::new(
            State::novo(|| unreachable!(), Preferencias::default(), Som::mudo()),
            view,
            JANELA,
            Env::new(true, 1.0),
        );
        rt.poll = Some(crate::passar_o_tempo);
        esperar(&mut rt);
        rt
    }

    /// Topo e base do papel na janela.
    fn bordas(rt: &Runtime<State>) -> (f32, f32) {
        let papel = rt.elements().into_iter();
        let [_, y, _, altura] = papel
            .filter(|e| e.key.as_deref() == Some("papel"))
            .map(|e| e.rect)
            .next()
            .unwrap();
        (y, y + altura)
    }

    #[test]
    fn com_pouco_papel_ele_fica_encostado_embaixo() {
        let rt = abrir();
        let (topo, base) = bordas(&rt);
        assert!(topo > JANELA.1 / 2.0, "topo em {topo}");
        assert_eq!(base, JANELA.1);
    }

    #[test]
    fn acompanha_o_cupom_novo_menos_quando_se_olha_o_historico() {
        let mut rt = abrir();
        imprimir(&mut rt, 20);
        assert_eq!(rt.scroll_at_bottom("rolagem"), Some(true));

        rt.wheel_event(WheelEvent::new(0.0, 400.0).at(200.0, 200.0).precise(true));
        esperar(&mut rt);
        let antes = rt.scroll_offset_f64("rolagem").unwrap().1;
        imprimir(&mut rt, 5);
        assert_eq!(rt.scroll_at_bottom("rolagem"), Some(false));
        assert_eq!(rt.scroll_offset_f64("rolagem").unwrap().1, antes);

        rt.wheel_event(WheelEvent::new(0.0, -9999.0).at(200.0, 200.0).precise(true));
        esperar(&mut rt);
        imprimir(&mut rt, 5);
        assert_eq!(rt.scroll_at_bottom("rolagem"), Some(true));
    }

    #[test]
    fn o_papel_sai_na_velocidade_da_impressora() {
        let mut rt = abrir();
        let altura = |rt: &Runtime<State>| {
            let (topo, base) = bordas(rt);
            assert!((base - JANELA.1).abs() < 1.0, "a base está em {base}");
            base - topo
        };
        let inicio = altura(&rt);
        // Cada cupom tem 94 linhas de pontos e avança mais 96 até a guilhotina.
        rt.update(|s, _| s.receber(Evento::Dados(PADRAO.repeat(10))));
        let (mut antes, mut quadros) = (inicio, 0);
        loop {
            rt.frame(1.0 / 60.0);
            if !rt.state.impressora.ocupada() {
                break;
            }
            quadros += 1;
            // Um quadro, um corte e o arredondamento de duas imagens.
            let por_quadro = ELGIN_I9.velocidade as f32 / 60.0 * ESCALA;
            let andou = altura(&rt) - antes;
            assert!((0.0..=por_quadro + ALTURA_DO_CORTE + 2.0).contains(&andou));
            antes += andou;
        }
        let segundos = 10.0 * (94.0 + 96.0) / ELGIN_I9.velocidade as f32;
        assert!((quadros as f32 / 60.0 - segundos).abs() < 0.1);
    }
}
