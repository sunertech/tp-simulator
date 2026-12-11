# Plano do TPSimulator

Simulador de impressora térmica de rede. Um programa imprime na porta 9100 como se fosse uma
impressora real, e a janela mostra o cupom saindo. Feito em Rust com
[rune](https://github.com/anomalyco/rune).

Situação: etapas 1 a 4 prontas. A próxima é a 5.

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
- **Velocidade.** O papel sai aos poucos, a 150 mm/s, e a janela o acompanha.
- **Cortar.** Separa o cupom atual e começa outro.
- **Desligar.** Fecha a porta 9100: quem tentar imprimir recebe conexão recusada. O papel impresso
  continua na tela. O botão vira "Ligar".
- **Menu de modelo.** Elgin i9 ativo; Bematech MP-4200 TH aparece desabilitado até a etapa 5.
- **Porta ocupada.** É o único aviso que aparece sem o mouse, porque sem ele nada imprimiria e não
  haveria explicação.

## Como funciona por dentro

```text
programa ──TCP 9100──▶ servidor ──bytes──▶ interpretador ──comandos──▶ impressora ──▶ papel ──▶ janela
                       (thread)            ESC/POS                                    (pontos)  (rune)
```

| Módulo | Responsabilidade |
|---|---|
| `src/modelo.rs` | Dados de cada impressora: largura em pontos, velocidade, códigos de página, distância até a guilhotina. Trocar de modelo é trocar estes dados. |
| `src/servidor.rs` | Abre e fecha a porta, atende uma conexão por vez, guarda os bytes até a impressora precisar deles. |
| `src/escpos.rs` | Transforma bytes em comandos. Não conhece janela nem rede. |
| `src/impressora.rs` | Executa os comandos: guarda a configuração (fonte, alinhamento...), monta cada linha e a imprime no papel. |
| `src/fonte.rs` | O desenho das letras, lido de [`fontes/`](../fontes/LEIAME.md). |
| `src/pagina.rs` | Códigos de página: que letra cada byte significa. |
| `src/barras.rs` | Códigos de barras. |
| `src/codigos.rs` | QR Code e PDF417. |
| `src/imagem.rs` | Imagens que saem no meio da linha e logos gravados. |
| `src/papel.rs` | Guarda o papel em pontos (1 bit cada), separado em cupons pelos cortes. |
| `src/view.rs` | Desenha o papel e a rolagem. |
| `src/controles.rs` | O que aparece com o mouse: barra do topo, botões e menu. E o aviso de porta ocupada. |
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
5. **Bematech MP-4200 TH.** Novo conjunto de dados em `modelo.rs` e os comandos próprios dela.

## Pontos em aberto

- **Porta 9100 ocupada.** Nesta máquina o Flutter DevTools usa `127.0.0.1:9100`, o que impede abrir
  a porta em todos os endereços. Com ele aberto, use `--listen 127.0.0.2:9100`, que só recebe desta
  máquina. O padrão é `0.0.0.0:9100`, que aceita celular e outros computadores da rede.
- **Distância entre a cabeça e a guilhotina.** Não consta no manual. Importa para o comando que
  corta sem avançar antes (`GS V 0`), que na impressora real corta por cima das últimas linhas.
  O simulador usa 12 mm, uma estimativa. Precisa ser medida em uma i9.
- **Velocidade.** O manual só diz a máxima: 300 mm/s. O simulador usa a metade, uma estimativa.
- **Altura da linha.** Também não consta no manual. Um clique em Avançar anda 3,75 mm, o mais comum
  nas impressoras ESC/POS.
- **Fonte dos caracteres.** A original da Elgin não é pública, então o desenho das letras difere do
  real. A terceira fonte da i9 (9×24) sai como a 9×17.
- **Códigos de página.** Os números do `ESC t` são os da Epson: o manual da i9 lista as páginas na
  mesma ordem, mas sem números, e não diz qual é a padrão. Convém conferir em uma i9. Faltam a
  japonesa (Katakana), as tailandesas (KU42, TIS11, TIS18) e a árabe (PC720).
- **Respostas de estado.** Os valores são os da Epson. Um programa que confira a resposta de uma i9
  byte a byte pode estranhar; convém comparar com uma.
- **Code 128.** Segue o padrão: os dados precisam começar com `{A`, `{B` ou `{C`. Falta conferir se
  a i9 aceita sem.
- **Códigos pequenos.** Com módulo de 2 pontos, um QR Code ou código de barras pode não ser lido na
  tela em tamanho normal. No papel seria.
- **Logos gravados** somem ao fechar o programa. Na impressora real ficam.
- **Driver da MP-4200 TH.** O instalado nesta máquina está quebrado: aponta para `/opt/bematech`,
  que não existe. Será preciso reinstalá-lo antes da etapa 5.
- **rune é pré-lançamento.** A versão está fixada no `Cargo.toml`. Ao atualizar, mudar o `rev` em
  todas as linhas ao mesmo tempo.
