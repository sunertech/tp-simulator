//! Recebe as impressões pela rede.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Um programa que trava com a conexão aberta não pode prender a impressora para sempre.
const ESPERA_MAXIMA: Duration = Duration::from_secs(60);

/// Quem consulta a impressora e não lê a resposta não pode travá-la.
const ESPERA_PARA_RESPONDER: Duration = Duration::from_millis(200);

/// Quem envia mais rápido do que a impressora imprime espera quando isto enche. Na i9 são 128 KB.
const PACOTE: usize = 64 * 1024;
const PACOTES: usize = 2;

pub enum Evento {
    Dados(Vec<u8>),
    /// A conexão terminou, por bem ou por mal.
    Fim,
}

/// A porta aberta. Ao ser descartado, fecha a porta e a conexão em andamento.
pub struct Servidor {
    endereco: SocketAddr,
    eventos: Option<Receiver<Evento>>,
    situacao: Arc<Mutex<Situacao>>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Situacao {
    encerrado: bool,
    /// A conexão em andamento.
    conexao: Option<TcpStream>,
}

impl Servidor {
    /// Abre a porta e atende uma conexão por vez, em outra thread, que avisa quando algo chega.
    pub fn abrir(endereco: &str, avisar: impl Fn() + Send + 'static) -> io::Result<Self> {
        let porta = TcpListener::bind(endereco)?;
        let endereco = porta.local_addr()?;
        let situacao = Arc::new(Mutex::new(Situacao::default()));
        let da_thread = situacao.clone();
        let (envio, eventos) = mpsc::sync_channel(PACOTES);
        // Devolve se ainda há quem receba.
        let entregar = move |evento| {
            let entregue = envio.send(evento).is_ok();
            avisar();
            entregue
        };
        let thread = thread::Builder::new()
            .name("servidor".into())
            .spawn(move || {
                for conexao in porta.incoming() {
                    {
                        let mut situacao = trancar(&da_thread);
                        if situacao.encerrado {
                            return;
                        }
                        situacao.conexao = conexao.as_ref().ok().and_then(|c| c.try_clone().ok());
                    }
                    if let Err(erro) = conexao.and_then(|c| atender(c, &entregar)) {
                        eprintln!("conexão interrompida: {erro}");
                    }
                    trancar(&da_thread).conexao = None;
                    entregar(Evento::Fim);
                }
            })?;
        Ok(Servidor {
            endereco,
            eventos: Some(eventos),
            situacao,
            thread: Some(thread),
        })
    }

    pub fn endereco(&self) -> SocketAddr {
        self.endereco
    }

    /// O que já chegou, se algo chegou.
    pub fn receber(&self) -> Option<Evento> {
        self.eventos.as_ref()?.try_recv().ok()
    }

    /// Envia bytes a quem está imprimindo.
    pub fn responder(&self, bytes: &[u8]) {
        if let Some(mut conexao) = trancar(&self.situacao).conexao.as_ref()
            && conexao.write_all(bytes).is_err()
        {
            conexao.shutdown(Shutdown::Both).ok();
        }
    }
}

impl Drop for Servidor {
    fn drop(&mut self) {
        {
            let mut situacao = trancar(&self.situacao);
            situacao.encerrado = true;
            if let Some(conexao) = &situacao.conexao {
                conexao.shutdown(Shutdown::Both).ok();
            }
        }
        // A thread pode estar esperando espaço para entregar o que recebeu...
        self.eventos = None;
        // ...ou alguém se conectar: esta conexão a acorda.
        let mut eu = self.endereco;
        if eu.ip().is_unspecified() {
            eu.set_ip(match eu {
                SocketAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
                SocketAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
            });
        }
        TcpStream::connect_timeout(&eu, Duration::from_secs(1)).ok();
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

fn trancar(situacao: &Mutex<Situacao>) -> MutexGuard<'_, Situacao> {
    situacao.lock().unwrap_or_else(|e| e.into_inner())
}

fn atender(mut conexao: TcpStream, entregar: &impl Fn(Evento) -> bool) -> io::Result<()> {
    conexao.set_read_timeout(Some(ESPERA_MAXIMA))?;
    conexao.set_write_timeout(Some(ESPERA_PARA_RESPONDER))?;
    let mut bytes = vec![0; PACOTE];
    let mut ultimos = [0; 2];
    loop {
        let n = conexao.read(&mut bytes)?;
        let estados: Vec<u8> = bytes[..n]
            .iter()
            .filter_map(|b| estado(&mut ultimos, *b))
            .collect();
        conexao.write_all(&estados)?;
        if n == 0 || !entregar(Evento::Dados(bytes[..n].to_vec())) {
            return Ok(());
        }
    }
}

/// A resposta a uma consulta de estado (`DLE EOT`), quando chega o último byte dela.
///
/// Como na impressora real, vale na hora em que chega, mesmo com cupons na fila ou no meio de outro
/// comando. É por isso que não passa pelo interpretador.
fn estado(ultimos: &mut [u8; 2], byte: u8) -> Option<u8> {
    let consulta = *ultimos == [0x10, 0x04];
    *ultimos = [ultimos[1], byte];
    match byte {
        // Ligada, e com a gaveta fechada.
        1 if consulta => Some(0x16),
        // Tampa fechada, sem erros e com papel.
        2..=4 if consulta => Some(0x12),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const ESPERA: Duration = Duration::from_secs(5);

    fn esperar(servidor: &Servidor) -> Evento {
        let inicio = Instant::now();
        while inicio.elapsed() < ESPERA {
            if let Some(evento) = servidor.receber() {
                return evento;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("nada chegou");
    }

    #[test]
    fn entrega_os_bytes_de_uma_conexao_por_vez() {
        let servidor = Servidor::abrir("127.0.0.1:0", || {}).unwrap();
        let endereco = servidor.endereco();

        let mut primeira = TcpStream::connect(endereco).unwrap();
        primeira.write_all(b"primeiro").unwrap();
        let mut segunda = TcpStream::connect(endereco).unwrap();
        segunda.write_all(b"segundo").unwrap();
        drop(segunda);
        drop(primeira);

        let mut cupons = vec![Vec::new()];
        while cupons.len() < 3 {
            match esperar(&servidor) {
                Evento::Dados(d) => cupons.last_mut().unwrap().extend(d),
                Evento::Fim => cupons.push(Vec::new()),
            }
        }
        assert_eq!(cupons[..2], [b"primeiro".to_vec(), b"segundo".to_vec()]);
    }

    #[test]
    fn avisa_que_a_porta_esta_ocupada() {
        let servidor = Servidor::abrir("127.0.0.1:0", || {}).unwrap();
        let erro = Servidor::abrir(&servidor.endereco().to_string(), || {}).err();
        assert_eq!(erro.unwrap().kind(), io::ErrorKind::AddrInUse);
    }

    #[test]
    fn desligar_recusa_conexoes_e_religar_volta_a_aceitar() {
        for endereco in ["127.0.0.1:0", "0.0.0.0:0"] {
            let servidor = Servidor::abrir(endereco, || {}).unwrap();
            let porta = servidor.endereco().port();
            let local = SocketAddr::from(([127, 0, 0, 1], porta));
            TcpStream::connect(local).unwrap();
            drop(servidor);

            let erro = TcpStream::connect(local).unwrap_err();
            assert_eq!(erro.kind(), io::ErrorKind::ConnectionRefused);

            let _servidor = Servidor::abrir(&local.to_string(), || {}).unwrap();
            TcpStream::connect(local).unwrap();
        }
    }

    #[test]
    fn desligar_derruba_quem_esta_imprimindo() {
        let servidor = Servidor::abrir("127.0.0.1:0", || {}).unwrap();
        let mut imprimindo = TcpStream::connect(servidor.endereco()).unwrap();
        let _na_fila = TcpStream::connect(servidor.endereco()).unwrap();
        imprimindo.write_all(b"meio cupom").unwrap();
        assert!(matches!(esperar(&servidor), Evento::Dados(_)));

        drop(servidor);
        imprimindo.set_read_timeout(Some(ESPERA)).unwrap();
        assert!(matches!(imprimindo.read(&mut [0]), Ok(0)));
    }

    #[test]
    fn quem_envia_rapido_demais_espera() {
        let servidor = Servidor::abrir("127.0.0.1:0", || {}).unwrap();
        let mut rapido = TcpStream::connect(servidor.endereco()).unwrap();
        rapido
            .set_write_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        // Muito mais do que cabe nas memórias do sistema.
        let erro = rapido.write_all(&vec![0; 64 << 20]).unwrap_err();
        assert!(matches!(
            erro.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        ));

        // Mesmo assim, dá para desligar.
        let inicio = Instant::now();
        drop(servidor);
        assert!(inicio.elapsed() < ESPERA);
    }

    #[test]
    fn responde_o_estado_mesmo_sem_ninguem_imprimindo() {
        let servidor = Servidor::abrir("127.0.0.1:0", || {}).unwrap();
        let mut programa = TcpStream::connect(servidor.endereco()).unwrap();
        programa.set_read_timeout(Some(ESPERA)).unwrap();
        programa.write_all(b"cupom\x10\x04\x01\x10\x04").unwrap();
        programa.write_all(b"\x04\x10\x04\x09\x10\x05\x01").unwrap();
        let mut resposta = [0; 2];
        programa.read_exact(&mut resposta).unwrap();
        assert_eq!(resposta, [0x16, 0x12]);

        // E o que a impressora responde depois.
        servidor.responder(b"_Elgin\0");
        let mut resposta = [0; 7];
        programa.read_exact(&mut resposta).unwrap();
        assert_eq!(&resposta, b"_Elgin\0");
    }
}
