# TPSimulator

Simulador de impressora térmica de rede: recebe impressões na porta 9100 e mostra o cupom na tela.

Hoje simula a Elgin i9: imprime o que vem pelo driver e o que um sistema de PDV envia direto (texto,
códigos de barras, QR Code, imagens), e tem botões para avançar e cortar o papel e para desligar a
impressora. A Bematech MP-4200 TH ainda virá: veja o [plano](docs/PLANO.md).

## Rodar

Precisa do [Rust](https://rustup.rs). A versão certa é baixada sozinha na primeira vez.

```sh
cargo run
```

Se a porta 9100 estiver ocupada (o Flutter DevTools costuma usá-la), escolha outro endereço:

```sh
cargo run -- --listen 127.0.0.2:9100
```

Os botões aparecem com o mouse sobre a janela. Ela não tem moldura: arraste a barra do topo para
movê-la.

## Imprimir

### Direto, sem driver

É como a maioria dos sistemas de PDV imprime. Para testar com os cupons de exemplo:

```sh
nc -N 127.0.0.1 9100 < tests/fixtures/texto/cupom.bin
nc -N 127.0.0.1 9100 < tests/fixtures/texto/codigos.bin   # códigos de barras e QR Code
```

### Pelo driver

Com o driver da i9 instalado, crie uma impressora no CUPS apontando para o endereço do simulador:

```sh
sudo lpadmin -p Simulador -E -v socket://127.0.0.1:9100 -m elgin/i9.ppd
lp -d Simulador arquivo.txt
```

## Testar

```sh
cargo test
```
