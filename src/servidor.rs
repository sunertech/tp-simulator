//! Recebe as impressões pela rede.

use std::io::{self, Read};
use std::net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Um programa que trava com a conexão aberta não pode prender a impressora para sempre.
const ESPERA_MAXIMA: Duration = Duration::from_secs(60);

pub enum Evento {
    Dados(Vec<u8>),
    /// A conexão terminou, por bem ou por mal.
    Fim,
}

/// A porta aberta. Ao ser descartado, fecha a porta e a conexão em andamento.
pub struct Servidor {
    endereco: SocketAddr,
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
    /// Abre a porta e atende uma conexão por vez, em outra thread.
    pub fn abrir(
        endereco: &str,
        mut avisar: impl FnMut(Evento) + Send + 'static,
    ) -> io::Result<Self> {
        let porta = TcpListener::bind(endereco)?;
        let endereco = porta.local_addr()?;
        let situacao = Arc::new(Mutex::new(Situacao::default()));
        let da_thread = situacao.clone();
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
                    if let Err(erro) = conexao.and_then(|c| atender(c, &mut avisar)) {
                        eprintln!("conexão interrompida: {erro}");
                    }
                    trancar(&da_thread).conexao = None;
                    avisar(Evento::Fim);
                }
            })?;
        Ok(Servidor {
            endereco,
            situacao,
            thread: Some(thread),
        })
    }

    pub fn endereco(&self) -> SocketAddr {
        self.endereco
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
        // A thread está esperando alguém se conectar: esta conexão a acorda.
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

fn atender(mut conexao: TcpStream, avisar: &mut impl FnMut(Evento)) -> io::Result<()> {
    conexao.set_read_timeout(Some(ESPERA_MAXIMA))?;
    let mut bytes = vec![0; 64 * 1024];
    loop {
        match conexao.read(&mut bytes)? {
            0 => return Ok(()),
            n => avisar(Evento::Dados(bytes[..n].to_vec())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::mpsc;

    #[test]
    fn entrega_os_bytes_de_uma_conexao_por_vez() {
        let (envio, eventos) = mpsc::channel();
        let servidor = Servidor::abrir("127.0.0.1:0", move |e| drop(envio.send(e))).unwrap();
        let endereco = servidor.endereco();

        let mut primeira = TcpStream::connect(endereco).unwrap();
        primeira.write_all(b"primeiro").unwrap();
        let mut segunda = TcpStream::connect(endereco).unwrap();
        segunda.write_all(b"segundo").unwrap();
        drop(segunda);
        drop(primeira);

        let mut cupons = vec![Vec::new()];
        while cupons.len() < 3 {
            match eventos.recv_timeout(Duration::from_secs(5)).unwrap() {
                Evento::Dados(d) => cupons.last_mut().unwrap().extend(d),
                Evento::Fim => cupons.push(Vec::new()),
            }
        }
        assert_eq!(cupons[..2], [b"primeiro".to_vec(), b"segundo".to_vec()]);
    }

    #[test]
    fn avisa_que_a_porta_esta_ocupada() {
        let servidor = Servidor::abrir("127.0.0.1:0", |_| {}).unwrap();
        let erro = Servidor::abrir(&servidor.endereco().to_string(), |_| {}).err();
        assert_eq!(erro.unwrap().kind(), io::ErrorKind::AddrInUse);
    }

    #[test]
    fn desligar_recusa_conexoes_e_religar_volta_a_aceitar() {
        for endereco in ["127.0.0.1:0", "0.0.0.0:0"] {
            let servidor = Servidor::abrir(endereco, |_| {}).unwrap();
            let porta = servidor.endereco().port();
            let local = SocketAddr::from(([127, 0, 0, 1], porta));
            TcpStream::connect(local).unwrap();
            drop(servidor);

            let erro = TcpStream::connect(local).unwrap_err();
            assert_eq!(erro.kind(), io::ErrorKind::ConnectionRefused);

            let _servidor = Servidor::abrir(&local.to_string(), |_| {}).unwrap();
            TcpStream::connect(local).unwrap();
        }
    }

    #[test]
    fn desligar_derruba_quem_esta_imprimindo() {
        let (envio, eventos) = mpsc::channel();
        let servidor = Servidor::abrir("127.0.0.1:0", move |e| drop(envio.send(e))).unwrap();
        let mut imprimindo = TcpStream::connect(servidor.endereco()).unwrap();
        let _na_fila = TcpStream::connect(servidor.endereco()).unwrap();
        imprimindo.write_all(b"meio cupom").unwrap();
        let espera = Duration::from_secs(5);
        assert!(matches!(eventos.recv_timeout(espera), Ok(Evento::Dados(_))));

        drop(servidor);
        assert!(matches!(eventos.recv_timeout(espera), Ok(Evento::Fim)));
        imprimindo.set_read_timeout(Some(espera)).unwrap();
        assert!(matches!(imprimindo.read(&mut [0]), Ok(0)));
    }
}
