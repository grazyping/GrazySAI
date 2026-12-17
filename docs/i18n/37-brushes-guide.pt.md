# Seus próprios pincéis do GrazySAI: criá-los e compartilhá-los

[English](37-brushes-guide.en.md) | [Русский](../37-brushes-guide.md) | [Українська](37-brushes-guide.uk.md) | [Deutsch](37-brushes-guide.de.md) | [Français](37-brushes-guide.fr.md) | [Español](37-brushes-guide.es.md) | **Português** | [日本語](37-brushes-guide.ja.md) | [中文](37-brushes-guide.zh.md) | [한국어](37-brushes-guide.ko.md)

Um pincel é um arquivo `.gsbrush` (um pincel) ou `.gsbrushes` (um conjunto). O mais fácil para criar
um é a oficina **GrazySAI Studio** que acompanha o GrazySAI (`GrazySAI-Studio`, no Windows
`GrazySAI-Studio.exe`). Estrutura do arquivo — [docs/35-gsbrush-format.md](../35-gsbrush-format.md).

## Em 5 minutos

1. Abra o GrazySAI e o GrazySAI Studio ao mesmo tempo.
2. Na oficina, aba «Pincel»: «Novo» → um tipo (lápis, pincel, aquarela…), um nome.
3. «Ponta» → «Criar: spray» (ou «Adicionar imagem…» para sua própria imagem).
4. «Dinâmica» → «+ Vínculo…» → «Aleatório → Dispersão», suba o ponto direito da curva.
5. Observe o traço de exemplo — ele é redesenhado a cada mudança; você pode desenhar na tira de
   teste.
6. **«Exportar para o GrazySAI»** — o pincel aparece no fim da grade do programa de pintura,
   rotulado «Studio». Pinte com ele, volte à oficina, ajuste, «Exportar» de novo — o pincel é
   substituído.
7. Pronto — «Salvar como…» (`.gsbrush`) e envie o arquivo. O destinatário o abre com «Arquivo →
   Abrir» ou o arrasta para a janela do GrazySAI.

## Do que um pincel é feito

| Seção | O que dá |
|---|---|
| Tipo | comportamento: lápis — pintura uniforme; pincel e aquarela — mistura com a tela; borracha |
| Tamanho e densidade | diâmetro, opacidade, pressão sobre eles; dureza da borda; espaçamento entre marcas |
| Mistura | para pincel, aquarela, marcador: quanto cor da tela e transparência é captada |
| Ponta | um círculo ou uma imagem; «Girar», «Espessura» (amassar), «ao longo do traço» (girar com o traço), uma série de imagens «aleatório» |
| Textura | um padrão que retém a tinta (suas partes escuras) |
| Dinâmica | vínculos «entrada → curva → parâmetro»: pressão, velocidade, direção, distância, aleatório → tamanho, densidade, rotação, espessura, dispersão |
| De plugin | dinâmica personalizada escrita em Luau (docs/36-plugins.en.md) |

## Receitas

| Pincel | Como |
|---|---|
| Pené caligráfico | ponta círculo, espessura 20 %, rotação 45° |
| Lápis que afina no fim | «Distância → Tamanho» com uma curva caindo à direita; escala 300–600 px |
| Spray | ponta «spray», espaçamento 0.5–1; «Aleatório → Dispersão» e «Aleatório → Girar» |
| Giz | ponta «giz», «Aleatório → Girar», densidade 70 % |
| Pincel seco | tipo «Pincel», uma textura, «Velocidade → Densidade» com uma curva descendente |
| Padrão de carimbo | sua própria imagem, espaçamento 1.2–2 (as marcas não se fundem) |

## Imagens de ponta

- PNG com transparência: a tinta é a parte opaca; sem transparência: a tinta é a parte escura.
- Os pincéis do GIMP (`.gbr`, `.gih` — um conjunto), Photoshop (`.abr`), as pontas dos pincéis do
  Krita e do Clip Studio Paint também funcionam (basta abri-los no GrazySAI).
- O lado mais longo da imagem é reduzido a 512 px — um pincel não precisa de mais.

## Compartilhar

Um arquivo de pincel é um zip comum: envie-o, coloque-o em um site ou em um repositório. Ele contém
apenas configurações e imagens; o programa as verifica ao abrir (tamanhos, nomes sem caminhos).
Ainda não há um catálogo de pincéis compartilhado; quando houver, será um repositório aberto com uma
lista de arquivos.