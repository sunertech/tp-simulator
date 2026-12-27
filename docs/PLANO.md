# Plano do TPSimulator

Simulador de impressora térmica de rede. Um programa imprime na porta 9100 como se fosse uma
impressora real, e a janela mostra o cupom saindo. Feito em Rust com
[rune](https://github.com/anomalyco/rune).

Situação: as oito etapas estão prontas.

## A janela

Mockup: <https://claude.ai/artifact/FCj7iQn2WGKGqpZjVtEtd6>

```text
 em repouso                    com o mouse sobre a janela
┌──────────────────────┐      ┌──────────────────────┐
│  ┌────────────────┐  │      │ Elgin i9 ▾  ● 9100  ✕│  menu de modelo, estado, fechar
│  │ cupom anterior │  │      │  ┌────────────────┐  │
│  └──────┐ ┌───────┘  │      │  │ cupom anterior │  │
│  ┌──────┘ └───────┐  │      │  └──────┐ ┌───────┘  │  corte parcial: um ponto preso
│  │ cupom atual    │  │      │  ┌──────┘ └───────┐  │
│  │                │  │      │ [Avançar Cortar Desligar]
└──┴────────────────┴──┘      └──┴────────────────┴──┘  o papel sai pela borda de baixo
```

- **Janela sem moldura.** A barra do topo aparece com o mouse e serve para mover e fechar. As bordas
  redimensionam.
- **Rolagem.** O cupom mais novo fica embaixo e a janela o acompanha. Se você rolar para cima para
  ver o histórico, ela para de acompanhar até você voltar ao fim.
- **Avançar.** Um clique avança uma linha; segurar avança várias, como o botão da i9.
- **Velocidade.** O papel sai aos poucos, na velocidade do modelo (150 mm/s na i9), e a janela o
  acompanha.
- **Cortar.** Separa o cupom atual e começa outro. Nas impressoras sem guilhotina, a POS-58 e a
  CMP-20, o botão se chama "Destacar" e separa o cupom de vez, sem o ponto que o corte parcial deixa.
- **Desligar.** Fecha a porta 9100: quem tentar imprimir recebe conexão recusada. O papel impresso
  continua na tela. O botão vira "Ligar".
- **Menu de modelo.** Elgin i9, Bematech MP-4200 TH, Epson TM-T20, Citizen CMP-20, Genérico POS-58
  ou Genérico POS-80. Trocar é como desligar uma impressora e ligar a outra: o que faltava imprimir
  se perde e o papel impresso continua na tela. Se o papel da outra tem outra largura, ela começa um
  rolo novo, separado do anterior.
- **Porta ocupada.** Aparece sem o mouse, porque sem ele nada imprimiria e não haveria explicação.
- **Gaveta.** Quando o programa abre a gaveta 1 ou a 2, ela aparece aberta embaixo da janela, com
  as notas e as moedas, também sem o mouse, e o papel sobe para ela caber. Fica aberta até alguém
  clicar em Fechar, como uma gaveta de verdade, e os botões da impressora ficam acima dela. As duas
  abertas ficam lado a lado.
- **Bip.** Quando o programa toca o aviso sonoro, a janela avisa por 4 segundos, também sem o mouse.
  É a única forma de ver que o comando chegou. O bip também toca no alto-falante, com as vezes e os
  tempos pedidos, até 10 segundos. Não há botão para silenciar: o bip é curto, e o volume do sistema
  já controla o TPSimulator.
- **Ao abrir de novo**, a janela volta ao lugar e ao tamanho em que estava, maximizada ou não, com o
  mesmo modelo. Fica gravado em `preferencias.txt`, na pasta de configurações do sistema
  (`~/.config/tpsimulator` no Linux, `%APPDATA%\TPSimulator` no Windows e
  `~/Library/Application Support/TPSimulator` no macOS). O papel impresso não é guardado.
- **Aberto com `--model`**, o simulador começa no modelo pedido, achado pelo nome sem diferença de
  maiúsculas, acentos, espaços e hífens (`MP4200TH` é a MP-4200 TH). A janela fica gravada num
  `preferencias-<modelo>.txt`, só dele: com vários abertos, cada um num modelo, um não abre em cima
  do outro, e o `preferencias.txt` de quem abre sem `--model` não muda.

## Como funciona por dentro

```text
programa ──TCP 9100──▶ servidor ──bytes──▶ interpretador ──comandos──▶ impressora ──▶ papel ──▶ janela
                       (thread)            ESC/POS e                                  (pontos)  (rune)
                                           ESC/Bema
```

| Módulo | Responsabilidade |
|---|---|
| `src/modelo.rs` | Dados de cada impressora: velocidade, distância até a guilhotina e, para cada conjunto de comandos, a largura de impressão, as fontes e os códigos de página. Trocar de modelo é trocar estes dados. |
| `src/servidor.rs` | Abre e fecha a porta, atende uma conexão por vez, guarda os bytes até a impressora precisar deles. |
| `src/escpos.rs` | Transforma bytes em comandos. Não conhece janela nem rede. Sabe qual conjunto de comandos está em uso e traduz o ESC/POS. |
| `src/escbema.rs` | Traduz o ESC/Bema, da Bematech. |
| `src/impressora.rs` | Executa os comandos: guarda a configuração (fonte, alinhamento...), monta cada linha e a imprime no papel. |
| `src/fonte.rs` | O desenho das letras, lido de [`fontes/`](../fontes/LEIAME.md). |
| `src/pagina.rs` | Códigos de página: que letra cada byte significa. |
| `src/barras.rs` | Códigos de barras. |
| `src/codigos.rs` | QR Code e PDF417. |
| `src/imagem.rs` | Imagens que saem no meio da linha e logos gravados. |
| `src/papel.rs` | Guarda o papel em pontos (1 bit cada), separado em cupons pelos cortes. Cada trecho guarda a largura do papel em que saiu, 80 ou 58 mm, e cada conjunto de comandos imprime centralizado nela. |
| `src/view.rs` | Desenha o papel e a rolagem. |
| `src/controles.rs` | O que aparece com o mouse: barra do topo, botões e menu. E o aviso de porta ocupada. |
| `src/mcp.rs` | A conversa com uma IA, em JSON-RPC pela entrada e pela saída padrão. Não conhece a impressora. |
| `src/ferramentas.rs` | O que a IA pode fazer: imprimir, ver o cupom, tirar print e apertar os botões. |
| `src/preferencias.rs` | Lembra o modelo e o lugar da janela de uma vez para a outra. |
| `src/main.rs` | Junta tudo: liga, desliga e, a cada quadro, leva os bytes do servidor até o papel. |

Decisões:

- **Os bytes chegam em pedaços.** Um comando pode vir dividido entre dois pacotes, então o
  interpretador guarda o que falta. Se a conexão cair no meio de um comando, ele é descartado, para
  não engolir o início do próximo cupom.
- **A configuração sobrevive entre conexões.** O driver da i9 não envia `ESC @` (reiniciar) no
  começo do trabalho. Negrito deixado ligado por um programa afeta o cupom seguinte, como na
  impressora real.
- **O papel sai na velocidade da impressora.** A cada quadro, ele anda o que andaria desde o quadro
  anterior. Enquanto isso, os bytes esperam no servidor, que guarda até 128 KB, como a i9; quem envia
  mais que isso espera também. Desligar no meio descarta o que faltava imprimir.
- **Conexão parada há 60 segundos é encerrada**, para um programa travado não prender a impressora.
- **Comando desconhecido vai para o log** em hexadecimal, sem travar a impressão.
- **Histórico em memória**, enquanto o programa estiver aberto. 1 metro de papel ocupa cerca de
  0,6 MB, e só o trecho visível vira imagem. Depois de uns 300 m, o mais antigo se perde, para um
  programa com defeito não ocupar toda a memória.
- **Servidor com a biblioteca padrão**, sem tokio: é uma porta e uma conexão por vez.

## Uso por uma IA

Com `--mcp`, o programa da IA abre o simulador e conversa com ele pelo
[MCP](https://modelcontextprotocol.io), uma mensagem JSON por linha. As ferramentas estão no
[LEIAME dos zips](../pacote/LEIAME.md#usar-com-uma-ia).

- **No próprio executável.** O rune tem um inspetor com MCP, mas só nas compilações de debug, e ele
  só conhece cliques e elementos. O `--mcp` vai nos zips e fala de cupons e gavetas.
- **As duas formas do protocolo.** Até a versão 2025-11-25, a conversa começa com `initialize`. Na
  2026-07-28, cada pedido traz a versão. Há programas nas duas.
- **Sem biblioteca de MCP.** As de Rust pedem tokio, e daqui só se usam três ou quatro mensagens.
- **A janela abre na primeira ferramenta.** Os programas de IA abrem todos os servidores ao começar,
  mesmo sem usá-los.
- **O cupom é desenhado do papel, não da tela.** Sai inteiro, com um ponto por pixel, mesmo com a
  janela minimizada. Um comprido vem em partes de até 1.500 pontos, cortadas entre as linhas de
  texto: maior que isso, a IA o recebe encolhido e não lê as letras. O print da janela depende de ela
  estar sendo desenhada.
- **O que a IA imprime espera a vez**, como mais uma conexão, para não sair no meio do cupom de um
  programa. Não passa pela rede para a IA saber quando o papel parou e receber as respostas.
- **Na saída padrão só vai a conversa.** Os avisos e o log vão para a saída de erro.

## O que a Elgin i9 precisa entender

Especificações do [manual da i9 Full](https://www.dicomp.com.br/downloads/materiais_apoio/datasheet/33953-2.pdf):

| Item | Valor |
|---|---|
| Resolução | 203 dpi (8 pontos/mm) |
| Largura de impressão | 72 mm = 576 pontos, em papel de 80 mm |
| Fontes | 12×24 (48 colunas), 9×17 (64 colunas), 9×24 |
| Corte | guilhotina, parcial |
| Códigos de página | PC437, Katakana, PC850, PC860, PC863, PC865, WPC1252, PC852, PC858, KU42, TIS11, TIS18, PC720 |
| Código de barras | UPC-A, UPC-E, EAN-8, EAN-13, Code 39, ITF, Code 128, Code 93, PDF417, QR Code |

O manual diz "14 páginas de códigos" e lista 13.

### Comandos que o driver do Linux envia

Obtidos rodando o driver instalado nesta máquina (`elgin/i9.ppd` 1.2.5, filtro `rastertohprt`). Ele
transforma tudo em imagem, então este conjunto pequeno já basta para imprimir pelo CUPS:

| Comando | Bytes | Função |
|---|---|---|
| `GS v 0`, modo 0 | `1D 76 30 00` | Faixa de imagem |
| `GS v 0`, modo 32 | `1D 76 30 20` | Faixa comprimida (PackBits). Fora do padrão Epson. |
| `GS V 66 0` | `1D 56 42 00` | Avança até a guilhotina e corta |
| `ESC p` | `1B 70` | Abre a gaveta; também aciona o bip externo |
| `ESC ( A` | `1B 28 41` | Bip interno |
| `GS ( L` | `1D 28 4C` | Imprime o logo gravado na impressora |
| `ESC a` | `1B 61` | Alinhamento (em volta do logo) |

No modo comprimido o driver perde os últimos pontos de algumas linhas. O erro é dele, e o simulador
deve mostrá-lo.

Amostras reais, para os testes, em `tests/fixtures/elgin-i9/`. Para gerar outra:

```sh
/usr/sbin/cupsfilter -p /usr/share/cups/model/elgin/i9.ppd -m printer/foo -e arquivo.txt > saida.bin
```

### Comandos que os programas enviam direto

Sistemas de PDV costumam pular o driver e enviar texto. O manual da i9 não traz os comandos; estes
seguem o padrão ESC/POS da Epson:

| Comando | Função |
|---|---|
| `ESC t` | Código de página: PC437 (padrão), PC850, PC860, PC863, PC865, WPC1252, PC852, PC858 |
| `ESC M`, `ESC !` | Fonte |
| `ESC E`, `ESC G`, `ESC -`, `GS B` | Negrito, sublinhado, branco no preto |
| `GS !`, `ESC !` | Tamanho, de 1 a 8 vezes |
| `ESC a`, `GS L`, `GS W` | Alinhamento, margem e largura da área. Só valem no começo da linha. |
| `HT`, `ESC D`, `ESC $`, `ESC \` | Tabulação e posição na linha |
| `LF`, `ESC d`, `ESC J`, `ESC 2`, `ESC 3`, `ESC SP` | Avanço do papel, espaço entre linhas e entre letras |
| `GS V`, `ESC i`, `ESC m` | Corte |
| `ESC p`, `DLE DC4` | Abre a gaveta 1 (pino 2) ou a 2 (pino 5) |
| `ESC ( A` | Bip, no formato da Elgin e da Bematech (`05 00 61 64`) |
| `GS k`, `GS h`, `GS w`, `GS H`, `GS f` | Código de barras: UPC-A, UPC-E, EAN-13, EAN-8, Code 39, ITF, Codabar, Code 93 e Code 128 |
| `GS ( k` | QR Code e PDF417 |
| `ESC *`, `GS ( L`, `GS 8 L` | Imagem |
| `GS ( L`, `FS q`, `FS p`, `GS *`, `GS /` | Grava e imprime logo |
| `DLE EOT`, `GS r`, `GS a`, `ESC v`, `GS I` | Consulta de estado e de modelo |
| `ESC @` | Volta à configuração inicial |

Uma linha só aparece no papel quando termina: um programa que não envia o `LF` final não vê a última
linha, como na impressora real.

A impressora responde sempre que está ligada e com papel. Ao `DLE EOT` ela responde na hora, mesmo
imprimindo; às outras consultas, quando chega a vez delas.

Um código que não cabe na largura do papel, ou com dados inválidos, não sai, e o log diz o motivo.

Os demais comandos são ignorados, sem que os dados deles saiam como texto. Os mais prováveis de
fazer falta: modo página (`ESC L`), texto girado (`ESC V`), acentos por país (`ESC R`) e os códigos
GS1 e Aztec.

## O que a Bematech MP-4200 TH precisa entender

Do manual do programador da MP-4200 TH, revisão 1.0 de 2010. O manual não fica no repositório, por
causa dos direitos autorais.

A MP-4200 TH entende dois conjuntos de comandos: o ESC/Bema, próprio da Bematech e de fábrica, e o
ESC/POS. Cada um tem largura, fontes e códigos de página próprios:

| Item | ESC/Bema | ESC/POS |
|---|---|---|
| Largura de impressão | 76 mm = 608 pontos | 73,6 mm = 588 pontos |
| Fontes | 12×24 (50 colunas) e condensada de 9 pontos (67) | C 14×24 (42 colunas) e D 10,5×24 (56) |
| Códigos de página (`ESC t`) | 2 PC850 (padrão), 3 PC437, 4 PC860, 5 PC858, 6 PC866, 8 UTF-8 | 0 PC437, 2 PC850 (padrão), 3 PC860, 17 PC866, 19 PC858 |
| Código de barras | 162 pontos de altura, legenda em cima | 192 pontos, sem legenda |
| Unidade de `ESC J`, `ESC 3` e `GS V 66` | ponto (e o `ESC J n` avança n − 48) | meio ponto |

O papel é de 80 mm, como na i9, e cada conjunto imprime centralizado nele.

No ESC/Bema, a largura de impressão é gravada na impressora (`GS F9 '!'`): 72 ou 76 mm no papel de
80 mm. O manual não diz qual vem de fábrica, e a tabela de colunas dele é a de 72 mm, com 48. O
simulador usa 76 mm, com 50 colunas, porque é assim que uma MP-4200 TH real imprime: 50 letras na
fonte normal cabem sem quebrar.

### Trocar de conjunto

Os comandos `GS F9` valem nos dois conjuntos:

| Comando | Bytes | Função |
|---|---|---|
| `GS F9 '5' n` | `1D F9 35 n` | Grava o conjunto e passa a usá-lo: 0 é ESC/Bema, 1 é ESC/POS. |
| `GS F9 SP n` | `1D F9 20 n` | Troca até desligar. |
| `GS F9 1F 31` | `1D F9 1F 31` | Volta ao conjunto anterior. |
| `GS F9 C 0` | `1D F9 43 00` | Responde qual está em uso: `00` ESC/Bema, `01` ESC/POS. |
| `GS F8 1` | `1D F8 31` | Estado em 5 bytes. O quarto também diz o conjunto. |

Desligar no botão volta ao conjunto gravado. O manual não diz se o `GS F9 '5'` troca na hora ou só
ao ligar de novo; o simulador troca na hora, porque há programas que contam com isso.

### Comandos que o driver do Linux envia

Obtidos rodando o driver instalado nesta máquina (`/opt/bematech`, `MP4200_80mm.ppd` 1.4, filtro
`rastertobema`). Como o da i9, ele transforma tudo em imagem, mas no ESC/POS:

| Comando | Bytes | Função |
|---|---|---|
| `GS F9 SP 1` | `1D F9 20 31` | Passa para o ESC/POS até desligar |
| `ESC $` | `1B 24` | Posição na linha, em pontos |
| `ESC * 33` | `1B 2A 21` | Faixa de imagem de 24 pontos |
| `ESC J` | `1B 4A` | Avança em meios pontos: 48 por faixa |
| `GS V 66` | `1D 56 42` | Avança até a guilhotina e corta |
| `ESC p` | `1B 70` | Abre as duas gavetas |

Amostras reais em `tests/fixtures/bematech-mp4200/`. Pelo `cupsfilter`, o caminho do PDF
(`bemafilters.sh`) não gera nada; o do raster funciona. Para gerar outra:

```sh
zcat /opt/bematech/ppds/MP4200_80mm.ppd.gz | grep -v bemafilters.sh > mp4200-raster.ppd
/usr/sbin/cupsfilter -p mp4200-raster.ppd -m printer/foo -e arquivo.txt > saida.bin
```

### Comandos do ESC/Bema

| Comando | Função |
|---|---|
| `ESC t`, `ESC R` | Código de página. O `ESC t 8` liga o UTF-8. |
| `SI`, `ESC SI`, `DC2`, `ESC H`, `ESC P` | Liga e desliga a condensada |
| `ESC E`, `ESC F`, `ESC 4`, `ESC 5`, `ESC -`, `ESC S`, `ESC T`, `ESC !` | Negrito, itálico, sublinhado, sobrescrito e subscrito |
| `ESC W`, `ESC d` | Largura e altura dupla |
| `SO`, `ESC SO`, `DC4`, `ESC V` | Largura e altura dupla só até o fim da linha |
| `ESC a`, `ESC l`, `ESC Q`, `HT`, `ESC D`, `ESC $`, `ESC f 0` | Alinhamento, margens em letras, tabulação e posição na linha |
| `LF`, `ESC J`, `ESC A`, `ESC f 1`, `ESC 2`, `ESC 3` | Avanço do papel e espaço entre linhas |
| `CR`, `ESC z` | Com `ESC z 1`, o `CR` também avança uma linha |
| `CAN`, `STX` | Apaga a linha que ainda não saiu |
| `ESC i`, `ESC w`, `ESC m` | Corte |
| `ESC v`, `ESC 80h` | Abre a gaveta 1 ou a 2 |
| `ESC ( A`, `BEL` | Bip |
| `GS k`, `GS h`, `GS w`, `GS H`, `GS f` | Código de barras: os do ESC/POS e mais ISBN, MSI e Plessey. Também QR Code e PDF417. |
| `ESC K`, `ESC *`, `GS v 0`, `FS q`, `FS p`, `GS *`, `GS /` | Imagem e logo gravado |
| `ENQ`, `GS F8`, `GS F9 '` | Consulta de estado e de informações da impressora |
| `ESC @` | Volta à configuração inicial, sem mudar de conjunto |

No ESC/POS, a MP-4200 TH segue o padrão da Epson, com as fontes, as páginas e a unidade de meio
ponto da tabela acima. O `ESC R` escolhe o código de página, e não acentos por país.

## O que a Epson TM-T20 precisa entender

Do [manual do usuário](https://archive.org/download/manualsonline-id-c255c00c-3620-4396-b069-c4b511d7c3f5/c255c00c-3620-4396-b069-c4b511d7c3f5.pdf)
e da [folha de especificações](https://www.barcodesinc.com/media/pdf/Epson/t20.pdf) da TM-T20. O
guia técnico dela, no site da Epson, não foi lido: o site recusa downloads automáticos. O que falta
nos dois vem do [guia técnico da TM-T20IV](https://files.support.epson.com/pdf/pos/bulk/tm-t20iv_trg_en_rev_d.pdf),
da mesma família.

Ela segue o ESC/POS da Epson, que a i9 imita, então entende os mesmos comandos. Muda isto:

| Item | Valor |
|---|---|
| Largura de impressão | 72 mm = 576 pontos, em papel de 80 mm, como na i9 |
| Fontes | A 12×24 (48 colunas) e B 9×17 (64), como na i9 |
| Códigos de página (`ESC t`) | 0 PC437 (padrão), 2 PC850, 3 PC860, 4 PC863, 5 PC865, 16 WPC1252, 17 PC866, 18 PC852, 19 PC858 |
| Unidade de `ESC J`, `ESC 3` e `GS V 66` | meio ponto (1/406 de polegada) |
| Altura da linha | 3,75 mm |
| Velocidade máxima | 150 mm/s |
| Cabeça até a guilhotina | 10,5 mm (o da TM-T20IV) |
| `GS I 66` e `GS I 67` | `EPSON` e `TM-T20` |

O meio ponto vem dos exemplos da Epson para a TM-T20 e do guia da TM-T20IV, que contam o avanço em
1/406 de polegada.

A TM-T20 não tem bip. Ele é um acessório, ligado no lugar da gaveta. O simulador bipa com o
`ESC ( A`, como se ela o tivesse, e ignora o `BEL`, como na i9.

## As genéricas e a Citizen CMP-20

São as impressoras do perfil `generic` do escpos_buffer. Os manuais estão em
`packages/escpos_buffer/docs`, no app:

- **Citizen CMP-20:** manual técnico, revisão 1.00 de 2014.
- **POS-58:** manual do usuário da Dehan POS-58A (PD02-058).
- **POS-80:** manual de comandos da família POS-80XX, a mesma da Elgin i8.

Todas entendem só ESC/POS.

| Item | CMP-20 | POS-58 | POS-80 |
|---|---|---|---|
| Papel e impressão | 58 mm, 48 mm = 384 pontos | 58 mm, 48 mm = 384 pontos | 80 mm, 72 mm = 576 pontos |
| Fontes (colunas) | A 12×24 (32), B 9×17 (42) | A 12×24 (32), 8×16 (48) | A 12×24 (48), B 9×17 (64) |
| Códigos de página (`ESC t`) | 0 PC437, 2 PC850, 3 PC860, 4 PC863, 5 PC865, 6 WPC1252, 7 PC866, 8 PC852, 9 PC858 | 0 PC437, 1 PC850, 2 PC852, 4 PC860, 6 PC863, 7 PC858 | os da Epson: 0, 2, 3, 4, 5, 16 WPC1252, 17, 18, 19 |
| Altura da linha | 1/6 de polegada | 30 pontos | 1/6 de polegada |
| Velocidade (máxima) | 40 mm/s (80) | 45 mm/s (90) | 150 mm/s (não informada) |
| Guilhotina | não: destaca-se | não: destaca-se | sim, só o corte parcial |
| Gaveta | não | sim | sim |
| Bip | não | não | `ESC B n t` e `ESC C m t n` |
| Código de barras | 162 pontos | 50 pontos | 162 pontos |

Na POS-58 e na CMP-20, os comandos de corte (`GS V`, `ESC i`, `ESC m`) não fazem nada. Na CMP-20, os
da gaveta também não, e nas três o `ESC ( A` não bipa.

O `ESC B n t` da POS-80 toca n vezes, cada uma por t × 50 ms, com a mesma pausa entre elas. O
`ESC C m t n` faz o mesmo, m vezes, quando n é 1 ou 3; com outro n só pisca a luz.

## Etapas

Cada uma termina com algo que dá para usar.

1. **Imprimir pelo driver (pronta).** Servidor, imagem (normal e comprimida), corte e a janela com rolagem.
   *Pronto quando:* um cupom enviado pelo CUPS aparece inteiro, e a amostra padrão gera exatamente
   os pontos que o driver enviou.
2. **Botões e menu (pronta).** Avançar, Cortar, Desligar, menu de modelo, aviso de porta ocupada.
   *Pronto quando:* com a impressora desligada a conexão é recusada, e ao religar volta a imprimir.
3. **Texto (pronta).** Fontes 12×24 e 9×17, acentos, negrito, sublinhado, tamanhos, alinhamento.
   *Pronto quando:* um cupom de 48 colunas com acentos sai alinhado.
4. **O resto do ESC/POS (pronta).** Códigos de barras, QR Code, imagem `ESC *`, logo gravado, consulta de
   estado.
   *Pronto quando:* um QR Code impresso é lido pela câmera do celular.
5. **Bematech MP-4200 TH (pronta).** Novo conjunto de dados em `modelo.rs` e os comandos próprios
   dela: o ESC/Bema e a troca entre ele e o ESC/POS.
   *Pronto quando:* a amostra do driver gera exatamente os pontos que ele enviou, e um cupom em
   ESC/Bema com acentos em UTF-8 sai alinhado.
6. **Epson TM-T20 (pronta).** Novo conjunto de dados em `modelo.rs`, no ESC/POS.
   *Pronto quando:* o cupom de 48 colunas sai igual ao da i9, e o papel anda em meios pontos.
7. **Genéricas e Citizen CMP-20 (pronta).** Papel de 58 mm, impressora sem guilhotina e o bip das
   genéricas.
   *Pronto quando:* um cupom de 32 colunas sai inteiro no papel de 58 mm, e o botão o destaca.

8. **Uso por uma IA (pronta).** O `--mcp`, com as ferramentas para imprimir, ver o cupom e apertar os
   botões.
   *Pronto quando:* o executável do zip, aberto por um cliente MCP, imprime um cupom e o devolve
   inteiro como imagem.

## Pontos em aberto

- **Porta 9100 ocupada.** Nesta máquina o Flutter DevTools usa `127.0.0.1:9100`, o que impede abrir
  a porta em todos os endereços. Com ele aberto, use `--listen 127.0.0.2:9100`, que só recebe desta
  máquina. O padrão é `0.0.0.0:9100`, que aceita celular e outros computadores da rede.
- **Distância entre a cabeça e a guilhotina.** Não consta no manual. Importa para o comando que
  corta sem avançar antes (`GS V 0`), que na impressora real corta por cima das últimas linhas.
  O simulador usa 12 mm, uma estimativa. Precisa ser medida em uma i9. O manual da MP-4200 TH
  também não informa, e ela usa os mesmos 12 mm. Na TM-T20, são os 10,5 mm do guia da TM-T20IV.
- **Velocidade.** O manual só diz a máxima: 300 mm/s. O simulador usa a metade, uma estimativa. Na
  MP-4200 TH, a máxima é 250 mm/s, e o simulador usa 125 mm/s. Na TM-T20, 150 mm/s e 75 mm/s.
- **Altura da linha.** Também não consta no manual. Um clique em Avançar anda 3,75 mm, o mais comum
  nas impressoras ESC/POS. Na MP-4200 TH anda 1/6 de polegada, a linha padrão do manual.
- **Fonte dos caracteres.** As originais das impressoras não são públicas, então o desenho das
  letras difere do real. A terceira fonte da i9 (9×24) sai como a 9×17, e a condensada do ESC/Bema,
  cuja altura o manual não informa, também.
- **Códigos de página.** Os números do `ESC t` são os da Epson: o manual da i9 lista as páginas na
  mesma ordem, mas sem números, e não diz qual é a padrão. Convém conferir em uma i9. Faltam a
  japonesa (Katakana), as tailandesas (KU42, TIS11, TIS18) e a árabe (PC720).
- **Respostas de estado.** Os valores são os da Epson. Um programa que confira a resposta de uma i9
  byte a byte pode estranhar; convém comparar com uma.
- **Code 128.** Segue o padrão: os dados precisam começar com `{A`, `{B` ou `{C`. Falta conferir se
  a i9 aceita sem.
- **Códigos pequenos.** Com módulo de 2 pontos, um QR Code ou código de barras pode não ser lido na
  tela em tamanho normal. No papel seria.
- **Logos gravados** somem ao fechar o programa. Na impressora real ficam. O mesmo vale para o
  conjunto de comandos gravado na MP-4200 TH, que também se perde ao trocar de modelo.
- **`ESC J` no meio da linha, na MP-4200 TH.** O driver envia a posição (`ESC $`) de alguns pedaços
  de imagem antes do `ESC J`, e a imagem depois. Como o manual diz que o `ESC J` volta ao começo da
  linha, esses pedaços saem à esquerda. Na amostra, são 7, e caem sobre letras já impressas, sem
  mudar o cupom. Convém conferir em uma MP-4200 TH.
- **Meio ponto no ESC/POS da MP-4200 TH.** O manual não documenta o `ESC 3` nesse conjunto. O
  simulador usa meio ponto, como no `ESC J` e no `GS V 66`, o que bate com o driver.
- **QR Code na MP-4200 TH.** O manual não traz QR Code. No ESC/Bema, o simulador segue o comando
  que os programas usam (`GS k Q`), e os dados acabam no primeiro byte zero, porque há programas que
  o contam no tamanho. No ESC/POS, segue o padrão da Epson e aceita também o `GS k Q`, porque há
  programas que passam para o ESC/POS e continuam enviando o QR Code do ESC/Bema.
- **Respostas da MP-4200 TH.** O `ENQ` responde `29h`: ligada, com papel e cabeça abaixada, segundo
  um exemplo calculado a partir do manual. O número de série, a data e as versões que o `GS F9 '`
  devolve são inventados.
- **Code 128 no ESC/Bema.** O manual não diz como escolher o subconjunto. Sem o `{A`, `{B` ou `{C`
  no começo, o simulador usa o B. O Code 39 sai sem o dígito verificador que o manual diz que a
  impressora calcula.
- **O que falta na MP-4200 TH:** a página padrão e a largura do papel gravadas (`GS F9 '7'` e
  `GS F9 '!'`), as páginas árabe e hebraica e as chinesas e japonesas, o modo de despejo em
  hexadecimal (`ESC x`), a impressão de cabeça para baixo (`ESC }`), o micro QR e o avanço de página
  (`FF`). O `DEL` deveria apagar a letra anterior; no simulador, só é descartado. A largura de
  impressão do ESC/Bema é sempre a de 76 mm.
- **Números da TM-T20 a conferir.** O `GS I` 1, 2 e 3 responde os números da i9. O meio ponto, a
  distância até a guilhotina e o `EPSON` do `GS I` 66 não vêm do manual da TM-T20. O guia técnico
  dela, no site da Epson, deve trazer todos.
- **O que falta na TM-T20:** o modo de 42 colunas, com 546 pontos e a fonte A de 13 pontos de
  largura, que se liga no utilitário da Epson; 34 das 43 páginas de código; e o buffer de 4 KB. O
  simulador guarda 128 KB em todos os modelos, então quem envia muito espera menos que na impressora
  real.
- **BEL na MP-4200 TH.** O manual não traz o `BEL` no ESC/Bema, mas há programas que o enviam para
  tocar o bip. O simulador toca 0,2 segundo.
- **Números das genéricas e da CMP-20 a conferir.**
  - A distância até a serrilha e até a guilhotina não consta nos manuais. O simulador usa os 12 mm
    da i9.
  - O manual da CMP-20 lista 21 páginas sem os números. O simulador usa os do perfil `generic` do
    escpos_buffer, que tem quase as mesmas páginas.
  - O texto do manual da POS-80 vem do da TM-T88 da Epson, de 180 dpi: dá 512 pontos de largura e o
    avanço em 1/360 de polegada. O simulador usa 576 pontos e avança de ponto em ponto, como numa
    cabeça de 203 dpi. A velocidade não consta; o simulador usa a da i9.
  - O `GS I` não consta em nenhum dos três manuais. O simulador responde os números da i9.
- **O que falta nas genéricas e na CMP-20:**
  - **Páginas de código:** na POS-58, a 857, a 861 e a 862; na POS-80, oito das 17; na CMP-20, 12
    das 21.
  - **`ESC R`:** os acentos por país, que o escpos_buffer liga com `ESC R 12` (América Latina). Ele
    troca as letras de `@ [ \ ] ^ { | } ~`.
  - **Comandos ausentes do manual da POS-58A:** ele não lista `ESC M`, `ESC E`, `GS !`, `GS v 0`,
    nem o QR Code. No simulador, eles funcionam, porque a maioria das POS-58 os tem.
  - **`ESC ( A` na POS-80:** a i8, da mesma família, o imprime como texto ("Aad"). O simulador só
    o ignora.
- **rune é pré-lançamento.** A versão está fixada no `Cargo.toml`. Ao atualizar, mudar o `rev` em
  todas as linhas ao mesmo tempo.
