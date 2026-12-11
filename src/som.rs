//! O bip da impressora, no alto-falante do computador.

use std::f32::consts::TAU;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use rune::{AudioClip, AudioClipPlayer, AudioOutputSpec, SampleFormat};

use crate::escpos::Bip;

/// Amostras por segundo.
const TAXA: u32 = 48_000;
/// O tom de um buzzer de impressora.
const FREQUENCIA: f32 = 2_700.0;
/// Bem abaixo do máximo (1,0): o bip avisa, não assusta.
const VOLUME: f32 = 0.25;
/// Cada toque sobe e desce em 5 ms, para não estalar.
const RAMPA: Duration = Duration::from_millis(5);
/// Nenhum bip toca mais que isso, mesmo pedindo 63 toques de 25 segundos.
const DURACAO_MAXIMA: Duration = Duration::from_secs(10);

/// Toca os bips um depois do outro, como a impressora faria.
pub struct Som {
    /// Sem ela, não toca nada.
    fila: Option<Sender<Bip>>,
}

impl Som {
    /// Toca numa thread só dela: abrir a saída de áudio pode demorar, e a janela não espera.
    pub fn novo() -> Self {
        let (fila, bips) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("som".to_string())
            .spawn(move || tocar_em_ordem(bips));
        match thread {
            Ok(_) => Som { fila: Some(fila) },
            Err(erro) => {
                eprintln!("O bip vai ficar sem som: {erro}");
                Som::mudo()
            }
        }
    }

    /// Não toca nada. Para os testes.
    pub fn mudo() -> Self {
        Som { fila: None }
    }

    /// Para os testes: o que seria tocado chega no outro lado.
    #[cfg(test)]
    pub fn para_teste() -> (Self, Receiver<Bip>) {
        let (fila, bips) = mpsc::channel();
        (Som { fila: Some(fila) }, bips)
    }

    pub fn tocar(&self, bip: Bip) {
        if let Some(fila) = &self.fila {
            // Se a thread parou, o bip fica sem som.
            let _ = fila.send(bip);
        }
    }
}

/// Termina quando o `Som` deixa de existir.
fn tocar_em_ordem(bips: Receiver<Bip>) {
    let mut avisou = false;
    for bip in bips {
        let amostras = amostras(bip);
        if amostras.is_empty() {
            continue;
        }
        let duracao = Duration::from_secs_f64(amostras.len() as f64 / f64::from(TAXA));
        let tocador = AudioClip::from_pcm_f32(TAXA, 1, amostras)
            .map_err(|erro| erro.to_string())
            .and_then(|clip| {
                AudioClipPlayer::open_with_spec(clip, saida_de_audio())
                    .map_err(|erro| erro.to_string())
            });
        match tocador {
            Ok(tocador) => {
                tocador.play();
                thread::sleep(duracao);
                // O fim ainda pode estar a caminho do alto-falante.
                let limite = Instant::now() + Duration::from_secs(1);
                while tocador.is_playing() && Instant::now() < limite {
                    thread::sleep(Duration::from_millis(10));
                }
            }
            // Sem placa de som, avisa uma vez só.
            Err(erro) if !avisou => {
                eprintln!("Não foi possível tocar o bip: {erro}");
                avisou = true;
            }
            Err(_) => {}
        }
    }
}

/// Com o nome que aparece no controle de volume do sistema.
fn saida_de_audio() -> AudioOutputSpec {
    AudioOutputSpec::new(SampleFormat::F32, TAXA, 1)
        .app_name("TPSimulator")
        .stream_name("Aviso sonoro")
}

/// As amostras do bip, em mono: o tom em cada toque e silêncio entre eles.
pub fn amostras(bip: Bip) -> Vec<f32> {
    let quantas = |tempo: Duration| (tempo.as_secs_f64() * f64::from(TAXA)).round() as usize;
    let (ligado, desligado) = (quantas(bip.ligado), quantas(bip.desligado));
    let maximo = quantas(DURACAO_MAXIMA);
    let mut saida = Vec::new();
    if ligado == 0 {
        return saida;
    }
    for vez in 0..bip.vezes {
        if saida.len() >= maximo {
            break;
        }
        if vez > 0 {
            saida.resize(saida.len() + desligado, 0.0);
        }
        saida.extend(toque(ligado));
    }
    if saida.len() > maximo {
        saida.truncate(maximo);
        // Cortado no meio de um toque, desce do mesmo jeito.
        let rampa = quantas(RAMPA).min(maximo);
        for (i, amostra) in saida[maximo - rampa..].iter_mut().rev().enumerate() {
            *amostra *= i as f32 / rampa as f32;
        }
    }
    saida
}

/// Um toque de `n` amostras.
fn toque(n: usize) -> impl Iterator<Item = f32> {
    let rampa = (RAMPA.as_secs_f32() * TAXA as f32).max(1.0);
    (0..n).map(move |i| {
        let fase = TAU * FREQUENCIA * i as f32 / TAXA as f32;
        // Um pouco da terceira harmônica, como no buzzer, que não é um seno puro.
        let onda = (fase.sin() + 0.2 * (3.0 * fase).sin()) / 1.2;
        let envelope = ((i.min(n - 1 - i) as f32) / rampa).min(1.0);
        VOLUME * envelope * onda
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn em_amostras(ms: usize) -> usize {
        ms * TAXA as usize / 1000
    }

    #[test]
    fn toca_e_cala_no_tempo_pedido() {
        let bip = Bip {
            vezes: 3,
            ligado: ms(200),
            desligado: ms(100),
        };
        let som = amostras(bip);
        // Três toques e dois silêncios: nada sobra no fim.
        assert_eq!(som.len(), em_amostras(3 * 200 + 2 * 100));
        let toque = |n: usize| &som[em_amostras(300 * n)..][..em_amostras(200)];
        let silencio = |n: usize| &som[em_amostras(300 * n + 200)..][..em_amostras(100)];
        for n in 0..3 {
            let pico = toque(n).iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(pico > 0.6 * VOLUME && pico <= VOLUME, "{pico}");
        }
        for n in 0..2 {
            assert!(silencio(n).iter().all(|&a| a == 0.0));
        }
    }

    #[test]
    fn comeca_e_termina_sem_estalo() {
        let som = amostras(Bip::um(ms(50)));
        assert_eq!(som[0], 0.0);
        assert_eq!(*som.last().unwrap(), 0.0);
        // Nos primeiros 5 ms, ainda subindo.
        let inicio = som[..em_amostras(1)]
            .iter()
            .fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(inicio < 0.3 * VOLUME, "{inicio}");
    }

    #[test]
    fn nunca_passa_de_dez_segundos() {
        let bip = Bip {
            vezes: 63,
            ligado: ms(25_500),
            desligado: ms(25_500),
        };
        let som = amostras(bip);
        assert_eq!(som.len(), em_amostras(10_000));
        assert_eq!(*som.last().unwrap(), 0.0);
    }

    #[test]
    fn sem_tempo_ligado_nao_toca() {
        assert!(amostras(Bip::um(Duration::ZERO)).is_empty());
        let so_silencio = Bip {
            vezes: 2,
            ligado: Duration::ZERO,
            desligado: ms(100),
        };
        assert!(amostras(so_silencio).is_empty());
    }

    #[test]
    fn mudo_nao_toca_nada() {
        Som::mudo().tocar(Bip::um(ms(100)));
    }
}
