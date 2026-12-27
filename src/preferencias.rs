//! O que o simulador lembra de uma vez para a outra: o modelo escolhido e o lugar da janela.

use std::fs;
use std::io;
use std::path::PathBuf;

use rune::WindowPlacement;

use crate::modelo::{ELGIN_I9, MODELOS, Modelo};

pub struct Preferencias {
    /// Onde elas ficam gravadas. Sem arquivo, como nos testes, nada é gravado.
    arquivo: Option<PathBuf>,
    pub modelo: &'static Modelo,
    pub janela: Option<WindowPlacement>,
}

impl Default for Preferencias {
    /// As de quem abre o simulador pela primeira vez, só na memória.
    fn default() -> Self {
        Preferencias {
            arquivo: None,
            modelo: &ELGIN_I9,
            janela: None,
        }
    }
}

impl Preferencias {
    /// As que foram gravadas neste arquivo. Se ele não existe ou não se entende, as de fábrica.
    pub fn ler(arquivo: PathBuf) -> Self {
        let texto = fs::read_to_string(&arquivo).unwrap_or_default();
        Preferencias {
            arquivo: Some(arquivo),
            ..Preferencias::de_texto(&texto)
        }
    }

    pub fn gravar(&self) -> io::Result<()> {
        let Some(arquivo) = &self.arquivo else {
            return Ok(());
        };
        if let Some(pasta) = arquivo.parent() {
            fs::create_dir_all(pasta)?;
        }
        // Escreve ao lado e troca, para um desligamento no meio não deixar o arquivo pela metade.
        let novo = arquivo.with_extension("txt.novo");
        fs::write(&novo, self.em_texto())?;
        fs::rename(&novo, arquivo)
    }

    /// Guarda o lugar da janela. Devolve se mudou.
    pub fn mover(&mut self, mut lugar: WindowPlacement) -> bool {
        // Minimizada, a posição não diz onde ela estava.
        if lugar.minimized {
            return false;
        }
        // Maximizada, só o Windows informa para onde ela volta. Nos outros, fica o lugar de antes.
        if (lugar.maximized || lugar.full_screen)
            && lugar.restore.is_none()
            && let Some(antes) = self.janela
        {
            (lugar.position, lugar.content_size, lugar.scale) =
                (antes.position, antes.content_size, antes.scale);
        }
        let mudou = self.janela != Some(lugar);
        self.janela = Some(lugar);
        mudou
    }

    fn de_texto(texto: &str) -> Self {
        let mut preferencias = Preferencias::default();
        let mut janela = WindowPlacement::default();
        let (mut lugar, mut escala) = (None, None);
        for (chave, valor) in texto.lines().filter_map(|linha| linha.split_once('=')) {
            match chave.trim() {
                "modelo" => {
                    let modelo = MODELOS.iter().find(|m| m.chave == valor.trim());
                    preferencias.modelo = modelo.copied().unwrap_or(&ELGIN_I9);
                }
                "janela" => lugar = retangulo(valor),
                "escala" => escala = valor.trim().parse().ok().filter(|e: &f64| *e > 0.0),
                "maximizada" => janela.maximized = valor.trim() == "sim",
                "tela-cheia" => janela.full_screen = valor.trim() == "sim",
                "restaurar" => janela.restore = retangulo(valor),
                _ => {}
            }
        }
        if let (Some((posicao, tamanho)), Some(escala)) = (lugar, escala) {
            (janela.position, janela.content_size, janela.scale) = (posicao, tamanho, escala);
            preferencias.janela = Some(janela);
        }
        preferencias
    }

    fn em_texto(&self) -> String {
        let mut texto = format!("modelo={}\n", self.modelo.chave);
        if let Some(janela) = &self.janela {
            let sim = |ligado| if ligado { "sim" } else { "nao" };
            let ((x, y), (largura, altura)) = (janela.position, janela.content_size);
            texto += &format!("janela={x},{y},{largura},{altura}\n");
            texto += &format!("escala={}\n", janela.scale);
            texto += &format!("maximizada={}\n", sim(janela.maximized));
            texto += &format!("tela-cheia={}\n", sim(janela.full_screen));
            if let Some(((x, y), (largura, altura))) = janela.restore {
                texto += &format!("restaurar={x},{y},{largura},{altura}\n");
            }
        }
        texto
    }
}

/// `x,y,largura,altura`, em pixels da tela.
fn retangulo(valor: &str) -> Option<((i32, i32), (u32, u32))> {
    let mut partes = valor.split(',').map(str::trim);
    let mut proxima = || partes.next();
    let (x, y) = (proxima()?.parse().ok()?, proxima()?.parse().ok()?);
    let (largura, altura) = (proxima()?.parse().ok()?, proxima()?.parse().ok()?);
    Some(((x, y), (largura, altura)))
}

/// Na pasta de configurações de cada sistema. Aberto com `--model`, o simulador tem um arquivo só do
/// modelo: com vários abertos, cada um num modelo, um não abre em cima do outro. Aberto por uma IA,
/// também tem o seu: os modelos que ela escolhe não mudam o de quem abre o simulador à mão.
pub fn arquivo_padrao(modelo: Option<&Modelo>, ia: bool) -> Option<PathBuf> {
    let variavel = |nome| std::env::var_os(nome).map(PathBuf::from);
    let pasta = if cfg!(windows) {
        variavel("APPDATA")?.join("TPSimulator")
    } else if cfg!(target_os = "macos") {
        variavel("HOME")?.join("Library/Application Support/TPSimulator")
    } else {
        let configuracoes = variavel("XDG_CONFIG_HOME").filter(|pasta| pasta.is_absolute());
        configuracoes
            .or_else(|| Some(variavel("HOME")?.join(".config")))?
            .join("tpsimulator")
    };
    Some(pasta.join(nome_do_arquivo(modelo, ia)))
}

fn nome_do_arquivo(modelo: Option<&Modelo>, ia: bool) -> String {
    let ia = if ia { "-mcp" } else { "" };
    match modelo {
        Some(modelo) => format!("preferencias{ia}-{}.txt", modelo.chave),
        None => format!("preferencias{ia}.txt"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modelo::BEMATECH_MP4200_TH;

    fn lugar(x: i32, y: i32, largura: u32, altura: u32) -> WindowPlacement {
        WindowPlacement {
            position: (x, y),
            content_size: (largura, altura),
            scale: 2.0,
            ..Default::default()
        }
    }

    #[test]
    fn grava_e_le_o_modelo_e_a_janela() {
        let pasta = std::env::temp_dir().join(format!("tpsimulator-{}", std::process::id()));
        let arquivo = pasta.join("sub/preferencias.txt");
        let mut preferencias = Preferencias::ler(arquivo.clone());
        assert_eq!(preferencias.modelo, &ELGIN_I9);
        assert_eq!(preferencias.janela, None);

        preferencias.modelo = &BEMATECH_MP4200_TH;
        preferencias.mover(lugar(-300, 40, 960, 1520));
        preferencias.gravar().unwrap();
        let lidas = Preferencias::ler(arquivo.clone());
        assert_eq!(lidas.modelo, &BEMATECH_MP4200_TH);
        assert_eq!(lidas.janela, Some(lugar(-300, 40, 960, 1520)));
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn maximizada_lembra_para_onde_volta() {
        let mut preferencias = Preferencias::default();
        assert!(preferencias.mover(lugar(100, 50, 960, 1520)));
        let maximizada = WindowPlacement {
            maximized: true,
            ..lugar(0, 0, 3840, 2160)
        };
        assert!(preferencias.mover(maximizada));
        let janela = preferencias.janela.unwrap();
        assert!(janela.maximized);
        assert_eq!(
            (janela.position, janela.content_size),
            ((100, 50), (960, 1520))
        );
        // Minimizada, nada muda.
        let minimizada = WindowPlacement {
            minimized: true,
            ..lugar(-32000, -32000, 0, 0)
        };
        assert!(!preferencias.mover(minimizada));
        assert_eq!(preferencias.janela, Some(janela));
        // O mesmo lugar não pede para gravar de novo.
        assert!(!preferencias.mover(janela));
    }

    #[test]
    fn com_o_modelo_na_linha_de_comando_o_arquivo_e_so_dele() {
        let bematech = Some(&BEMATECH_MP4200_TH);
        for (modelo, ia, nome) in [
            (None, false, "preferencias.txt"),
            (bematech, false, "preferencias-bematech-mp4200-th.txt"),
            (None, true, "preferencias-mcp.txt"),
            (bematech, true, "preferencias-mcp-bematech-mp4200-th.txt"),
        ] {
            assert_eq!(nome_do_arquivo(modelo, ia), nome);
        }
    }

    #[test]
    fn le_todos_os_modelos() {
        for modelo in MODELOS {
            let preferencias = Preferencias::de_texto(&format!("modelo={}\n", modelo.chave));
            assert_eq!(preferencias.modelo, modelo);
        }
    }

    #[test]
    fn arquivo_estragado_volta_ao_de_fabrica() {
        for texto in [
            "",
            "modelo=outra\njanela=1,2\nescala=2",
            "janela=1,2,3,4\nescala=0",
            "\0\0",
        ] {
            let preferencias = Preferencias::de_texto(texto);
            assert_eq!(preferencias.modelo, &ELGIN_I9, "{texto:?}");
            assert_eq!(preferencias.janela, None, "{texto:?}");
        }
        let com_restaurar = "janela=1,2,3,4\nescala=1.5\nmaximizada=sim\nrestaurar=5,6,7,8\n";
        let janela = Preferencias::de_texto(com_restaurar).janela.unwrap();
        assert_eq!(janela.restore, Some(((5, 6), (7, 8))));
        assert!(janela.maximized && !janela.full_screen);
        assert_eq!(janela.scale, 1.5);
    }
}
