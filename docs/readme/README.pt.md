# GrazySAI

[English](../../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | **Português** | [日本語](README.ja.md) | [中文](README.zh.md) | [한국어](README.ko.md)

**Um programa de pintura gratuito para desenhar e animar, com uma sensação e um motor de
pincéis modelado no PaintTool SAI 2.** Funciona no Windows, Linux, FreeBSD e Android,
trabalha com mesas gráficas e abre arquivos `.sai2` e lê arquivos `.sai` do PaintTool
SAI 1. Versão 1.5.1.

![GrazySAI: a janela de pintura com o navegador, a roda de cores, as camadas e as ferramentas](../screenshot.png)

## Experimente em um minuto

1. Abra [**Releases**](https://github.com/grazyping/GrazySAI/releases/latest) e escolha o arquivo para o seu sistema.
2. No computador, descompacte o arquivo e execute o programa. No Android, instale o APK assinado.
   - **Android 10+ (ARM64)** — [`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)
   - **Windows**: `GrazySAI-…-windows-x86_64.zip` → `GrazySAI.exe` (o Windows 7 e 8 têm o seu próprio arquivo).
   - **Linux**: `GrazySAI-…-linux-x86_64.tar.gz` → `./GrazySAI` · [AppImage](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-x86_64.AppImage) · [Flatpak](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-x86_64.flatpak).
   - **FreeBSD**: um pacote `.pkg` ou um arquivo.
3. **Computador** — Desenhe. Para abrir um desenho, arraste o arquivo para a janela.

O programa se atualiza sozinho pelo GitHub: quando uma nova versão sai, aparece um aviso
discreto na barra de menus. A interface fala 10 idiomas e escolhe o seu automaticamente.

## O que você pode fazer

**Pintar**
- Pincéis que se comportam como os do SAI: lápis, aerógrafo, pincel, aquarela, marcador,
  borracha. Misturam a tinta com a tela: mistura, diluição, persistência. Um
  estabilizador para linhas suaves.
- Camadas com pastas, recorte, máscaras, os 28 modos de mesclagem, textura de papel,
  efeitos de camada (Fringe, Binary Color) e estilos de camada (contorno, sombra,
  brilho).
- Seleções (retângulo, laço, varinha mágica), transformação, balde de tinta, filtros,
  réguas (linha, elipse), curvas e formas em camadas de traço, camadas de texto.
- Uma biblioteca de pincéis com suas próprias formas e texturas; é possível importar
  pincéis do SAI 2, Photoshop, Krita e Clip Studio. Um programa separado de **oficina de
  pincéis** (`GrazySAI-Studio`) ajuda a projetar pincéis e plugins.

**Animar**
- Uma linha do tempo com pastas de animação e células, cebola, reprodução e exportação
  para GIF, APNG, quadros PNG e MP4.
- Animação **Puppet** como no After Effects: prenda uma imagem e arraste-a, toda a malha
  a segue. As âncoras recebem chaves na linha do tempo.

**Trabalhar com 3D**
- Camadas 3D a partir de modelos glTF, VRM, OBJ, FBX, PMX e COLLADA, com poses, câmera e
  conversão em linhas para calcar.

**Faça da janela sua**
- Painéis que acoplam como no Clip Studio («Janela → Painéis encaixáveis»), espaços de
  trabalho, busca de comandos (Ctrl+Shift+P), uma barra de acesso rápido, seus próprios
  atalhos e botões da caneta, ações automáticas (grave uma sequência de comandos e
  reproduza-a com um botão).

**Trocar arquivos**
- Lê arquivos `.sai` do PaintTool SAI 1; lê e escreve `.sai2` (incluindo arquivos SAI 2
  antigos), PSD e PSB com camadas, OpenRaster, PNG, JPEG, WebP, TIFF, BMP, TGA e QOI.
- Abre arquivos `.clip` do Clip Studio Paint: as camadas de raster e as pastas continuam
  editáveis; os modelos 3D incorporados viram camadas 3D editáveis ocultas; outros
  objetos sem raster decifrado usam a pré-visualização incorporada. Salve as alterações
  como `.sai2`, PSD ou OpenRaster.
- **GrazySAI Convert** (`GrazySAI-Convert`) converte lotes inteiros de imagens e modelos
  3D de um formato para outro, incluindo os modelos 3D `.clip` incorporados para OBJ ou
  GLB.

**Mesas**: a pressão da caneta, a inclinação e a rotação funcionam no Linux (XInput 2) e
no Windows (Windows Ink, WinTab). Uma caneta e uma mesa virtuais são incluídas para
testar sem hardware.

## Saber mais

- [**Manual do usuário**](../i18n/manual.pt.md)
- [**Plano de desenvolvimento**](../roadmap/ROADMAP.pt.md) · [Milestones](https://github.com/grazyping/GrazySAI/milestones)
- Achou um erro ou quer uma função? Abra um [issue](https://github.com/grazyping/GrazySAI/issues).
  Mais ajudam uma breve descrição e, se possível, o arquivo que mostra o problema.
- As traduções são arquivos de texto simples em `crates/paint-app/lang/` (veja abaixo).

A documentação técnica em `docs/` (formatos de arquivos, algoritmos) está escrita em russo.

## Compilar do código-fonte

```bash
cargo build --release -p paint-app      # editor: target/release/GrazySAI [file.sai2]
cargo build --release -p paint-studio   # oficina de pincéis
cargo build --release -p paint-convert  # conversor
cargo build --release -p paint-cli      # linha de comando: comparações, renderização, inspeção .sai2
cargo test --workspace --release
```

Compilação do Windows a partir do Linux: alvo `x86_64-pc-windows-gnullvm`, linkizador
llvm-mingw (caminho em `.cargo/config.toml` — ajuste-o para a sua máquina).

Os testes que usam os arquivos de exemplo do autor os procuram em `~/SAI2` (ou em
`SAI2_SAMPLES`); se os arquivos faltarem, esses testes são ignorados.

## Traduções

Cada idioma é um arquivo de texto simples `crates/paint-app/lang/<code>.txt` com linhas
`texto fonte russo = tradução`; `{0}`, `{1}` são valores inseridos pelo programa. O teste
`every_key_is_translated` (`cargo test -p paint-app`) verifica que cada cadeia da
interface tenha uma tradução em cada arquivo. Correções e novos idiomas são bem-vindos
como pull requests.

## Estrutura do projeto

| Diretório | O quê |
|---|---|
| `crates/paint-core` | Pixels, telhas, camadas, mistura, motor de pincéis, traços, formas vetoriais, reamostragem, animação, puppet |
| `crates/paint-formats` | `.sai2`, PSD, OpenRaster e leitura/escrita de imagens; a tabela de formatos compartilhada |
| `crates/paint-app` | A janela do editor (egui), traduções em `lang/` |
| `crates/paint-3d` | Modelos 3D: leitura, poses, renderização, exportação para GLB e OBJ |
| `crates/paint-studio` | Oficina de pincéis e plugins |
| `crates/paint-convert` | Conversor por lotes |
| `crates/paint-cli` | Linha de comando para comparações com o programa de referência |
| `crates/pen-test` | Registro de eventos da caneta (Windows Ink, WinTab, XInput 2) |
| `crates/virtual-tablet` | Mesa virtual via `/dev/uinput` (Linux) |
| `docs/` | Plano, formato `.sai2`, as regras do programa com nossas palavras, comparações, interface |
| `tools/` | Release, verificações numa tela oculta, caneta virtual |

## Sobre o nome e a licença

Até a versão 0.8.42, o GrazySAI chamava-se **SOsai**. O arquivo final de compatibilidade
do SOsai leva aos [novos lançamentos do GrazySAI](https://github.com/grazyping/GrazySAI/releases/latest);
as próximas versões usam apenas o nome GrazySAI.

MIT — veja [LICENSE](../../LICENSE). O GrazySAI é um projeto independente e não está ligado à
SYSTEMAX Software Development, o autor do PaintTool SAI; os nomes SAI e PaintTool SAI
pertencem ao seu proprietário. O código é escrito do zero com base no comportamento
observado do programa e no seu formato de arquivo; não há código do PaintTool SAI neste
repositório.