//! Recebe as impressões pela rede.

use std::io::{self, Read};
use std::net::{SocketAddr, TcpListener};
use std::thread;
use std::time::Duration;

/// Um programa que trava com a conexão aberta não pode prender a impressora para sempre.
const ESPERA_MAXIMA: Duration = Duration::from_secs(60);

pub enum Evento {
    Dados(Vec<u8>),
    /// A conexão terminou, por bem ou por mal.
    Fim,
}

/// Abre a porta e atende uma conexão por vez, em outra thread.
pub fn abrir(
    endereco: &str,
    mut avisar: impl FnMut(Evento) + Send + 'static,
) -> io::Result<SocketAddr> {
    let porta = TcpListener::bind(endereco)?;
    let aberta = porta.local_addr()?;
    thread::Builder::new()
        .name("servidor".into())
        .spawn(move || {
            let mut bytes = vec![0; 64 * 1024];
            for conexao in porta.incoming() {
                let resultado = conexao.and_then(|mut conexao| {
                    conexao.set_read_timeout(Some(ESPERA_MAXIMA))?;
                    loop {
                        match conexao.read(&mut bytes)? {
                            0 => return Ok(()),
                            n => avisar(Evento::Dados(bytes[..n].to_vec())),
                        }
                    }
                });
                if let Err(erro) = resultado {
                    eprintln!("conexão interrompida: {erro}");
                }
                avisar(Evento::Fim);
            }
        })?;
    Ok(aberta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;
    use std::sync::mpsc;

    #[test]
    fn entrega_os_bytes_de_uma_conexao_por_vez() {
        let (envio, eventos) = mpsc::channel();
        let endereco = abrir("127.0.0.1:0", move |e| envio.send(e).unwrap()).unwrap();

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
        let endereco = abrir("127.0.0.1:0", |_| {}).unwrap();
        let erro = abrir(&endereco.to_string(), |_| {}).unwrap_err();
        assert_eq!(erro.kind(), io::ErrorKind::AddrInUse);
    }
}
