# Plano 1.4.0 — do Clip Studio Paint

[English](44-plan-1.4.en.md) | [Русский](../44-plan-1.4.md) | [Українська](44-plan-1.4.uk.md) | [Deutsch](44-plan-1.4.de.md) | [Français](44-plan-1.4.fr.md) | [Español](44-plan-1.4.es.md) | **Português** | [日本語](44-plan-1.4.ja.md) | [中文](44-plan-1.4.zh.md) | [한국어](44-plan-1.4.ko.md)

Informações antes do trabalho (outubro de 2026): como isso é feito no Clip Studio Paint (CSP) e
em outros programas, o que já existe no GrazySAI, como fazer. Ainda não há código para esta
seção.

## 1. Auto Actions

**No CSP** há a paleta «Auto Actions» (Janela): botão de gravação, os passos, stop; inicia com
duplo clique ou «Iniciar», pode começar pelo passo escolhido. Os passos são editados: copiar,
reordenar, excluir, desativar com uma marca. As ações são agrupadas em conjuntos (como pastas),
os conjuntos são compartilhados via Clip Studio Assets. Gravam-se os comandos de menus e
diálogos (filtros, camadas, seleção, transformação); o desenho na tela, a troca de ferramenta, o
desfazer e a reordenação de camadas não são gravados. Semelhante às «Ações» (Actions) do
Photoshop.

**No nosso caso:** a gravação de processos (`.gsrec`) escreve cada passo do desenho para o vídeo,
mas não os comandos; os plugins Lua chamam os comandos do programa.

**Como fazer:** cada comando de menu tem seu nome e seus parâmetros (os mesmos que os plugins
veem); a gravação é uma lista «comando + parâmetros do diálogo» em um arquivo de conjunto
(texto, como `.gsbrush`); uma paleta de ações com conjuntos, marcas, «iniciar do escolhido»; uma
ação é uma entrada do histórico (desfazer completo). A troca — por arquivo de conjunto.

## 2. Estilos de camada e Gradient Map

**No CSP:** «Layer Property»: **borda** (uma linha sólida da espessura e da cor dadas, ou uma
«borda de aquarela»), **tom** (retícula de pontos), **cor da camada** (recolorir para uma única
cor); para as camadas vetoriais e as pastas, o mesmo. **Gradient Map** é uma camada de correção:
as cores das camadas de baixo são convertidas em degradê conforme o brilho (os nós — cores do
escuro ao claro); há conjuntos de degradês, edição com duplo clique, máscara de camada; o mesmo
em «Editar» — imediatamente e sem volta. No Photoshop há «Estilos de camada» (contorno, sombra,
sombra interna, brilho, bisel, sobreposição de cor/degradê) e uma camada de preenchimento
«Gradient Map».

**No nosso caso:** «efeitos de camada» como no SAI (textura e efeito), máscaras, modos de
mistura, filtros «Matiz e saturação», «Brilho e contraste»; não há camadas de correção.

**Como fazer:** camadas de correção (um novo tipo de camada: parâmetros em vez de pixels, age
sobre tudo que há abaixo na sua pasta) — Gradient Map, níveis, curvas, tom/saturação; estilos de
camada — uma lista de efeitos numa camada, que são calculados na composição: borda, sombra,
brilho, sobreposição de cor, tom. No `.sai2` do SAI 2017 isso não está — guardar num bloco
próprio (como a camada 3D), e na própria camada escrever a imagem pronta, para que o SAI veja o
resultado. PSD: os estilos de camada e o Gradient Map são blocos PSD nativos (`lfx2`, `grdm`),
podem ser lidos e escritos.

## 3. Transferência a partir de outros programas (3D)

**No CSP** são aceitos: os formatos próprios `cs3c`, `cs3o`, `cs3s`, bem como FBX, 6KT, 6KH
(Shade), LWO, LWS (LightWave), OBJ, GLB, glTF, VRM. **O Cinema 4D** não dá seu formato `.c4d`
para fora, mas salva FBX, glTF, Alembic, COLLADA (1.4/1.5), OBJ e USD — o caminho do C4D até
nós: **FBX ou glTF**. O mesmo no Blender, Maya, 3ds Max, Houdini, ZBrush, Daz Studio, VRoid, MMD
(PMX — via Blender).

**No nosso caso:** glTF/GLB e OBJ (esqueleto, poses, morphs, texturas); na 1.4.0 são adicionados
FBX (ufbx), VRM, PMX e COLLADA.

**O que adicionar (por utilidade):**
1. **FBX** — o formato de troca principal (C4D, Maya, Max, Mixamo, Daz). Leitor: a biblioteca
   ufbx (C, um par de arquivos, licença MIT/domínio público; há um binding Rust `ufbx`).
2. **VRM** — é glTF com extensões (VRoid, avatares): o esqueleto já é lido, adicionar os nomes
   dos ossos VRM, as expressões faciais (blend shapes), os materiais MToon — de forma
   simplificada.
3. **COLLADA (`.dae`)** — XML, pacotes antigos e SketchUp.
4. **USD/USDZ**, **Alembic** — bibliotecas pesadas (C++), principalmente para animação e cache;
   deixar para depois, recomendar a saída para glTF.
5. **PMX** (MikuMikuDance) — um formato binário simples, muitos modelos de personagens.

## 4. Ajuste próprio da interface

**No CSP:** «Command Bar» (ícones dos comandos de menu e das ferramentas), «Quick Access»
(vários conjuntos, com rótulos, move-se), áreas de trabalho (o layout das paletas é salvo e
troca), combinações de teclas próprias para tudo (com conflitos), «teclas modificadoras» (o que
fazem Shift/Ctrl/Alt/espaço em cada ferramenta), ajuste das teclas laterais da mesa
digital. **Krita:** os painéis acopláveis em qualquer ordem, salvos como áreas de trabalho, as
barras de ferramentas são editadas com o clique direito (ordem, rótulos, tamanho dos ícones),
busca por comandos, duas combinações por comando, «entrada da tela» (gestos da caneta e do
mouse). **Photoshop:** áreas de trabalho, menu próprio (ocultar itens, pintar), barra de
ferramentas própria.

**No nosso caso:** «Teclas rápidas…» (combinações próprias), disposição dos painéis
(esquerda/direita, painéis soltos), escala da interface, tema escuro, plugins Lua.

**Como fazer:** áreas de trabalho (nome → disposição e visibilidade dos painéis, tamanho, tema);
um painel «Quick Access» com qualquer comando (os ícones Phosphor dos menus) e vários conjuntos;
busca por comandos (como Ctrl+Shift+P); ajuste dos gestos da tela (o que fazem espaço, botão
direito, botões da caneta); os botões da caneta e as teclas da mesa digital — atribuir comandos
(da seção «Tablets»).

## Fontes

- CSP: [Auto Actions](https://help.clip-studio.com/en-us/manual_en/720_preferences/Auto_Actions.htm), [Layer Property](https://help.clip-studio.com/en-us/manual_en/180_layers/Layer_properties.htm), [Gradient Map](https://www.clip-studio.com/site/gd_en/csp/userguide/csp_userguide/500_menu/500_menu_layer_shikichou_gradation.htm), [importação 3D](https://help.clip-studio.com/en-us/manual_en/660_3d/Importing_3D_Files.htm), [área de trabalho](https://tips.clip-studio.com/en-us/articles/4626), [combinações de teclas](https://tips.clip-studio.com/en-us/articles/5167)
- Cinema 4D: [formatos de troca](https://help.maxon.net/c4d/en-us/)
- FBX: [ufbx para Rust](https://docs.rs/crate/ufbx/0.11.0)
- Krita: [navegação e ajuste](https://docs.krita.org/Navigation)