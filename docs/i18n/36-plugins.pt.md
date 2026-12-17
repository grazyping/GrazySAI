# Plugins do GrazySAI: como escrever o seu

[English](36-plugins.en.md) | [Русский](../36-plugins.md) | [Українська](36-plugins.uk.md) | [Deutsch](36-plugins.de.md) | [Français](36-plugins.fr.md) | [Español](36-plugins.es.md) | **Português** | [日本語](36-plugins.ja.md) | [中文](36-plugins.zh.md) | [한국어](36-plugins.ko.md)

Um plugin é um pequeno programa na linguagem **Luau** (uma variante de Lua) que adiciona comandos ao
menu «Plugins» e modifica o desenho aberto. Pode-se escrever em qualquer editor de texto; não
precisa de compilador.
Exemplos — na pasta [`plugins/examples/`](../../plugins/examples/).

O mais prático é escrever plugins na oficina **GrazySAI Studio** (aba «Plugin»): há predefinições, o
teste na imagem de amostra com erros por linha e o botão «Exportar para o GrazySAI» — o plugin
aparece de imediato no menu do desenho aberto. Abaixo — como fazer o mesmo à mão.

## Android · 1.5.1

O navegador de plugins permite importar e exportar arquivos pelo seletor do Android (SAF). Use a área de transferência interna para copiar arquivos entre pastas. Exporte os arquivos que deseja manter antes de limpar o cache privado do aplicativo.

## O primeiro plugin em 10 minutos

1. Crie uma pasta com dois arquivos.

   `plugin.txt`:

   ```
   id=myname.brighten
   name=Clarear
   version=1.0
   author=Eu
   description=Deixa a camada mais clara.
   api=1
   command.0.menu=Meus/Clarear
   command.0.function=brighten
   command.0.param.0=amount slider 0 100 1 30 Quanto, %
   ```

   `main.lua`:

   ```lua
   function brighten(p)
     local k = p.amount / 100
     canvas.map(function(r, g, b, a)
       return r + (255 - r) * k, g + (255 - g) * k, b + (255 - b) * k
     end)
   end
   ```

2. Empacote os dois arquivos num zip (sem pasta dentro) e renomeie-o para `clarear.gsplugin`.
3. No GrazySAI: «Arquivo → Abrir» este arquivo (ou arraste-o para a janela) → «Instalar».
4. «Plugins → Meus → Clarear» — abre-se uma janela com o controle deslizante «Quanto, %», depois
   «OK».

Um erro no código é mostrado na barra de estado e na janela «Plugins → Gerenciar plugins…» com o
número da linha, por exemplo `myname.brighten/main.lua:3: attempt to index nil`.

## `plugin.txt`

Texto linha por linha `chave=valor`; as linhas que começam com `#` são explicações.

| Chave | O que é |
|---|---|
| `id` | nome do plugin em letras latinas, dígitos e `._-`, melhor «autor.plugin»; por ele o plugin é substituído ao instalar uma nova versão |
| `name`, `version`, `author`, `description` | são mostrados ao instalar e na janela «Plugins» |
| `api` | versão da API (agora `1`); um plugin com versão superior não iniciará o programa antigo |
| `command.N.menu` | caminho no menu «Plugins»: `Submenu/Comando` (os comandos de plugins diferentes com o mesmo submenu — juntos) |
| `command.N.function` | nome da função em `main.lua` que é executada no comando |
| `command.N.param.M` | campo da janela de parâmetros (ver abaixo); sem campos, o comando é executado de imediato |

Os comandos são numerados a partir de 0 (até 64), os campos também a partir de 0 (até 32).

Campos:

| Tipo | Entrada | Valor na função |
|---|---|---|
| controle deslizante | `id slider mín máx passo padrão Rótulo` | número (passo 1 — inteiro) |
| caixa de marcação | `id check 0_ou_1 Rótulo` | `0` ou `1` |
| seleção | `id choice número Opção1\|Opção2\|… Rótulo` | número da opção a partir de 0 |

A função recebe uma tabela de valores: `p.amount`, `p.mode` …

## API

O plugin só vê estas funções e a parte segura da biblioteca padrão do Luau (`math`, `string`,
`table`, `utf8`, `bit32`). Cores — números 0..255, sem pré-multiplicar pela opacidade; coordenadas —
pixels da tela, (0, 0) — o canto superior esquerdo.

| Função | O que faz |
|---|---|
| `canvas.width()`, `canvas.height()` | tamanho da tela |
| `canvas.get(x, y)` → `r, g, b, a` | ponto da camada atual (fora — 0, 0, 0, 0) |
| `canvas.set(x, y, r, g, b[, a])` | colocar um ponto (a por padrão 255); os valores fracionários são arredondados, o excedente é cortado para 0..255 |
| `canvas.map(f[, x0, y0, x1, y1])` | para cada ponto da moldura chamar `f(r, g, b, a, x, y)`, escrever o que ela retornar (`r, g, b[, a]`); moldura por padrão — a seleção, sem ela — toda a tela. Mais rápido que `get`/`set` um por um |
| `canvas.selection()` → `x0, y0, x1, y1` ou `nil` | moldura da seleção (os limites direito e inferior não entram) |
| `canvas.selected(x, y)` → 0..1 | o quanto o ponto está selecionado (sem seleção — 1) |
| `canvas.bounds()` → `x0, y0, x1, y1` ou `nil` | moldura dos pontos não vazios da camada |
| `canvas.new_layer([nome])` | nova camada sobre a atual; depois `get`/`set`/`map` trabalham com ela |
| `color.get()` → `r, g, b` | cor principal |
| `color.set(r, g, b)` | mudar a cor principal |
| `log(…)` | linha no registro da janela «Plugins» (até 1000 linhas por execução) |

O plugin trabalha com a camada atual se for uma camada comum (não uma pasta nem uma camada de
contornos).

## Dinâmica de pincel própria

Um plugin pode dar aos pincéis uma dinâmica própria — uma função que é chamada a cada impressão do
traço. Em `plugin.txt`:

```
dynamics.0.name=Tremor
dynamics.0.function=jitter
```

Em `main.lua`:

```lua
function jitter(i)
  return { size = 0.6 + i.random * 0.6, angle = (i.random2 - 0.5) * 120, scatter = (i.random - 0.5) * 0.8 }
end
```

| Entrada (`i.…`) | O que é |
|---|---|
| `pressure` | pressão 0..1 |
| `speed` | percurso da ponta por um evento de entrada, px |
| `direction` | direção do traço 0..1 (0 — para a direita, 0,25 — para baixo) |
| `distance` | percurso desde o início do traço, px |
| `random`, `random2` | dois números aleatórios 0..1 por impressão (o traço repete-se igual) |

| Saída | O que é |
|---|---|
| `size`, `density`, `ratio` | multiplicadores de tamanho, densidade e espessura da impressão |
| `angle` | rotação da impressão, graus |
| `scatter` | deslocamento transversal ao traço em frações do diâmetro (com sinal) |

O que falta na resposta — não muda. Escolher a dinâmica: ajustes do pincel → «Dinâmica» → «Do
plugin» (no programa de desenho e na oficina); a escolha é conservada no pincel (`dyn_plugin=id/nome`
em `brush.txt`) e funciona por cima das ligações «entrada → curva → parâmetro». No pacote podem haver
apenas dinâmicas, sem comandos. A chamada custa uma fração de microssegundo; por traço — uma
instância própria da área isolada (até 10 s e 64 MB); após um erro a dinâmica é desativada até o fim
do traço, o erro — na barra de estado e no registro.

## O que um plugin não pode fazer

O código é executado numa área isolada:

- sem acesso a arquivos, rede, sistema, outros programas (`io`, `os`, `debug`, `require`, `dofile`,
  `load` faltam);
- as tabelas comuns (`math`, `string` …) apenas de leitura;
- memória — até 256 MB, tempo — até 60 segundos, depois o plugin é parado;
- cada execução — do zero: o plugin não guarda nada entre execuções.

Tudo que um plugin fez no desenho é cancelado («Editar → Desfazer»): as mudanças de cada camada — em
um passo, uma nova camada — em outro.

## Velocidade

Luau é uma linguagem interpretada: cerca de um milhão de pontos por segundo via `canvas.map`. Para
filtros em toda a tela grande são segundos; os filtros pesados escrevem-se em WebAssembly (abaixo).

## Filtros em WebAssembly

Para trabalhar com cada ponto (desfoques, convoluções, efeitos próprios), um comando pode ser um
módulo de WebAssembly — ele é compilado a partir de Rust, C, Zig e outras linguagens. O programa
corta a zona (seleção ou toda a tela) em blocos 256×256, processa-os simultaneamente em várias
threads e mistura o resultado com o original conforme a seleção. Exemplo com o código-fonte em Rust —
[`plugins/examples/wasm-blur/`](../../plugins/examples/wasm-blur/) (desfoque 1200×900 — cerca de 0,2 s).

Em `plugin.txt`:

```
command.0.menu=Meus/Desfoque
command.0.function=blur        # nome da função no módulo
command.0.wasm=filter.wasm     # arquivo do módulo no pacote
command.0.margin=32            # margens ao redor do bloco (pontos vizinhos), 0..64
command.0.param.0=radius slider 1 32 1 6 Raio, px
```

O módulo exporta:

| Exporta | O que faz |
|---|---|
| `memory` | memória do módulo |
| `gs_alloc(bytes: u32) -> u32` | alocar memória; o programa chama uma vez por thread e coloca ali o bloco e os parâmetros |
| `nome(pixels: u32, largura: u32, altura: u32, parâmetros: u32, número: u32)` | processar o bloco no lugar: RGBA de 8 bits sem pré-multiplicação, linha por linha; parâmetros — uma matriz f64 na ordem dos campos do comando |

O bloco chega com margens (`margin`) de todos os lados onde elas existem na tela; de volta toma-se
apenas a parte interna — por isso o filtro com vizinhos não deixa costuras. O módulo não deve ter
importações (nenhuma função do programa, arquivos e rede), memória — até 256 MB, o número de passos
por bloco é limitado: um módulo que entra num laço é parado.

Compilação do exemplo em Rust:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/gs_blur.wasm filter.wasm
```

Na oficina: aba «Plugin» → «Adicionar .wasm…» (ou arraste o arquivo `.wasm` para a janela) — o módulo
entrará no pacote ao salvar e exportar; «▶ Testar na imagem de amostra» funciona também para os
filtros em WebAssembly.

## Verificação e atualização

- Os plugins ficam na pasta de ajustes, `plugins/` (botão «Plugins → Abrir pasta de plugins»).
- Um pacote da pasta `plugins/dev/` substitui o instalado com o mesmo `id` e é recarregado em tempo
  real quando o arquivo-marca `plugins/dev/.changed` muda; é assim que a oficina GrazySAI Studio
  trabalhará com o plugin.
- Nova versão: aumente `version` e instale o pacote mais uma vez — ele substituirá o anterior.