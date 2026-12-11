# TPSimulator

Simulador de impressora térmica de rede: recebe impressões na porta 9100 e mostra o cupom na tela.

Hoje imprime o que vem pelo driver da Elgin i9, e tem botões para avançar e cortar o papel e para
desligar a impressora. Texto enviado direto, sem driver, e a Bematech
MP-4200 TH ainda virão: veja o [plano](docs/PLANO.md).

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

Com o driver da i9 instalado, crie uma impressora no CUPS apontando para o endereço do simulador:

```sh
sudo lpadmin -p Simulador -E -v socket://127.0.0.1:9100 -m elgin/i9.ppd
lp -d Simulador arquivo.txt
```

## Testar

```sh
cargo test
```
