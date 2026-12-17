# Grabação do processo: estrutura do arquivo (`.gsrec`)

[English](40-recording.en.md) | [Русский](../40-recording.md) | [Українська](40-recording.uk.md) | [Deutsch](40-recording.de.md) | [Français](40-recording.fr.md) | [Español](40-recording.es.md) | **Português** | [日本語](40-recording.ja.md) | [中文](40-recording.zh.md) | [한국어](40-recording.ko.md)

Uma gravação é um arquivo ao lado da imagem (`picture.sai2.gsrec`), que só é acrescentado ao fim.
Código — `crates/paint-formats/src/record.rs`, menu e janela — `crates/paint-app/src/recording.rs`.

## Como é gravado

- Cada camada tem um número `Layer::uid` (uma camada copiada recebe o seu próprio). A numeração
  começa no «segundo do início × 2²⁰», para que os números não se repitam nem entre inícios; quando
  uma gravação é continuada, as camadas voltam a receber os números do seu último quadro (mesma
  profundidade, tipo e nome).
- O documento mantém um diário de alterações (`Document::journal`): quais teselas 256×256 de qual
  camada mudaram, qual camada mudou inteira (inserir, apagar, curvas, máscara), se a tela mudou. O
  histórico, undo e redo preenchem-no.
- Uma vez por quadro de janela (não durante um traço de pincel), o gravador toma o diário e escreve
  as teselas, depois um quadro — a árvore de camadas com propriedades. A compressão e as escritas em
  disco ocorrem numa thread separada; o arquivo é zerado após cada quadro, assim numa falha perde-se
  no máximo um passo.
- Cada início de gravação começa com um quadro completo (tela e todas as camadas).

## Registros

Cabeçalho `GSREC\x01\0\0`, depois registros: tipo (1 byte), comprimento (u32 LE), dados.

| Tipo | Dados |
|---|---|
| `K` tela | largura u32, altura u32, fundo RGBA (A = 0 — transparente) |
| `C` camada esvaziada | número de camada u64 |
| `T` tesela | número de camada u64, x i32, y i32 (em teselas), sinalizador: 1 — a seguir diretamente RGBA8 256×256, comprimido deflate; 0 — tesela vazia |
| `S` parado | vazio: o usuário parou a gravação (abrir a imagem não a continua automaticamente) |
| `F` quadro (passo) | tempo, ms desde 1970 (u64), fundo RGBA, número de nós u32, nós: número u64, profundidade u8, sinalizadores u8 (1 visível, 2 pasta, 4 recorte, 8 pasta transparente), opacidade u8, modo u8 (índice em `BlendMode::ALL`), comprimento do nome u16, nome UTF-8 |

Um último registro truncado (falha em plena escrita) é ignorado ao ler.

## Exportação

As teselas são reunidas por número de camada; em cada passo escolhido, um documento é reconstruído a
partir da árvore do quadro (as camadas excluídas ficam invisíveis), é fundido, reduzido (lados pares),
marcado com marca d'água e transformado num quadro APNG (crate `png`, só o retângulo modificado). O
arquivo é lido numa só passada, as teselas descompactadas conforme necessário, e o vídeo vai direto
para o disco: 1500 traços de pincel numa tela 3000×3000 (gravação de 95 MB) exportam em ~35 s usando
~110 MB de memória. Os passos são escolhidos uniformemente para que o vídeo dure o tempo escolhido; o
último passo é sempre incluído. Com senha, o vídeo vai para um zip com criptografia AES-256 (crate
`zip`).

Por que APNG e não MP4: os codecs H.264 e similares são patenteados, enquanto APNG abre em qualquer
navegador e é escrito pelo nosso próprio código. AV1 (`rav1e`) pode ser adicionado mais tarde.