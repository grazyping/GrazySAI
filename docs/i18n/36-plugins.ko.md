# GrazySAI 플러그인 작성 방법

[English](36-plugins.en.md) | [Русский](../36-plugins.md) | [Українська](36-plugins.uk.md) | [Deutsch](36-plugins.de.md) | [Français](36-plugins.fr.md) | [Español](36-plugins.es.md) | [Português](36-plugins.pt.md) | [日本語](36-plugins.ja.md) | [中文](36-plugins.zh.md) | **한국어**

플러그인은 **Luau** 언어(Lua의 한 종류)로 작성하는 작은 프로그램으로, «플러그인» 메뉴에
명령을 추가하고 열린 그림을 바꿉니다. 어떤 텍스트 편집기로든 작성할 수 있고, 컴파일러는
필요 없습니다. 예제는 [`plugins/examples/`](../../plugins/examples/) 폴더에 있습니다.

가장 실용적인 것은 작업실 **GrazySAI Studio**(«플러그인» 탭)에서 플러그인을 작성하는 것:
템플릿, 샘플 그림에서의 시험(줄별 오류와 함께), «GrazySAI로 내보내기» 버튼 — 플러그인이
열린 그림의 메뉴에 즉시 나타납니다. 아래는 같은 것을 수동으로 하는 방법입니다.

## Android · 1.5.1

플러그인 브라우저에서는 Android 시스템 파일 선택기(SAF)로 파일을 가져오거나 내보낼 수 있습니다. 내장 클립보드로 폴더 간에 파일을 복사할 수 있습니다. 앱의 비공개 캐시를 지우기 전에 필요한 파일을 내보내세요.

## 10분 만에 첫 번째 플러그인

1. 파일이 두 개인 폴더를 만듭니다.

   `plugin.txt`:

   ```
   id=myname.brighten
   name=밝게
   version=1.0
   author=나
   description=레이어를 더 밝게 만듭니다.
   api=1
   command.0.menu=내/밝게
   command.0.function=brighten
   command.0.param.0=amount slider 0 100 1 30 강도, %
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

2. 두 파일을 zip으로 압축하고(폴더는 넣지 않고) 이름을 `batke.gsplugin`으로 바꿉니다.
3. GrazySAI에서: «열기»로 이 파일을(또는 창으로 끌어다 놓기) → «설치».
4. «플러그인 → 내 → 밝게» — «강도, %» 슬라이더가 있는 창이 열리고, «확인».

코드 오류는 상태 표시줄과 «플러그인 → 플러그인 관리…» 창에 줄 번호와 함께 표시됩니다. 예를 들어
`myname.brighten/main.lua:3: attempt to index nil`.

## `plugin.txt`

줄마다 `키=값` 텍스트이며, `#`로 시작하는 줄은 설명입니다.

| 키 | 무엇인지 |
|---|---|
| `id` | 라틴 문자, 숫자, `._-`로 된 플러그인 이름, «제작자.플러그인» 형식이 가장 좋음; 새 버전을 설치할 때 이 것으로 플러그인이 교체됨 |
| `name`, `version`, `author`, `description` | 설치 시와 «플러그인» 창에 표시됨 |
| `api` | API 버전(현재 `1`); 더 높은 버전의 플러그인은 오래된 프로그램을 시작하지 않음 |
| `command.N.menu` | «플러그인» 메뉴에서의 경로: `하위 메뉴/명령`(다른 플러그인의 같은 하위 메뉴의 명령 — 모임) |
| `command.N.function` | 명령을 실행하는 `main.lua`의 함수 이름 |
| `command.N.param.M` | 매개변수 창의 필드(아래 참조); 필드가 없으면 명령이 즉시 실행됨 |

명령은 0부터 번호가 매겨집니다(64까지), 필드도 0부터(32까지).

필드:

| 종류 | 입력 | 함수에서의 값 |
|---|---|---|
| 슬라이더 | `id slider 최소 최대 단계 기본 레이블` | 숫자(단계 1 — 정수) |
| 확인란 | `id check 0_또는_1 레이블` | `0` 또는 `1` |
| 선택 | `id choice 번호 옵션1\|옵션2\|… 레이블` | 0부터인 옵션 번호 |

함수는 값의 테이블을 받습니다: `p.amount`, `p.mode` …

## API

플러그인은 다음 함수와 Luau 표준 라이브러리의 안전한 부분(`math`, `string`, `table`,
`utf8`, `bit32`)만 볼 수 있습니다. 색상은 0..255 숫자, 투명도 사전 곱셈 아님; 좌표는 캔버스
픽셀, (0, 0) — 왼쪽 위.

| 함수 |무엇을 하는가 |
|---|---|
| `canvas.width()`, `canvas.height()` | 캔버스 크기 |
| `canvas.get(x, y)` → `r, g, b, a` | 현재 레이어의 점(밖은 — 0, 0, 0, 0) |
| `canvas.set(x, y, r, g, b[, a])` | 점 하나를 놓음(a 기본 255); 소수는 반올림, 남는 것은 0..255로 잘림 |
| `canvas.map(f[, x0, y0, x1, y1])` | 테두리의 각 점에 `f(r, g, b, a, x, y)`를 호출하고, 그것이 돌려준 것(`r, g, b[, a]`)을 씀; 테두리 기본 — 선택 영역, 없으면 — 캔버스 전체. 점별 `get`/`set`보다 빠름 |
| `canvas.selection()` → `x0, y0, x1, y1` 또는 `nil` | 선택 영역의 테두리(오른쪽과 아래 끝은 포함하지 않음) |
| `canvas.selected(x, y)` → 0..1 | 점이 선택된 정도(선택이 없으면 — 1) |
| `canvas.bounds()` → `x0, y0, x1, y1` 또는 `nil` | 레이어에서 빔이 아닌 점들의 테두리 |
| `canvas.new_layer([이름])` | 현재 레이어 위의 새 레이어; 그 후 `get`/`set`/`map`이 그것에 동작함 |
| `color.get()` → `r, g, b` | 주 색 |
| `color.set(r, g, b)` | 주 색을 변경함 |
| `log(…)` | «플러그인» 창 로그의 한 줄(실행당 최대 1000줄) |

플러그인은 현재 레이어에서 동작하며, 그것이 일반 레이어이면(폴더도 외곽선 레이어도 아님).

## 자기 붓 다이내믹

플러그인은 붓에 자기 다이내믹을 줄 수 있습니다 — 붓터치가 찍힐 때마다 호출되는 함수.
`plugin.txt`에서:

```
dynamics.0.name=떨림
dynamics.0.function=jitter
```

`main.lua`에서:

```lua
function jitter(i)
  return { size = 0.6 + i.random * 0.6, angle = (i.random2 - 0.5) * 120, scatter = (i.random - 0.5) * 0.8 }
end
```

| 입력(`i.…`) | 무엇인지 |
|---|---|
| `pressure` | 압력 0..1 |
| `speed` | 입력 이벤트 하나당 붓끝이 지나간 거리, px |
| `direction` | 붓터치 방향 0..1(0 — 오른쪽, 0,25 — 아래) |
| `distance` | 붓터치 시작부터 지나간 거리, px |
| `random`, `random2` | 찍힐 때마다의 임의의 수 0..1 두 개(붓터치는 똑같이 반복됨) |

| 출력 | 무엇인지 |
|---|---|
| `size`, `density`, `ratio` | 찍힘의 크기, 밀도, 두께의 승수 |
| `angle` | 찍힘의 회전, 도 |
| `scatter` | 붓터리에 수직으로 밀림, 지름의 분수만큼(부호 있음) |

답에 없는 것은 변하지 않습니다. 다이내믹 고르기: 붓 설정 → «다이내믹» → «플러그인에서»
(그림 프로그램과 작업실 모두); 선택은 붓에 저장되고(`brush.txt`의 `dyn_plugin=id/이름`)
«입력 → 곡선 → 매개변수» 연결 위에서 동작함. 패키지에는 다이내믹만, 명령 없이 있을 수도
있음. 호출은 마이크초의 일부 시간만 씀; 붓터치당 — 격리 영역의 자기 인스턴스(최대 10초와 64 MB);
오류 후 다이내믹은 붓터치가 끝날 때까지 꺼지고, 오류 — 상태 표시줄과 로그에.

## 플러그인은 무엇을 할 수 없는가

코드는 격리 영역에서 실행됨:

- 파일, 네트워크, 시스템, 다른 프로그램에 대한 접근이 없음(`io`, `os`, `debug`, `require`,
  `dofile`, `load` 없음);
- 공용 테이블(`math`, `string` …)은 읽기 전용;
- 메모리 — 최대 256 MB, 시간 — 최대 60초, 그 후 플러그인이 멈춤;
- 각 실행 — 백지부터: 플러그인은 실행 사이에 아무것도 저장하지 않음.

플러그인이 그림에 한 모든 것은 실행 취소됨(«편집 → 실행 취소»): 각 레이어의 변경 — 한 단계로,
새 레이어 — 한 단계 더로.

## 속도

Luau는 인터프리터 언어입니다: `canvas.map`으로 초당 약 백만 점. 큰 캔버스 전체에 대한 필터는
몇 초가 걸림; 무거운 필터는 WebAssembly로 작성함(아래).

## WebAssembly 필터

각 점을 다루기 위해(흐림, 컨볼루션, 자기 효과) 명령은 WebAssembly 모듈이 될 수 있습니다 —
Rust, C, Zig 등에서 컴파일됩니다. 프로그램은 영역(선택 또는 캔버스 전체)을 256×256의
타일로 잘라, 여러 스레드에서 동시에 처리하고, 선택에 따라 결과를 원본과 섞음. Rust 소스가
있는 예제 — [`plugins/examples/wasm-blur/`](../../plugins/examples/wasm-blur/)(흐림 1200×900 —
약 0,2초).

`plugin.txt`에서:

```
command.0.menu=내/흐림
command.0.function=blur        # 모듈의 함수 이름
command.0.wasm=filter.wasm     # 패키지의 모듈 파일
command.0.margin=32            # 타일 둘레의 여백(이웃 점), 0..64
command.0.param.0=radius slider 1 32 1 6 반경, px
```

모듈은 내보냄:

| 내보냄 |무엇을 하는가 |
|---|---|
| `memory` | 모듈의 메모리 |
| `gs_alloc(bytes: u32) -> u32` | 메모리를 할당함; 프로그램은 스레드당 한 번 호출하고 거기에 타일과 매개변수를 넣음 |
| `이름(픽셀: u32, 너비: u32, 높이: u32, 매개변수: u32, 수: u32)` | 타일을 제자리에서 처리: 8비트 RGBA, 사전 곱셈 없음, 줄별; 매개변수 — 명령 필드 순서의 f64 배열 |

타일은 캔버스에 있는 모든 쪽의 여백(`margin`)을 함께 받음; 돌아갈 때는 내부 부분만 가져감 —
그래서 이웃을 쓰는 필터도 이음새를 주지 않음. 모듈에는 임포트가 있으면 안 됨(프로그램 함수,
파일, 네트워크 없음), 메모리 — 최대 256 MB, 타일당 스텝 수는 제한됨: 루들에 빠진 모듈은 멈춤.

Rust 예제의 빌드:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/gs_blur.wasm filter.wasm
```

작업실에서: «플러그인» 탭 → «.wasm 추가…»(또는 `.wasm` 파일을 창으로 끌어다 놓기) — 모듈은
저장과 내보내기 때 패키지에 들어감; «▶ 샘플 그림에서 시험»은 WebAssembly 필터에도 동작함.

## 검증과 업데이트

- 플러그인은 설정 폴더 `plugins/`에 있음(«플러그인 → 플러그인 폴더 열기» 버튼).
- `plugins/dev/` 폴더의 패키지는 같은 `id`의 설치된 것을 교체하고, 마커 파일
  `plugins/dev/.changed`가 바뀔 때 즉시 받아들여짐; 작업실 GrazySAI Studio가 이렇게
  플러그인과 동작함.
- 새 버전: `version`을 올리고 패키지를 한 번 더 설치 — 이전 것을 교체함.