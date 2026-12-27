# TPSimulator

[![CI](https://github.com/sunertech/tp-simulator/actions/workflows/ci.yml/badge.svg)](https://github.com/sunertech/tp-simulator/actions/workflows/ci.yml)

Simulador de impressora térmica de rede: recebe impressões na porta 9100 e mostra o cupom na tela.
Serve para testar um sistema de PDV sem impressora e sem gastar papel.

<p align="center">
  <img src="docs/imagens/elgin-i9.jpg" width="380" alt="Uma impressora térmica Elgin i9 num balcão">
  <img src="docs/imagens/impressao.webp" width="380" alt="O simulador imprime um cupom com QR Code, corta o papel e abre a gaveta. Depois passa para a POS-58 e imprime em papel de 58 mm">
</p>
<p align="center">
  <sub>Uma Elgin i9 e o simulador no lugar dela, em tempo real. Foto de
  <a href="https://commons.wikimedia.org/wiki/File:Impressora_t%C3%A9rmica_Elgin.jpg">Guigag1</a>,
  <a href="https://creativecommons.org/licenses/by-sa/4.0/deed.pt-br">CC BY-SA 4.0</a>, recortada.</sub>
</p>

- **Imprime como a de verdade:** texto com acentos, códigos de barras, QR Code, imagens e logos,
  numa velocidade próxima à do modelo. Os códigos podem ser lidos da tela com o celular.
- **Recebe de qualquer sistema**, direto pela rede ou pelo driver da impressora.
- **Corta, bipa e abre a gaveta** quando o sistema manda. Desligada, recusa a conexão.
- **Deixa uma IA testar por você:** ela imprime, vê o cupom e aperta os botões, [pelo MCP](#usar-com-uma-ia).
- **Um executável só**, para Linux, Windows e macOS.

## Impressoras

O mesmo cupom em cada um dos seis modelos, que se escolhem no menu do topo:

![O mesmo cupom impresso na Elgin i9, na Bematech MP-4200 TH, na Epson TM-T20, na Citizen CMP-20 e nas genéricas POS-58 e POS-80](docs/imagens/modelos.png)

Todas entendem ESC/POS, e a MP-4200 TH também o ESC/Bema, com 50 colunas. O que cada uma aceita está
no [plano](docs/PLANO.md).

## Baixar

Na [última versão](https://github.com/sunertech/tp-simulator/releases/latest) há um zip para Linux,
Windows e macOS. O LEIAME dentro dele explica como abrir o simulador e cadastrá-lo como impressora.

## Rodar o código

Precisa do [Rust](https://rustup.rs). A versão certa é baixada sozinha na primeira vez.

```sh
cargo run
```

Se a porta 9100 estiver ocupada (o Flutter DevTools costuma usá-la), escolha outro endereço:

```sh
cargo run -- --listen 127.0.0.2:9100
```

Para abrir já num modelo, use `--model` com o nome do menu, com ou sem o fabricante, os espaços e os
hífens (`MP4200TH` também serve):

```sh
cargo run -- --listen 0.0.0.0:9101 --model "MP-4200 TH"
```

Aberto assim, ele guarda o lugar da janela num arquivo só desse modelo. Com vários simuladores
abertos, cada um num modelo, um não abre em cima do outro.

Os botões aparecem com o mouse sobre a janela. Ela não tem moldura: arraste a barra do topo para
movê-la.

## Imprimir

### Direto, sem driver

É como a maioria dos sistemas de PDV imprime. Para testar com os cupons de exemplo:

```sh
nc -N 127.0.0.1 9100 < tests/fixtures/texto/cupom.bin
nc -N 127.0.0.1 9100 < tests/fixtures/texto/codigos.bin   # códigos de barras e QR Code
nc -N 127.0.0.1 9100 < tests/fixtures/texto/bematech.bin   # em ESC/Bema, para a Bematech
```

### Pelo driver

Com o driver da i9 instalado, crie uma impressora no CUPS apontando para o endereço do simulador:

```sh
sudo lpadmin -p Simulador -E -v socket://127.0.0.1:9100 -m elgin/i9.ppd
lp -d Simulador arquivo.txt
```

## Usar com uma IA

Com `--mcp`, o simulador conversa com uma IA pelo [MCP](https://modelcontextprotocol.io): ela
imprime, vê o cupom, tira print da janela e aperta os botões. No Claude Code, com o executável de um
dos zips ou o de `cargo build --release`:

```sh
claude mcp add tpsimulator -- /caminho/do/tpsimulator --mcp --listen 127.0.0.1:9100
```

É o programa da IA que abre o simulador. A janela aparece quando ela usa a primeira ferramenta e
fecha com a conversa. As ferramentas e os outros programas estão no
[LEIAME dos zips](pacote/LEIAME.md#usar-com-uma-ia).

## Testar

```sh
cargo test
```

O [CI](.github/workflows/ci.yml) roda os testes no Linux, no Windows e no macOS a cada envio ao
`main`.

## Publicar uma versão

1. Mude a versão em `Cargo.toml`, rode `cargo build` para o `Cargo.lock` acompanhar, e faça o commit.
2. Envie uma etiqueta com a mesma versão:

   ```sh
   git tag v0.2.0
   git push origin main v0.2.0
   ```

O workflow [Publicar](.github/workflows/publicar.yml) testa, compila nos três sistemas e cria a
versão no GitHub com os zips. Para só gerar os zips, sem publicar, rode-o à mão em **Actions >
Publicar > Run workflow**: eles ficam nos artefatos da execução. O conteúdo dos zips está em
[`pacote/`](pacote/).
