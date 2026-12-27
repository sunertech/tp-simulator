//! O que aparece quando o mouse está sobre a janela: a barra do topo e os botões. E o que aparece
//! sem ele: as gavetas abertas e os avisos.

use std::time::Duration;

use rune::{
    Color, Edge, El, Icon, Phase, ResizeEdge, Transition, Tx, col, el, icon, row, spacer, text,
};

use crate::State;
use crate::escpos::Comando;
use crate::modelo::MODELOS;
use crate::view::{ROLAGEM, cor};

const FUNDO: &str = "#17181B";
const BRANCO: &str = "#FFFFFF";
const CINZA: &str = "#9DA2AA";
const AMARELO: &str = "#FFD84D";
const VERDE: &str = "#3DDC7A";

const ALTURA_DA_BARRA: f32 = 56.0;
/// O que uma gaveta aberta ocupa embaixo da janela, com a margem.
const ALTURA_DA_GAVETA: f32 = 176.0;
/// As notas na gaveta, da menor à maior.
const NOTAS: [&str; 5] = ["#8AA9C9", "#B494C8", "#E08A6E", "#E8C468", "#8CC49A"];
/// O dourado e o prateado das moedas.
const MOEDAS: [&str; 2] = ["#D9B45A", "#C3C7CE"];

/// Segurando o botão Avançar: quanto espera para começar a repetir, e entre uma linha e outra.
const ESPERA_PARA_REPETIR: Duration = Duration::from_millis(400);
const ENTRE_LINHAS: Duration = Duration::from_millis(60);

static AVANCAR: Icon = Icon {
    name: "avancar",
    view: 24.0,
    body: r#"<path d="M12 4V16M6 11L12 17L18 11M5 21H19" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static CORTAR: Icon = Icon {
    name: "cortar",
    view: 24.0,
    body: r#"<path d="M9 6A3 3 0 1 1 3 6A3 3 0 1 1 9 6M9 18A3 3 0 1 1 3 18A3 3 0 1 1 9 18M20 4L8.1 15.9M14.5 14.5L20 20M8.1 8.1L12 12" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static ENERGIA: Icon = Icon {
    name: "energia",
    view: 24.0,
    body: r#"<path d="M12 3V12M18.4 6.6A9 9 0 1 1 5.6 6.6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static ABRIR_MENU: Icon = Icon {
    name: "abrir-menu",
    view: 24.0,
    body: r#"<path d="M6 9L12 15L18 9" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static ESCOLHIDO: Icon = Icon {
    name: "escolhido",
    view: 24.0,
    body: r#"<path d="M5 12L10 17L19 7" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static GAVETA: Icon = Icon {
    name: "gaveta",
    view: 24.0,
    body: r#"<path d="M4 4H20V20H4ZM4 12H20M10 16H14" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static BIP: Icon = Icon {
    name: "bip",
    view: 24.0,
    body: r#"<path d="M6 16V11A6 6 0 0 1 18 11V16L20 18H4ZM10 21H14" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static FECHAR: Icon = Icon {
    name: "fechar",
    view: 24.0,
    body: r#"<path d="M6 6L18 18M18 6L6 18" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Modelo, estado e fechar. Também serve para mover a janela.
pub fn barra(s: &State) -> El {
    let (luz, situacao) = match &s.servidor {
        Some(servidor) => (
            VERDE,
            format!("Ligada na porta {}", servidor.endereco().port()),
        ),
        None => (CINZA, "Desligada".to_string()),
    };
    let modelo = botao("modelo")
        .expanded(s.menu_aberto)
        .child(text(s.impressora.modelo().nome).color(cor(BRANCO)))
        .child(icon(&ABRIR_MENU, 18.0).color(cor(BRANCO)))
        .on_press(|s: &mut State| s.menu_aberto = !s.menu_aberto);
    let fechar = botao("fechar")
        .w(44.0)
        .px(0.0)
        .justify_center()
        .label("Fechar o simulador")
        .child(icon(&FECHAR, 18.0).color(cor(BRANCO)))
        .on_press(|_: &mut State, tx: &mut Tx| tx.close_window());
    let barra = row()
        .key("barra")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(ALTURA_DA_BARRA)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .fill(cor(FUNDO))
        .window_drag()
        .child(modelo)
        .child(spacer())
        .child(el().size(9.0, 9.0).radius(4.5).fill(cor(luz)))
        .child(text(situacao).key("situacao").color(cor(BRANCO)))
        .child(fechar);
    so_com_o_mouse(s, barra)
}

/// Os botões da impressora.
pub fn botoes(s: &State) -> El {
    let ligada = s.servidor.is_some();
    let avancar = so_ligada(
        ligada,
        botao("avancar"),
        &AVANCAR,
        "Avançar",
        AMARELO,
        |b| {
            b.on_press(avancar_linha)
                .on_drag(|s: &mut State, gesto, tx| {
                    if tx.drag_repeat() {
                        avancar_linha(s, tx);
                        tx.drag_repeat_after(ENTRE_LINHAS);
                    } else if gesto.phase == Phase::Down {
                        tx.drag_repeat_after(ESPERA_PARA_REPETIR);
                    }
                })
        },
    );
    // Sem guilhotina, o papel se destaca na serrilha.
    let cortar = match s.impressora.modelo().guilhotina {
        true => "Cortar",
        false => "Destacar",
    };
    let cortar = so_ligada(ligada, botao("cortar"), &CORTAR, cortar, BRANCO, |b| {
        b.on_press(cortar_papel)
    });
    let energia = if ligada {
        com_icone(botao("energia"), &ENERGIA, "Desligar", BRANCO)
            .on_press(|s: &mut State| s.desligar())
    } else {
        com_icone(botao("energia"), &ENERGIA, "Ligar", VERDE).on_press(|s: &mut State| s.ligar())
    };
    let painel = row()
        .key("botoes")
        .padding(6.0)
        .gap(2.0)
        .radius(12.0)
        .fill(cor(FUNDO))
        .child(avancar)
        .child(cortar)
        .child(energia);
    // Com uma gaveta aberta, acima dela, para não cobrir o Fechar.
    let embaixo = match s.gavetas.contains(&true) {
        true => ALTURA_DA_GAVETA + 8.0,
        false => 20.0,
    };
    so_com_o_mouse(
        s,
        row()
            .pin(Some(0.0), None, Some(0.0), Some(embaixo))
            .justify_center()
            .child(painel),
    )
}

/// A lista de modelos, por cima de tudo. Clicar fora fecha.
pub fn menu(s: &State) -> El {
    let item = |chave, nome: &str, tinta| {
        botao(chave)
            .w_full()
            .role("menuitem")
            .child(text(nome).color(cor(tinta)).grow(1.0))
    };
    let itens = MODELOS.map(|modelo| {
        let item = item(modelo.chave, modelo.nome, BRANCO);
        if std::ptr::eq(modelo, s.impressora.modelo()) {
            item.fill(Color::WHITE.alpha(0.1))
                .child(icon(&ESCOLHIDO, 18.0).color(cor(BRANCO)))
                .on_press(fechar_menu)
        } else {
            item.on_press(move |s: &mut State| {
                s.trocar_modelo(modelo);
                fechar_menu(s);
            })
        }
    });
    let lista = col()
        .key("menu")
        .role("menu")
        .pin(Some(8.0), Some(ALTURA_DA_BARRA + 4.0), None, None)
        .w(290.0)
        .padding(6.0)
        .radius(10.0)
        .fill(cor(FUNDO))
        // O clique entre os itens para aqui, em vez de chegar ao fundo, que fecha o menu.
        .on_background_press(|_: &mut State| {})
        .on_escape(|s: &mut State, _| fechar_menu(s))
        .children(itens);
    el().key("fora-do-menu")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_background_press(fechar_menu)
        .child(lista)
}

/// Que a impressora bipou. Aparece por um tempo, mesmo sem o mouse, abaixo da barra.
pub fn avisos(s: &State) -> El {
    let bip = s.bip.map(|_| etiqueta("bip", &BIP, "Aviso sonoro"));
    col()
        .key("avisos")
        .pin(Some(0.0), Some(ALTURA_DA_BARRA + 12.0), Some(0.0), None)
        .gap(8.0)
        .items_center()
        .children(bip)
}

/// As gavetas abertas, embaixo do papel, vistas de cima: as notas atrás, as moedas na frente e o
/// Fechar no puxador. Aparecem mesmo sem o mouse e ficam até alguém fechar.
pub fn gavetas(s: &State) -> Option<El> {
    let abertas: Vec<El> = (0..2)
        .filter(|&i| s.gavetas[i])
        .map(|i| gaveta(i as u8 + 1))
        .collect();
    if abertas.is_empty() {
        return None;
    }
    let gavetas = row()
        .key("gavetas")
        .w_full()
        .h(ALTURA_DA_GAVETA)
        .px(16.0)
        .pt(8.0)
        .pb(12.0)
        .gap(12.0)
        .children(abertas);
    Some(gavetas)
}

fn gaveta(n: u8) -> El {
    let divisoria = |e: El| e.grow(1.0).radius(4.0).fill(cor("#1C1D21"));
    let nota = |tinta: &str| {
        // A beirada das de baixo aparece atrás da de cima.
        let beirada = |alfa| {
            el().w_full()
                .h(3.0)
                .radius(1.0)
                .fill(cor(tinta).alpha(alfa))
        };
        divisoria(col())
            .h(52.0)
            .px(5.0)
            .pt(5.0)
            .gap(2.0)
            .child(beirada(0.45))
            .child(beirada(0.7))
            .child(el().w_full().h(32.0).radius(2.0).fill(cor(tinta)))
    };
    let moedas = |i: usize| {
        let moeda = |tinta| el().size(14.0, 14.0).radius(7.0).fill(cor(tinta));
        divisoria(row())
            .h(30.0)
            .gap(3.0)
            .justify_center()
            .items_center()
            .child(moeda(MOEDAS[i % 2]))
            .child(moeda(MOEDAS[(i + 1) % 2]))
    };
    let bandeja = col()
        .padding(8.0)
        .gap(6.0)
        .corners([10.0, 10.0, 0.0, 0.0])
        .fill(cor("#3A3D43"))
        .child(row().gap(6.0).children(NOTAS.map(nota)))
        .child(row().gap(6.0).children((0..5).map(moedas)));
    let fechar = botao_fechar(n);
    let frente = row()
        .h(52.0)
        .pl(14.0)
        .pr(8.0)
        .gap(10.0)
        .items_center()
        .corners([0.0, 0.0, 10.0, 10.0])
        .fill(cor(FUNDO))
        .child(icon(&GAVETA, 18.0).color(cor(AMARELO)))
        .child(text(format!("Gaveta {n}")).color(cor(BRANCO)))
        .child(spacer())
        .child(fechar);
    col()
        .key(format!("gaveta-{n}"))
        .role("status")
        .label(format!("Gaveta {n} aberta"))
        .grow(1.0)
        // Sai de baixo, como do balcão, e volta para lá ao fechar.
        .transition(Transition::move_edge(Edge::Bottom).fade_last(0.01))
        .child(bandeja)
        .child(frente)
}

fn botao_fechar(n: u8) -> El {
    let chave: &'static str = match n {
        1 => "fechar-gaveta-1",
        _ => "fechar-gaveta-2",
    };
    botao(chave)
        .h(36.0)
        .label(format!("Fechar a gaveta {n}"))
        .fill(cor(AMARELO))
        .hover_fill(cor("#FFE57F"))
        .child(text("Fechar").color(cor("#231C00")))
        .on_press(move |s: &mut State| s.gavetas[usize::from(n - 1)] = false)
}

fn etiqueta(chave: &'static str, icone: &'static Icon, texto: &str) -> El {
    row()
        .key(chave)
        .role("status")
        .h(44.0)
        .px(16.0)
        .gap(10.0)
        .items_center()
        .radius(22.0)
        .fill(cor(FUNDO))
        // Desce um pouco ao aparecer e sobe ao sumir.
        .transition(Transition::offset(0.0, -12.0).combined(Transition::opacity()))
        .child(icon(icone, 18.0).color(cor(AMARELO)))
        .child(text(texto).key(format!("{chave}-texto")).color(cor(BRANCO)))
}

/// Por que a impressora não ligou. Aparece mesmo sem o mouse, abaixo da barra.
pub fn aviso(aviso: &str) -> El {
    let tentar = botao("tentar")
        .fill(cor("#231C00"))
        .child(text("Tentar de novo").color(cor(BRANCO)))
        .on_press(|s: &mut State| s.ligar());
    row()
        .key("aviso")
        .role("alert")
        .pin(Some(16.0), Some(ALTURA_DA_BARRA + 12.0), Some(16.0), None)
        .padding(14.0)
        .gap(16.0)
        .radius(10.0)
        .items_center()
        .fill(cor(AMARELO))
        .child(text(aviso).wrap().grow(1.0).color(cor("#231C00")))
        .child(tentar)
}

/// Sem moldura, o gerenciador de janelas não oferece as bordas de redimensionar.
pub fn bordas() -> [El; 8] {
    const FAIXA: f32 = 5.0;
    const CANTO: f32 = 12.0;
    let canto = || el().size(CANTO, CANTO);
    let (zero, desvio) = (Some(0.0), Some(CANTO));
    [
        (
            ResizeEdge::North,
            el().h(FAIXA).pin(desvio, zero, desvio, None),
        ),
        (
            ResizeEdge::South,
            el().h(FAIXA).pin(desvio, None, desvio, zero),
        ),
        (
            ResizeEdge::West,
            el().w(FAIXA).pin(zero, desvio, None, desvio),
        ),
        (
            ResizeEdge::East,
            el().w(FAIXA).pin(None, desvio, zero, desvio),
        ),
        (ResizeEdge::NorthWest, canto().pin(zero, zero, None, None)),
        (ResizeEdge::NorthEast, canto().pin(None, zero, zero, None)),
        (ResizeEdge::SouthWest, canto().pin(zero, None, None, zero)),
        (ResizeEdge::SouthEast, canto().pin(None, None, zero, zero)),
    ]
    .map(|(borda, e)| e.window_resize(borda))
}

pub fn avancar_linha(s: &mut State, tx: &mut Tx) {
    s.impressora.receber(Comando::AvancarLinhas(1));
    tx.scroll_to_bottom(ROLAGEM);
}

pub fn cortar_papel(s: &mut State, tx: &mut Tx) {
    s.impressora.receber(Comando::AvancarECortar(0));
    tx.scroll_to_bottom(ROLAGEM);
}

fn fechar_menu(s: &mut State) {
    s.menu_aberto = false;
}

/// Com o menu aberto, os controles ficam: sumir com o botão do menu deixaria a lista solta.
fn so_com_o_mouse(s: &State, e: El) -> El {
    if s.menu_aberto {
        e
    } else {
        e.group_opacity(0.0, 1.0)
    }
}

fn botao(chave: &'static str) -> El {
    row()
        .key(chave)
        .h(44.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .focusable(true)
        .hover_fill(Color::WHITE.alpha(0.1))
}

fn com_icone(botao: El, icone: &'static Icon, rotulo: &str, tinta: &str) -> El {
    botao
        .child(icon(icone, 18.0).color(cor(tinta)))
        .child(text(rotulo).color(cor(tinta)))
}

/// Um botão que não faz nada com a impressora desligada.
fn so_ligada(
    ligada: bool,
    botao: El,
    icone: &'static Icon,
    rotulo: &str,
    tinta: &str,
    acao: impl FnOnce(El) -> El,
) -> El {
    if ligada {
        acao(com_icone(botao, icone, rotulo, tinta))
    } else {
        com_icone(botao, icone, rotulo, CINZA)
            .focusable(false)
            .disabled(true)
            .hover_fill(Color::TRANSPARENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escpos::Bip;
    use crate::modelo::GENERICO_POS58;
    use crate::papel::Conteudo;
    use crate::preferencias::Preferencias;
    use crate::servidor::Servidor;
    use crate::som::Som;
    use crate::view::view;
    use rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
    use std::cell::Cell;
    use std::net::TcpStream;
    use std::rc::Rc;

    type Janela = Runtime<State>;

    fn abrir() -> Janela {
        let estado = State::novo(
            || Servidor::abrir("127.0.0.1:0", || {}).map_err(|erro| erro.to_string()),
            Preferencias::default(),
            Som::mudo(),
        );
        com_estado(estado)
    }

    fn com_estado(mut estado: State) -> Janela {
        estado.ligar();
        let mut rt = Runtime::new(estado, view, (480.0, 760.0), Env::new(true, 1.0));
        rt.poll = Some(crate::passar_o_tempo);
        esperar(&mut rt, 1.0);
        rt
    }

    fn esperar(rt: &mut Janela, segundos: f64) {
        for _ in 0..(segundos * 60.0).round() as usize {
            rt.frame(1.0 / 60.0);
        }
    }

    fn elemento(rt: &Janela, chave: &str) -> Option<ElementInfo> {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(chave) && !e.exiting)
    }

    fn opacidade(rt: &Janela, chave: &str) -> f32 {
        elemento(rt, chave).unwrap().opacity
    }

    fn ponteiro_em(rt: &mut Janela, chave: &str) -> (f32, f32) {
        let (x, y) = rt.find(chave).unwrap();
        rt.pointer_move(x, y);
        esperar(rt, 0.5);
        (x, y)
    }

    fn clicar(rt: &mut Janela, chave: &str) {
        segurar(rt, chave, 0.1);
    }

    fn segurar(rt: &mut Janela, chave: &str, segundos: f64) {
        let (x, y) = ponteiro_em(rt, chave);
        rt.pointer_down(x, y);
        esperar(rt, segundos);
        rt.pointer_up(x, y);
        esperar(rt, 0.5);
    }

    /// Quantas linhas de pontos o papel tem.
    fn pontos(rt: &Janela) -> usize {
        let trechos = rt.state.impressora.papel().trechos().iter();
        trechos
            .map(|t| match &t.conteudo {
                Conteudo::Linhas(l) => l.len() / (t.largura / 8),
                Conteudo::Corte { .. } => 0,
            })
            .sum()
    }

    fn cortes(rt: &Janela) -> usize {
        let trechos = rt.state.impressora.papel().trechos().iter();
        trechos
            .filter(|t| matches!(t.conteudo, Conteudo::Corte { .. }))
            .count()
    }

    #[test]
    fn os_controles_so_aparecem_com_o_mouse_na_janela() {
        let mut rt = abrir();
        for chave in ["barra", "botoes"] {
            assert_eq!(opacidade(&rt, chave), 0.0);
        }
        // Em qualquer lugar da janela, não só sobre os botões.
        rt.pointer_move(240.0, 400.0);
        esperar(&mut rt, 1.0);
        for chave in ["barra", "botoes"] {
            assert_eq!(opacidade(&rt, chave), 1.0);
        }
        rt.pointer_leave();
        esperar(&mut rt, 1.0);
        for chave in ["barra", "botoes"] {
            assert_eq!(opacidade(&rt, chave), 0.0);
        }
    }

    #[test]
    fn avancar_anda_uma_linha_por_clique_e_varias_segurando() {
        let mut rt = abrir();
        let antes = pontos(&rt);
        clicar(&mut rt, "avancar");
        assert_eq!(pontos(&rt), antes + 30);

        segurar(&mut rt, "avancar", 1.5);
        assert!(pontos(&rt) >= antes + 30 * 10, "{} pontos", pontos(&rt));
        let parado = pontos(&rt);
        esperar(&mut rt, 1.0);
        assert_eq!(pontos(&rt), parado, "parou ao soltar");
    }

    #[test]
    fn cortar_separa_o_cupom() {
        let mut rt = abrir();
        clicar(&mut rt, "cortar");
        assert_eq!(cortes(&rt), 1);
        clicar(&mut rt, "avancar");
        clicar(&mut rt, "cortar");
        assert_eq!(cortes(&rt), 2);
    }

    #[test]
    fn desligada_recusa_conexao_e_so_aceita_ser_ligada() {
        let mut rt = abrir();
        let endereco = rt.state.servidor.as_ref().unwrap().endereco();
        TcpStream::connect(endereco).unwrap();

        clicar(&mut rt, "energia");
        assert!(TcpStream::connect(endereco).is_err());
        let antes = pontos(&rt);
        clicar(&mut rt, "avancar");
        clicar(&mut rt, "cortar");
        assert_eq!((pontos(&rt), cortes(&rt)), (antes, 0));

        clicar(&mut rt, "energia");
        let endereco = rt.state.servidor.as_ref().unwrap().endereco();
        TcpStream::connect(endereco).unwrap();
    }

    #[test]
    fn papel_de_outra_largura_e_outro_rolo() {
        let mut rt = abrir();
        clicar(&mut rt, "avancar");
        let antes = pontos(&rt);
        clicar(&mut rt, "modelo");
        clicar(&mut rt, "generico-pos-58");
        esperar(&mut rt, 1.0);
        // O papel de 80 mm fica, separado do rolo novo, que já vai da cabeça à serrilha.
        let trechos = rt.state.impressora.papel().trechos();
        let novo = trechos.iter().position(|t| t.largura == 464).unwrap();
        assert!(trechos[..novo].iter().all(|t| t.largura == 640));
        assert!(trechos[novo..].iter().all(|t| t.largura == 464));
        let separacao = &trechos[novo].conteudo;
        assert!(matches!(separacao, Conteudo::Corte { preso: false }));
        assert_eq!(pontos(&rt), antes + GENERICO_POS58.ate_guilhotina);
        // Destacar não deixa ponto preso.
        clicar(&mut rt, "cortar");
        esperar(&mut rt, 3.0);
        let trechos = rt.state.impressora.papel().trechos();
        let ultimo_corte = trechos.iter().rev().find_map(|t| match t.conteudo {
            Conteudo::Corte { preso } => Some(preso),
            Conteudo::Linhas(_) => None,
        });
        assert_eq!(ultimo_corte, Some(false));
        assert_eq!(cortes(&rt), 2);
    }

    #[test]
    fn trocar_de_modelo_mantem_o_papel() {
        let mut rt = abrir();
        clicar(&mut rt, "avancar");
        let antes = pontos(&rt);
        clicar(&mut rt, "modelo");
        clicar(&mut rt, "bematech-mp4200-th");
        esperar(&mut rt, 1.0);
        assert_eq!(rt.state.impressora.modelo().nome, "Bematech MP-4200 TH");
        assert_eq!(rt.state.preferencias.modelo.nome, "Bematech MP-4200 TH");
        assert!(elemento(&rt, "menu").is_none());
        assert_eq!(pontos(&rt), antes);

        clicar(&mut rt, "modelo");
        clicar(&mut rt, "epson-tm-t20");
        assert_eq!(rt.state.impressora.modelo().nome, "Epson TM-T20");
        assert_eq!(pontos(&rt), antes);

        clicar(&mut rt, "modelo");
        clicar(&mut rt, "elgin-i9");
        assert_eq!(rt.state.impressora.modelo().nome, "Elgin i9");
    }

    #[test]
    fn o_menu_abre_e_fecha() {
        let fechar: [fn(&mut Janela); 5] = [
            |rt| clicar(rt, "elgin-i9"),
            |rt| clicar(rt, "modelo"),
            |rt| {
                rt.key(KeyEvent {
                    key: Key::Escape,
                    mods: Mods::default(),
                })
            },
            |rt| {
                rt.pointer_down(240.0, 600.0);
                rt.pointer_up(240.0, 600.0);
            },
            |rt| rt.pointer_leave(),
        ];
        for (i, fechar) in fechar.into_iter().enumerate() {
            let mut rt = abrir();
            clicar(&mut rt, "modelo");
            assert!(elemento(&rt, "menu").is_some());
            fechar(&mut rt);
            esperar(&mut rt, 1.0);
            assert!(elemento(&rt, "menu").is_none(), "jeito {i} de fechar");
        }
    }

    #[test]
    fn a_gaveta_fica_aberta_ate_fechar() {
        let mut rt = abrir();
        assert!(elemento(&rt, "gavetas").is_none());
        rt.state.impressora.receber(Comando::AbrirGaveta(2));
        esperar(&mut rt, 1.0);
        // Sem o mouse sobre a janela.
        assert_eq!(opacidade(&rt, "gaveta-2"), 1.0);
        assert!(elemento(&rt, "gaveta-1").is_none());
        rt.state.impressora.receber(Comando::AbrirGaveta(1));
        esperar(&mut rt, 6.0);
        assert!(elemento(&rt, "gaveta-1").is_some() && elemento(&rt, "gaveta-2").is_some());
        // O papel sobe para a gaveta caber.
        let [_, topo, _, _] = elemento(&rt, "gavetas").unwrap().rect;
        let [_, y, _, altura] = elemento(&rt, ROLAGEM).unwrap().rect;
        assert!(
            y + altura <= topo + 0.5,
            "o papel termina em {}",
            y + altura
        );

        clicar(&mut rt, "fechar-gaveta-2");
        esperar(&mut rt, 1.0);
        assert_eq!(rt.state.gavetas, [true, false]);
        assert!(elemento(&rt, "gaveta-2").is_none());
        clicar(&mut rt, "fechar-gaveta-1");
        esperar(&mut rt, 1.0);
        assert!(elemento(&rt, "gavetas").is_none());
    }

    #[test]
    fn com_a_gaveta_aberta_os_botoes_ficam_acima_dela() {
        let mut rt = abrir();
        rt.state.impressora.receber(Comando::AbrirGaveta(1));
        esperar(&mut rt, 1.0);
        rt.pointer_move(240.0, 300.0);
        esperar(&mut rt, 1.0);
        let [_, y, _, altura] = elemento(&rt, "botoes").unwrap().rect;
        let [_, topo, _, _] = elemento(&rt, "gavetas").unwrap().rect;
        assert!(y + altura <= topo, "os botões terminam em {}", y + altura);
        // O Avançar continua andando o papel.
        let antes = pontos(&rt);
        clicar(&mut rt, "avancar");
        assert_eq!(pontos(&rt), antes + 30);
    }

    #[test]
    fn bipa_e_avisa_junto_com_a_gaveta() {
        let mut rt = abrir();
        let (som, tocados) = Som::para_teste();
        rt.state.som = som;
        let bip = Bip::um(Duration::from_millis(200));
        rt.state.impressora.receber(Comando::Bipar(bip));
        rt.state.impressora.receber(Comando::AbrirGaveta(1));
        esperar(&mut rt, 1.0);
        assert_eq!(tocados.try_iter().collect::<Vec<_>>(), [bip]);
        let texto = elemento(&rt, "bip-texto").and_then(|e| e.text);
        assert_eq!(texto.as_deref(), Some("Aviso sonoro"));
        assert_eq!(opacidade(&rt, "bip"), 1.0);
        assert_eq!(opacidade(&rt, "gaveta-1"), 1.0);
        // O aviso some; a gaveta, não.
        esperar(&mut rt, 4.0);
        assert!(elemento(&rt, "bip").is_none());
        assert!(elemento(&rt, "gaveta-1").is_some());
    }

    #[test]
    fn porta_ocupada_avisa_sem_o_mouse_e_deixa_tentar_de_novo() {
        let ocupada = Rc::new(Cell::new(true));
        let agora = ocupada.clone();
        let abrir_porta = move || {
            if agora.get() {
                return Err("9100 já está em uso".into());
            }
            Servidor::abrir("127.0.0.1:0", || {}).map_err(|erro| erro.to_string())
        };
        let mut rt = com_estado(State::novo(
            abrir_porta,
            Preferencias::default(),
            Som::mudo(),
        ));
        assert_eq!(opacidade(&rt, "aviso"), 1.0);

        // Nem a barra, que aparece com o mouse, pode cobrir o botão.
        clicar(&mut rt, "tentar");
        assert!(rt.state.servidor.is_none());
        ocupada.set(false);
        clicar(&mut rt, "tentar");
        assert!(rt.state.servidor.is_some());
        assert!(elemento(&rt, "aviso").is_none());
    }
}
