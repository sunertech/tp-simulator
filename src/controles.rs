//! O que aparece quando o mouse está sobre a janela: a barra do topo e os botões.

use std::time::Duration;

use rune::{Color, El, Icon, Phase, ResizeEdge, Transition, Tx, col, el, icon, row, spacer, text};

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
            b.on_press(avancar).on_drag(|s: &mut State, gesto, tx| {
                if tx.drag_repeat() {
                    avancar(s, tx);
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
        b.on_press(|s: &mut State, tx: &mut Tx| {
            s.impressora.receber(Comando::AvancarECortar(0));
            tx.scroll_to_bottom(ROLAGEM);
        })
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
    so_com_o_mouse(
        s,
        row()
            .pin(Some(0.0), None, Some(0.0), Some(20.0))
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

/// Que gaveta abriu e se a impressora bipou. Aparecem por um tempo, mesmo sem o mouse, abaixo da
/// barra.
pub fn avisos(s: &State) -> El {
    let gaveta = match s.gavetas.map(|ate| ate.is_some()) {
        [true, true] => Some("Gavetas 1 e 2 abriram"),
        [true, false] => Some("Gaveta 1 abriu"),
        [false, true] => Some("Gaveta 2 abriu"),
        [false, false] => None,
    };
    let bip = s.bip.map(|_| "Aviso sonoro");
    let avisos = [("gaveta", &GAVETA, gaveta), ("bip", &BIP, bip)]
        .into_iter()
        .filter_map(|(chave, icone, texto)| Some(etiqueta(chave, icone, texto?)));
    col()
        .key("avisos")
        .pin(Some(0.0), Some(ALTURA_DA_BARRA + 12.0), Some(0.0), None)
        .gap(8.0)
        .items_center()
        .children(avisos)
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

fn avancar(s: &mut State, tx: &mut Tx) {
    s.impressora.receber(Comando::AvancarLinhas(1));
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
    fn avisa_que_a_gaveta_abriu_e_depois_some() {
        let mut rt = abrir();
        assert!(elemento(&rt, "gaveta").is_none());
        rt.state.impressora.receber(Comando::AbrirGaveta(2));
        esperar(&mut rt, 1.0);
        let texto = |rt: &Janela| elemento(rt, "gaveta-texto").and_then(|e| e.text);
        // Sem o mouse sobre a janela.
        assert_eq!(opacidade(&rt, "gaveta"), 1.0);
        assert_eq!(texto(&rt).as_deref(), Some("Gaveta 2 abriu"));
        rt.state.impressora.receber(Comando::AbrirGaveta(1));
        esperar(&mut rt, 1.0);
        assert_eq!(texto(&rt).as_deref(), Some("Gavetas 1 e 2 abriram"));
        // A 2 abriu antes e sai antes.
        esperar(&mut rt, 2.5);
        assert_eq!(texto(&rt).as_deref(), Some("Gaveta 1 abriu"));
        esperar(&mut rt, 2.0);
        assert!(elemento(&rt, "gaveta").is_none());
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
        let texto = |chave| elemento(&rt, chave).and_then(|e| e.text);
        assert_eq!(texto("bip-texto").as_deref(), Some("Aviso sonoro"));
        assert_eq!(texto("gaveta-texto").as_deref(), Some("Gaveta 1 abriu"));
        assert_eq!(opacidade(&rt, "bip"), 1.0);
        esperar(&mut rt, 4.0);
        assert!(elemento(&rt, "bip").is_none());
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
