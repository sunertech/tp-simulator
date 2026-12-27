# TPSimulator

Simula impressoras térmicas ligadas na rede: Elgin i9, Epson TM-T20, Bematech MP-4200 TH, Citizen
CMP-20 e as genéricas POS-58 e POS-80. Ele recebe impressões na porta 9100, como a impressora real,
e mostra na tela o cupom saindo. Serve para testar um sistema de PDV sem gastar papel.

## Abrir

**Windows.** Abra o `tpsimulator.exe`. Na primeira vez:

- Se aparecer "O Windows protegeu o computador", clique em **Mais informações** e depois em
  **Executar assim mesmo**. O aviso aparece porque o programa não tem assinatura digital.
- O Firewall pergunta se o programa pode usar a rede. Permita nas redes privadas se for imprimir de
  outro computador. Para imprimir só deste computador, não precisa.

**macOS** (13 ou mais novo). Abra o `TPSimulator.app`. Na primeira vez o macOS diz que não pode
verificar o app, porque ele não tem assinatura da Apple. Feche o aviso, abra **Ajustes do Sistema >
Privacidade e Segurança** e, no fim da página, clique em **Abrir Mesmo Assim**. Outro jeito é rodar
no Terminal, na pasta do zip:

    xattr -dr com.apple.quarantine TPSimulator.app

**Linux** (Ubuntu 22.04, Debian 12 ou mais novos). No terminal, na pasta do zip:

    ./tpsimulator

Não precisa de placa de vídeo dedicada: a que vem no processador basta. Sem nenhuma, como numa
máquina virtual, o processador desenha a janela.

## Usar

A janela mostra só o papel. Com o mouse sobre ela aparecem:

- no topo, o modelo da impressora (clique nele para trocar), a porta e o botão de fechar. Arraste o
  topo para mover a janela;
- embaixo, **Avançar** (segure para avançar mais), **Cortar** e **Desligar**.

Desligada, a impressora recusa as conexões, como uma impressora real desligada. Serve para ver como
o seu sistema reage.

Role para cima para ver os cupons anteriores. Eles ficam guardados até fechar o programa.

Ao abrir de novo, a janela volta ao lugar e ao tamanho em que estava, com o mesmo modelo de
impressora. Para voltar ao começo, apague o arquivo `preferencias.txt`, que fica em:

- Windows: `%APPDATA%\TPSimulator`
- macOS: `~/Library/Application Support/TPSimulator`
- Linux: `~/.config/tpsimulator`

## Imprimir direto pela rede

É como a maioria dos sistemas de PDV imprime. No sistema, configure uma impressora de rede (IP) com:

- **endereço:** `127.0.0.1`, se o sistema estiver no mesmo computador do simulador. Se estiver em
  outro, o IP do computador do simulador;
- **porta:** `9100`.

Para testar sem sistema nenhum, envie um dos exemplos da pasta `exemplos`.

No Linux e no macOS:

    nc -w 2 127.0.0.1 9100 < exemplos/cupom.bin

No Windows, no PowerShell, na pasta do zip:

    $dados = [IO.File]::ReadAllBytes("$PWD\exemplos\cupom.bin")
    $conexao = New-Object Net.Sockets.TcpClient('127.0.0.1', 9100)
    $conexao.GetStream().Write($dados, 0, $dados.Length)
    $conexao.Close()

O `codigos.bin` traz códigos de barras e QR Code. Eles podem ser lidos com a câmera do celular,
direto da tela. O `bematech.bin` é um cupom nos comandos ESC/Bema: escolha a Bematech MP-4200 TH no
menu antes de enviá-lo.

## Cadastrar como impressora do computador

Só é preciso para programas que imprimem pelo nome da impressora, e não pelo IP. Há dois jeitos:

- **Sem driver.** Os bytes que o programa envia chegam ao simulador sem mudança. É o certo para
  sistemas de PDV que enviam os comandos da impressora pela fila do sistema.
- **Com o driver da Elgin i9**, baixado do site da Elgin. É o certo para programas comuns, como um
  editor de texto ou o navegador: o driver transforma a página em imagem. O simulador foi testado
  com o driver da Elgin para Linux. Os de outros sistemas não foram testados.

Nos exemplos abaixo, a impressora se chama `Simulador`. Se o simulador estiver em outro computador,
troque `127.0.0.1` pelo IP dele.

### Windows

1. Abra **Configurações > Bluetooth e dispositivos > Impressoras e scanners** e clique em
   **Adicionar dispositivo**. Espere a busca e clique em **Adicionar manualmente**. No Windows 10:
   **Configurações > Dispositivos > Impressoras e scanners > Adicionar impressora ou scanner** e
   **A impressora que eu quero não está na lista**.
2. Escolha **Adicionar uma impressora usando um endereço TCP/IP ou nome de host**.
3. Em **Tipo de dispositivo**, escolha **Dispositivo TCP/IP**. Em **Nome do host ou endereço IP**,
   escreva `127.0.0.1`. Desmarque **Consultar a impressora e selecionar automaticamente o driver a
   ser usado**.
4. Se o Windows pedir mais informações sobre a porta, deixe **Padrão: Generic Network Card**.
5. No driver:
   - sem driver: fabricante **Generic**, impressora **Generic / Text Only**;
   - com o driver da Elgin: **Com Disco...** e a pasta do driver.
6. Dê o nome `Simulador` e conclua. A página de teste do Windows deve aparecer no simulador.

### macOS

Sem driver, no Terminal:

    sudo lpadmin -p Simulador -E -v socket://127.0.0.1:9100 -m raw
    lp -d Simulador exemplos/cupom.bin

O `lpadmin` avisa que filas sem driver vão deixar de funcionar em uma versão futura. Por enquanto
funcionam.

Com um driver da Elgin para macOS: **Ajustes do Sistema > Impressoras e Scanners > Adicionar
Impressora, Scanner ou Fax**, aba **IP**. Endereço `127.0.0.1`, protocolo **HP Jetdirect - Socket**
e, em **Usar**, o driver da Elgin.

### Linux

    # Sem driver:
    sudo lpadmin -p Simulador -E -v socket://127.0.0.1:9100 -m raw
    # Ou, com o driver da Elgin i9 instalado:
    sudo lpadmin -p Simulador -E -v socket://127.0.0.1:9100 -m elgin/i9.ppd

    lp -d Simulador exemplos/cupom.bin

## Porta 9100 ocupada

Se outro programa já usa a porta 9100, a janela avisa. Feche o outro programa ou abra o simulador em
outro endereço, e use esse endereço no lugar de `127.0.0.1:9100`:

- Windows, no Prompt de Comando, na pasta do zip: `tpsimulator.exe --listen 127.0.0.2:9100`
- macOS, no Terminal: `open TPSimulator.app --args --listen 127.0.0.1:9101`
- Linux: `./tpsimulator --listen 127.0.0.2:9100`

Sem `--listen`, o simulador recebe de qualquer computador da rede. Com um endereço `127.x.x.x`, só
deste computador.

## Abrir num modelo

Com `--model`, o simulador já abre no modelo pedido. Vale o nome do menu, com ou sem o fabricante,
os espaços e os hífens: `"MP-4200 TH"`, `MP4200TH` e `i9` servem.

- Windows: `tpsimulator.exe --listen 127.0.0.2:9101 --model "MP-4200 TH"`
- macOS: `open -n TPSimulator.app --args --listen 127.0.0.1:9101 --model "MP-4200 TH"`
- Linux: `./tpsimulator --listen 127.0.0.2:9101 --model "MP-4200 TH"`

Aberto assim, ele guarda o lugar da janela num arquivo só do modelo, ao lado do `preferencias.txt`
(`preferencias-bematech-mp4200-th.txt`, na MP-4200 TH). Com vários simuladores abertos, cada um num
modelo e numa porta, um não abre em cima do outro.

## Usar com uma IA

Uma IA que aceita servidores MCP, como o Claude, pode usar o simulador sozinha: imprimir, ver o
cupom, tirar print da janela e apertar os botões. Serve para ela testar a impressão do seu sistema.
Quem abre o simulador é o programa da IA, com a opção `--mcp`. A janela só aparece quando a IA usa a
primeira ferramenta, e fecha com a conversa.

**Claude Code.** No terminal, com o caminho completo do executável no lugar de `EXECUTAVEL`:

    claude mcp add tpsimulator -- EXECUTAVEL --mcp --listen 127.0.0.1:9100

- Windows: `C:\caminho\tpsimulator.exe`
- macOS: `/caminho/TPSimulator.app/Contents/MacOS/tpsimulator`
- Linux: `/caminho/tpsimulator`

**Claude Desktop e outros programas.** No arquivo de configuração deles (no Claude Desktop,
**Configurações > Desenvolvedor > Editar configuração**):

    {
      "mcpServers": {
        "tpsimulator": {
          "command": "C:\\caminho\\tpsimulator.exe",
          "args": ["--mcp", "--listen", "127.0.0.1:9100"]
        }
      }
    }

No Windows e no macOS, abra o simulador uma vez à mão antes, para passar pelos avisos da primeira
vez.

As ferramentas:

- `imprimir`: um texto, bytes em hexadecimal ou um arquivo, como os da pasta `exemplos`;
- `ver_cupom`: o cupom inteiro, mesmo que não caiba na janela, e os anteriores;
- `tirar_print`: a janela como está na tela. Não funciona com ela minimizada;
- `avancar`, `cortar`, `ligar`, `desligar`, `trocar_modelo` e `fechar_gaveta`;
- `estado`: o modelo, o endereço, as gavetas abertas e quantas vezes a impressora bipou.

O `ver_cupom` e o `tirar_print` também gravam um PNG, se você pedir à IA um arquivo.

O seu sistema imprime no mesmo endereço, e a IA vê o que ele imprimiu. Só um simulador pode usar
cada porta: se já houver um aberto na 9100, feche-o ou use outro endereço no `--listen`. Com
`--listen 127.0.0.1:0`, cada conversa pega uma porta livre, que muda ao desligar e ligar a impressora.
O `--model` também vale. O modelo e o lugar da janela ficam em arquivos só da IA
(`preferencias-mcp.txt`), sem mudar os seus.

## O que ele entende

Os comandos ESC/POS que os sistemas de PDV usam: texto com acentos, negrito, sublinhado, tamanhos e
alinhamento; códigos de barras, QR Code e PDF417; imagens e logos gravados; corte e avanço do papel.
Às consultas de estado ele responde sempre que está pronto e com papel. Quando o sistema abre a
gaveta de dinheiro, ela aparece aberta embaixo da janela, a 1 ou a 2, até você clicar em
**Fechar**. Quando ele toca o aviso sonoro, a janela avisa que a impressora bipou, e o bip também
sai no alto-falante do computador.

Na Bematech MP-4200 TH, também os comandos ESC/Bema, inclusive o texto em UTF-8. Ela liga no
ESC/Bema, como sai de fábrica. Se o seu sistema usa a MP-4200 TH no ESC/POS, ele precisa trocar de
conjunto antes de imprimir, enviando os bytes `1D F9 20 31`. Outro jeito é gravar o ESC/POS, com os
bytes `1D F9 35 31`: ele vale na hora e continua depois de **Desligar**, até fechar o simulador ou
trocar de modelo.

Comandos que ele não conhece são ignorados, sem sair como texto. Eles aparecem no terminal quando o
simulador é aberto por um: `./tpsimulator` no Linux, `TPSimulator.app/Contents/MacOS/tpsimulator`
no macOS.

A POS-58 e a CMP-20 usam papel de 58 mm e não têm guilhotina: o botão **Cortar** vira **Destacar**,
e os comandos de corte não fazem nada. A POS-80 bipa com o comando `ESC B`.

As letras têm o tamanho das da impressora simulada, mas o desenho é outro: as fontes das impressoras
não são públicas.

## Licenças

O TPSimulator é distribuído sob a licença MIT. Ele inclui a fonte Terminus (licença OFL 1.1) e a
tabela de símbolos do PDF417 da biblioteca pdf417 (MIT). Os textos estão na pasta `licencas`.
