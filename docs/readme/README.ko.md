# GrazySAI

[English](../../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [Português](README.pt.md) | [日本語](README.ja.md) | [中文](README.zh.md) | **한국어**

**PaintTool SAI 2를 모델로 한 느낌과 브러시 엔진을 갖춘 무료 드로잉·애니메이션 프로그램.** Windows, Linux, FreeBSD, Android에서 동작하며 그래픽 태블릿을 지원합니다. `.sai2` 파일을 열고 PaintTool SAI 1의 `.sai` 파일도 읽을 수 있습니다. 버전 1.5.3.

![GrazySAI: 내비게이터, 컬러 휠, 레이어, 도구가 있는 드로잉 창](../screenshot.png)

## 1분 만에 사용해 보기

1. [**Releases**](https://github.com/grazyping/GrazySAI/releases/latest) 페이지에서 운영체제에 맞는 파일을 선택하세요.
2. 컴퓨터에서는 압축을 풀고 프로그램을 실행하세요. Android에서는 서명된 APK를 설치하세요.
   - **Android 10+ (ARM64)** — [`GrazySAI-1.5.3-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.3/GrazySAI-1.5.3-android-arm64-signed.apk)
   - **Windows**: `GrazySAI-…-windows-x86_64.zip` → `GrazySAI.exe` (Windows 7과 8은 전용 파일이 있습니다).
   - **Linux**: `GrazySAI-…-linux-x86_64.tar.gz` → `./GrazySAI` · [AppImage](https://github.com/grazyping/GrazySAI/releases/download/v1.5.3/GrazySAI-1.5.3-x86_64.AppImage) · [Flatpak](https://github.com/grazyping/GrazySAI/releases/download/v1.5.3/GrazySAI-1.5.3-x86_64.flatpak).
   - **FreeBSD**: `.pkg` 패키지 또는 파일.
3. **컴퓨터** — 드로잉하세요. 드로잉 파일을 열려면 파일을 창으로 드래그하세요.

프로그램은 GitHub에서 자동으로 업데이트됩니다: 새 버전이 나오면 메뉴바에 조용한 알림이 표시됩니다. 인터페이스는 10개 언어를 지원하며 사용자의 언어를 자동으로 선택합니다.

## 할 수 있는 일

**드로잉**
- SAI와 동일하게 동작하는 브러시: 연필, 에어브러시, 브러시, 수채화, 마커, 지우개. 캔버스와 물감을 섞습니다: 섞기, 묽게하기, 지속. 부드러운 선을 위한 손떨림 보정.
- 폴더, 클리핑, 마스크, 28가지 색 혼합 모드, 용지 질감, 레이어 효과(Fringe, Binary Color), 레이어 스타일(선, 그림자, 빛)을 갖춘 레이어.
- 선택(사각형, 올가미, 매직 완드), 변형, 물통, 필터, 자(선, 타원), 곡선과 도형을 선 레이어로, 텍스트 레이어.
- 고유한 모양과 질감을 가진 브러시 라이브러리. SAI 2, Photoshop, Krita, Clip Studio의 브러시를 가져올 수 있습니다.**브러시 스튜디오**(`GrazySAI-Studio`)라는 별도 프로그램이 브러시와 플러그인 설계를 도와줍니다.

**애니메이션**
- 타임라인: 애니메이션 폴더와 셀, 어니언 스킨, 재생, GIF·APNG·PNG 프레임·MP4로 내보내기.
- After Effects 같은**퍼펫** 애니메이션: 이미지를 핀으로 고정하고 드래그하면 메시 전체가 따라옵니다. 핀은 타임라인에 키를 받을 수 있습니다.

**3D 작업**
- glTF, VRM, OBJ, FBX, PMX, COLLADA 모델의 3D 레이어. 포즈, 카메라, 트레이싱용 선 변환을 제공합니다.

**창을 나답게**
- Clip Studio처럼 도킹되는 패널(«창 → 도킹 패널»), 작업 공간, 명령 검색(Ctrl+Shift+P), 빠른 접근 모음, 사용자 정의 단축키와 펜 버튼, 자동 동작(명령 순서를 기록하고 버튼으로 재생).

**파일 주고받기**
- PaintTool SAI 1의 `.sai` 파일을 읽습니다. `.sai2`(오래된 SAI 2 파일 포함), 레이어가 있는 PSD와 PSB, OpenRaster, PNG, JPEG, WebP, TIFF, BMP, TGA, QOI를 읽고 씁니다.
- Clip Studio Paint의 `.clip` 파일을 엽니다: 래스터 레이어와 폴더는 편집 가능하게 유지; 삽입된 3D 모델은 편집 가능한 숨김 3D 레이어로 변환; 디코딩할 수 없는 래스터 이외 개체는 삽입된 미리보기를 사용. 변경 사항은 `.sai2`, PSD, OpenRaster로 저장할 수 있습니다.
- **GrazySAI Convert**(`GrazySAI-Convert`)는 이미지와 3D 모델 일괄을 한 형식에서 다른 형식으로 변환합니다. 삽입된 `.clip` 3D 모델의 OBJ나 GLB로 변환도 포함합니다.

**태블릿**: 펜의 압력, 기울기, 회전은 Linux(XInput 2)와 Windows(Windows Ink, WinTab)에서 동작합니다. 하드웨어 없이 시도할 수 있도록 가상 펜과 가상 태블릿이 함께 제공됩니다.

## 더 알아보기

- [**사용 설명서**](../i18n/manual.ko.md)
- [**로드맵**](../roadmap/ROADMAP.ko.md) · [Milestones](https://github.com/grazyping/GrazySAI/milestones)
- 버그를 발견했거나 원하는 기능이 있나요? [issue](https://github.com/grazyping/GrazySAI/issues)를 열어주세요. 간단한 설명과, 가능하면 문제를 보여주는 파일이 있으면 도움이 됩니다.
- 번역은 `crates/paint-app/lang/` 안의 평문 파일입니다(아래 참조).

`docs/` 안의 기술 문서(파일 형식, 알고리즘)는 러시아어로 쓰여 있습니다.

## 소스에서 빌드

```bash
cargo build --release -p paint-app      # 에디터: target/release/GrazySAI [file.sai2]
cargo build --release -p paint-studio   # 브러시 스튜디오
cargo build --release -p paint-convert  # 변환기
cargo build --release -p paint-cli      # 명령줄: 비교, 렌더링, .sai2 검증
cargo test --workspace --release
```

Linux에서 Windows용 빌드: 타깃 `x86_64-pc-windows-gnullvm`, 링커는 llvm-mingw(경로는 `.cargo/config.toml` — 시스템에 맞게 설정하세요).

작성자의 샘플 파일을 사용하는 테스트는 `~/SAI2`(또는 `SAI2_SAMPLES`)를 찾습니다; 파일이 없으면 해당 테스트는 건너뜁니다.

## 번역

각 언어는 `crates/paint-app/lang/<code>.txt`라는 평문 파일이며, 줄 형식은 `러시아어 원문 = 번역`입니다; `{0}`, `{1}`는 프로그램이 삽입하는 값입니다. 테스트 `every_key_is_translated`(`cargo test -p paint-app`)는 인터페이스의 각 문자열이 모든 파일에 번역을 가지고 있는지 확인합니다. 수정이나 새 언어 추가는 pull request로 환영합니다.

## 프로젝트 구성

| 디렉터리 | 내용 |
|---|---|
| `crates/paint-core` | 픽셀, 타일, 레이어, 섞기, 브러시 엔진, 선, 벡터 도형, 리샘플링, 애니메이션, 퍼펫 |
| `crates/paint-formats` | `.sai2`, PSD, OpenRaster, 이미지 읽기/쓰기; 공유 형식 표 |
| `crates/paint-app` | 에디터 창(egui), `lang/` 안의 번역 |
| `crates/paint-3d` | 3D 모델: 읽기, 포즈, 렌더링, GLB와 OBJ로 쓰기 |
| `crates/paint-studio` | 브러시와 플러그인의 스튜디오 |
| `crates/paint-convert` | 일괄 변환기 |
| `crates/paint-cli` | 참조 프로그램과 비교용 명령줄 |
| `crates/pen-test` | 펜 이벤트 기록(Windows Ink, WinTab, XInput 2) |
| `crates/virtual-tablet` | `/dev/uinput`를 통한 가상 태블릿(Linux) |
| `docs/` | 계획, `.sai2` 형식, 프로그램의 원리(우리말로), 비교, 인터페이스 |
| `tools/` | 릴리스, 가상 화면에서의 체크, 가상 펜 |

## 이름과 라이선스

버전 0.8.42까지 GrazySAI는 **SOsai**라고 불렸습니다. SOsai의 마지막 호환 파일은 [GrazySAI의 새로운 릴리스](https://github.com/grazyping/GrazySAI/releases/latest)로 이어집니다; 향후 버전은 GrazySAI 이름만 사용합니다.

MIT — [LICENSE](../../LICENSE) 참조. GrazySAI는 독립 프로젝트로, PaintTool SAI의 작가인 SYSTEMAX Software Development와 제휴하지 않습니다; SAI와 PaintTool SAI의 명칭은 그 소유자에게 있습니다. 코드는 프로그램에서 관찰된 동작과 파일 형식에 기반해 처음부터 작성되었습니다; 이 저장소에 PaintTool SAI의 코드는 없습니다.