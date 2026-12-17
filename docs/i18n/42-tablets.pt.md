# Tablets gráficas

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | [Українська](42-tablets.uk.md) | [Deutsch](42-tablets.de.md) | [Français](42-tablets.fr.md) | [Español](42-tablets.es.md) | **Português** | [日本語](42-tablets.ja.md) | [中文](42-tablets.zh.md) | [한국어](42-tablets.ko.md)

Como o GrazySAI recebe a caneta e o que o driver deve fornecer. Reunido a partir da documentação dos
fabricantes, do kernel do Linux e das discussões de usuários (outubro de 2026).

## De onde o programa pega a caneta

| Sistema | Método | Dá | Como ativar |
|---|---|---|---|
| Windows | **WinTab** (`Wintab32.dll` instalado pelo driver) | pressão, inclinação, rotação, a extremidade traseira da caneta | «Configurações → Windows: caneta via WinTab» (por enquanto desativado por padrão: ainda não testado numa tablet real — contem se funciona para vocês) |
| Windows | **Windows Ink** (sistema) | pressão | por padrão; caixa «Windows Ink» no driver |
| Linux, X11 e XWayland | **XInput 2** | pressão, inclinação, rotação, a extremidade traseira da caneta | nada a fazer |
| Linux, Wayland direto | `zwp_tablet_v2` | — | ainda não: a janela abre via XWayland |
| FreeBSD | XInput 2 (como Linux) | pressão, inclinação | veja a seção «Sistemas» da folha de caminho |

Se os dois métodos do Windows funcionam, pega-se o WinTab enquanto ele envia pacotes; sem eles —
Windows Ink. A barra de estado mostra de onde vem a pressão: «caneta (WinTab)», «caneta (Windows Ink)»,
«caneta (XInput 2)» ou «rato».

A inclinação e a rotação alimentam a dinâmica do pincel: as entradas «Inclinação da caneta», «Para onde
a caneta está inclinada», «Rotação da caneta» (painel do pincel → «Dinâmica»).

Sobre a tela, o cursor do sistema é escondido quando o círculo de tamanho do pincel ou o cursor-ponto
está ligado: o ponteiro desenhado pelo programa continua visível mesmo ao trabalhar com a tablet via
XInput 2.

## Marcas e drivers

| Marca | Linhas | Windows: WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One, Intuos, Intuos Pro, Cintiq, Cintiq Pro, Movink | os dois (WinTab é nativo na Wacom) | driver de kernel `wacom` e `xf86-input-wacom` / libinput |
| XP-Pen | Deco, Deco Pro, Artist, Artist Pro, Innovator | os dois; Ink é uma caixa no driver | `hid-uclogic` no kernel (modelos UGEE v2, Artist 24 Pro desde 6.19) e o driver próprio da XP-Pen |
| Huion | Inspiroy, Kamvas, Kamvas Pro | os dois; a Huion aconselha a igualar o modo do driver ao do programa | `hid-uclogic` / DIGImend e o driver próprio da Huion |
| Gaomon | S, M, PD | os dois | `hid-uclogic` (muitos modelos compartilham os controladores da Huion) |
| UGEE | M, S, U, Ugee 2150 | os dois | `hid-uclogic` (Linux 5.1 e mais tarde) |
| Veikk | A, VK, Studio | os dois | o driver próprio da Veikk; em parte no kernel |
| Xencelabs | Pen Tablet, Pen Display | os dois | o driver próprio da Xencelabs |
| Parblo, Artisul, Simbans, BOSTO | vários | geralmente os dois | quase sempre `hid-uclogic` ou HID genérico |

Dica para Windows: se não há pressão, mude o «Windows Ink» no driver (ligar/desligar) e reinicie o
driver e o GrazySAI; no GrazySAI dá para desativar o WinTab nas configurações.

## O que os drivers instalam (verificado nos próprios drivers, outubro de 2026)

Os drivers oficiais do Linux foram baixados e desmontados: XP-Pen 4.0.15, Huion 15.0.0.162, UGEE 4.3.4,
Veikk 3.5.10, Xencelabs 1.3.0 (o link da Gaomon 16.0.0.49 não devolveu nenhum arquivo). Todos leem a
tablet eles mesmos e criam uma caneta virtual via `/dev/uinput`; no X11 seus eixos se chamam «Abs
Pressure», «Abs Tilt X», «Abs Tilt Y» — exatamente os que o GrazySAI lê. Então a pressão e a inclinação
chegam igual com o driver do fabricante ou sem ele (driver de kernel `wacom` / `hid-uclogic`).

Windows: o driver XP-Pen 4.0.19 foi instalado no PC de teste — ele deposita `Wintab32.dll`; o GrazySAI
com WinTab ligado a carrega e, sem tablet conectada, escreve «WinTab está mas nenhuma tablet
encontrada — Windows Ink».

Descompactados sem executá-los, os drivers do Windows: Wacom 6.4.12-3, Gaomon 16.0.0.194, XP-Pen
4.0.19. Na Wacom e na Gaomon, a `Wintab32.dll` (x86 e x64; na Wacom também ARM64) expõe todas as
funções que o GrazySAI chama, incluindo `WTInfoW` e `WTOpenW`; no instalador do XP-Pen 4.0.19 a
biblioteca vem empacotada mais para dentro e só foi lida no PC de teste. O driver da Gaomon guarda uma
lista de programas no `WintabMapMode.ini` (lá estão SAI e SAI2, GrazySAI não — por isso o modo padrão
se aplica). As unidades de inclinação são fixadas pelo driver, por isso o GrazySAI agora as tira de
`DVC_ORIENTATION` em vez de supor décimos de grau; a extremidade traseira da caneta também é detectada
por `TPS_INVERT`. Nada disso foi testado com uma tablet real no Windows. O driver do Windows da Huion
não foi baixado: a página não dá links diretos.

Wacom: o driver X11 `xf86-input-wacom` 1.2.3 (verificado nas fontes) rotula os eixos igual — «Abs
Pressure», «Abs Tilt X/Y», e a rotação da Art Pen e a roda «Abs Rotation Z» e «Abs Wheel», que o
GrazySAI também lê. Os drivers do Windows da Wacom, Huion e Gaomon só são baixados de páginas de
seleção de modelo sem links diretos, por isso não foram analisados.

## Modelos verificados

| Modelo | Sistema | Método | O que foi verificado |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux (X11, XWayland) | XInput 2 | pressão, extremidade traseira da caneta |
| Caneta virtual (`PAINT_VIRTUAL_PEN`) | Linux, Windows (Wine) | Windows Ink | pressão, toques, borracha |
| — | Windows sob Wine, sem tablet | WinTab | inicia; sem tablet fica no Windows Ink; WinTab ainda não testado com uma tablet real |

Os outros modelos — por relatos: escrevam em [Issues](https://github.com/grazyping/GrazySAI/issues)
qual modelo e o que a barra de estado mostra.

## Fontes

- Huion: [pressão não funciona num aplicativo](https://support.huion.com/en/support/solutions/articles/44002618549), [configurações do driver V15](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita: [WinTab e Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Kernel do Linux: [XP-Pen Artist 24 Pro no 6.19](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro), [acréscimos UC-Logic no 5.1](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions), [XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L), [DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)