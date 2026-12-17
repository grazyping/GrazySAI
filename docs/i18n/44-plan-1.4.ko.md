# 1.4.0 플랜 — Clip Studio Paint에서

[English](44-plan-1.4.en.md) | [Русский](../44-plan-1.4.md) | [Українська](44-plan-1.4.uk.md) | [Deutsch](44-plan-1.4.de.md) | [Français](44-plan-1.4.fr.md) | [Español](44-plan-1.4.es.md) | [Português](44-plan-1.4.pt.md) | [日本語](44-plan-1.4.ja.md) | [中文](44-plan-1.4.zh.md) | **한국어**

작업 전 정보(2026년 10월): Clip Studio Paint(CSP) 및 다른 프로그램에서는 이것이 어떻게
되어 있는지, GrazySAI에는 이미 무엇이 있는지, 어떻게 만드는지. 이 섹션의 코드는 아직 없다.

## 1. Auto Actions

**CSP**에는 「Auto Actions」 팔레트(창)가 있다: 녹화 버튼, 단계, 정지; 더블클릭 또는
「시작」으로 실행, 선택한 단계에서 시작할 수 있다. 단계는 편집된다: 복사, 재배열, 삭제,
체크로 비활성화. 동작은 세트(폴더 같은 것)로 모이고, 세트는 Clip Studio Assets를 통해
공유된다. 메뉴 및 대화상자의 명령(필터, 레이어, 선택, 변환)이 기록된다; 캔버스에서
그리기, 도구 교체, 실행 취소 및 레이어 재배열은 기록되지 않는다. Photoshop의 「동작」
(Actions)과 비슷하다.

**우리 쪽:** 프로세스 녹화(`.gsrec`)는 각 그리기 단계를 영상을 위해 기록하지만, 명령은
기록하지 않는다; Lua 플러그인은 프로그램의 명령을 호출한다.

**만들기:** 메뉴의 각 명령에는 고유의 이름과 매개변수가 있다(플러그인이 보는 것과 동일);
기록은 「명령 + 대화상자 매개변수」의 목록을 세트 파일(텍스트, `.gsbrush`처럼)에 쓴다;
동작 팔레트는 세트, 체크, 「선택한 것에서 시작」을 갖춘다; 하나의 동작은 하나의 기록
항목이다(전체 실행 취소). 공유는 세트 파일로.

## 2. 레이어 스타일과 Gradient Map

**CSP:** 「Layer Property」: **가장자리**(지정된 두께와 색의 실선, 또는 「수채
가장자리」), **톤**(점 래스터), **레이어 색**(한 가지 색으로 재염색); 벡터 레이어와
폴더도 같다. **Gradient Map**은 보정 레이어: 아래 레이어의 색이 밝기에 따라 그라데이션으로
변환된다(노드 — 어두운 색에서 밝은 색까지); 그라데이션 세트, 더블클릭 편집, 레이어 마스킹이
있다; 「편집」에서도 같다 — 즉시, 되돌리지 않고. Photoshop에는 「레이어 스타일」(외곽선,
드롭 섀도, 내부 섀도, 글로우, 베벨, 색/그라데이션 중첩)과 「Gradient Map」 채우기 레이어가
있다.

**우리 쪽:** SAI와 같은 「레이어 효과」(텍스처와 효과), 마스킹, 블렌딩 모드, 「색조와
채도」 「밝기와 대비」 필터; 보정 레이어는 없다.

**만들기:** 보정 레이어(새 레이어 종류: 픽셀 대신 매개변수, 폴더에서 자신 아래에 있는
모든 것에 적용) — Gradient Map, 레벨, 곡선, 톤/채도; 레이어 스타일 — 레이어 위의 효과
목록, 합성 시 계산된다: 가장자리, 섀도, 글로우, 색 중첩, 톤. SAI 2017의 `.sai2`에는
이것이 없다 — 자체 블록(3D 레이어처럼)에 저장하고, 레이어 자체에 완성된 이미지를 써서 SAI가
결과를 보게 한다. PSD: 레이어 스타일과 Gradient Map은 네이티브 PSD 블록(`lfx2`, `grdm`)으로
읽고 쓸 수 있다.

## 3. 다른 프로그램에서 가져오기(3D)

**CSP**가 받는 것: 자체 형식 `cs3c`, `cs3o`, `cs3s`, 그리고 FBX, 6KT, 6KH(Shade), LWO, LWS
(LightWave), OBJ, GLB, glTF, VRM. **Cinema 4D**는 자체 형식 `.c4d`를 밖으로 내보내지
않지만 FBX, glTF, Alembic, COLLADA(1.4/1.5), OBJ, USD를 저장한다 — C4D에서 우리까지의
길: **FBX 또는 glTF**. Blender, Maya, 3ds Max, Houdini, ZBrush, Daz Studio, VRoid, MMD도
같다(PMX — Blender 경유).

**우리 쪽:** glTF/GLB 및 OBJ(스켈레톤, 포즈, 모프, 텍스처); 1.4.0에 FBX(ufbx), VRM, PMX,
COLLADA가 추가된다.

**무엇을 추가할까(유용성의 순):**
1. **FBX** — 주요 교환 형식(C4D, Maya, Max, Mixamo, Daz). 리더: ufbx 라이브러리(C, 두
   개의 파일, MIT/공용 도메인 라이선스; Rust 바인딩 `ufbx`가 있다).
2. **VRM** — 확장이 붙은 glTF(VRoid, 아바타): 스켈레톤은 이미 읽을 수 있고, VRM 뼈 이름,
   얼굴 표정(blend shapes), MToon 재료를 추가 — 단순한 형태로.
3. **COLLADA(`.dae`)** — XML, 오래된 패키지 및 SketchUp.
4. **USD/USDZ**, **Alembic** — 무거운 라이브러리(C++), 주로 애니메이션 및 캐시용; 나중에
   하고 glTF로 내보내기를 권한다.
5. **PMX**(MikuMikuDance) — 간단한 이진 형식, 많은 캐릭터 모델.

## 4. 자체 인터페이스 설정

**CSP:** 「Command Bar」(메뉴 및 도구 명령의 아이콘), 「Quick Access」(여러 세트, 라벨
붙음, 이동 가능), 작업 공간(팔레트 배치가 저장되고 바뀜), 모든 것을 위한 자체 키
조합(충돌 있음), 「수정 키」(각 도구에서 Shift/Ctrl/Alt/스페이스가 무엇을 하는지),
태블릿 측면 버튼 설정. **Krita:** 도킹 가능한 패널을 어떤 순서든, 작업 공간으로 저장,
도구 모음은 오른쪽 클릭으로 편집(순서, 라벨, 아이콘 크기), 명령 검색, 명령당 두 개의
조합, 「캔버스 입력」(펜 및 마우스 제스처). **Photoshop:** 작업 공간, 자체 메뉴(항목
숨기기, 색칠), 자체 도구 모음.

**우리 쪽:** 「단축키…」(자체 조합), 패널 배치(왼쪽/오른쪽, 개별 패널), 인터페이스
축척, 다크 테마, Lua 플러그인.

**만들기:** 작업 공간(이름 → 패널 배치와 표시, 크기, 테마); 「Quick Access」 패널에 임의의
명령(메뉴의 Phosphor 아이콘)과 여러 세트; 명령 검색(Ctrl+Shift+P처럼); 캔버스 제스처
설정(스페이스, 오른쪽 버튼, 펜 버튼이 무엇을 하는지); 펜 버튼 및 태블릿 키 — 명령을
할당한다(「태블릿」 섹션에서).

## 출처

- CSP: [Auto Actions](https://help.clip-studio.com/en-us/manual_en/720_preferences/Auto_Actions.htm), [Layer Property](https://help.clip-studio.com/en-us/manual_en/180_layers/Layer_properties.htm), [Gradient Map](https://www.clip-studio.com/site/gd_en/csp/userguide/csp_userguide/500_menu/500_menu_layer_shikichou_gradation.htm), [3D 가져오기](https://help.clip-studio.com/en-us/manual_en/660_3d/Importing_3D_Files.htm), [작업 공간](https://tips.clip-studio.com/en-us/articles/4626), [키 조합](https://tips.clip-studio.com/en-us/articles/5167)
- Cinema 4D: [교환 형식](https://help.maxon.net/c4d/en-us/)
- FBX: [Rust용 ufbx](https://docs.rs/crate/ufbx/0.11.0)
- Krita: [탐색 및 설정](https://docs.krita.org/Navigation)