# GrazySAI — 로드맵

[English](ROADMAP.en.md) | [Русский](../../ROADMAP.md) | [Українська](ROADMAP.uk.md) | [Deutsch](ROADMAP.de.md) | [Français](ROADMAP.fr.md) | [Español](ROADMAP.es.md) | [Português](ROADMAP.pt.md) | [日本語](ROADMAP.ja.md) | [中文](ROADMAP.zh.md) | **한국어**

전체 문서 · [English](ROADMAP.en.md) · [Русский](../../ROADMAP.md)

## 구현된 기능

- **1.0** — SAI 2의 기본 도구와 `.sai2` 형식 지원
- **1.1** — 2017년 이후 SAI 2에 추가된 기능
- **1.2** — SAI 2 스타일의 인터페이스
- **1.3** — 브러시 라이브러리, 3D 포즈 및 태블릿 지원
- **1.4** — 자동 동작, 레이어 스타일, 타임라인 및 퍼펫 애니메이션

- **1.5.0** — Android에서 펜과 터치 입력을 지원합니다. 선택, 채우기, 올가미, 그라데이션, 변형 속도를 높이고 큰 브러시와 수채화 획을 나누어 처리합니다. PNG 스프라이트 시트와 JSON 메타데이터 내보내기, AppImage 자동 업데이트, 10개 언어의 릴리스 노트를 지원합니다.
- **[1.5.1](https://github.com/grazyping/GrazySAI/releases/tag/v1.5.1)** — 모바일 도구 모음, 간소화된 메뉴, 슬라이드 패널, 손바닥 터치 방지, SAF를 통한 플러그인 가져오기를 추가했습니다. 여러 레이어를 한 번에 편집하고 글자 크기 프리셋과 문자 체계별 글꼴 그룹을 사용할 수 있습니다. 색상 아이콘, 확대 기준점, 획 끝 처리, 파일 복구도 개선했습니다.

## 남은 과제

- [#126](https://github.com/grazyping/GrazySAI/issues/126) — 펜에서 마우스로 전환할 때 커서가 튀는 현상, 확대 시 떨림, 필기 지연을 확인하고 있습니다.
- [#117](https://github.com/grazyping/GrazySAI/issues/117) — 큰 캔버스에서의 지연 및 펜 사용 중 마우스 포인터가 표시되는 문제
- [#118](https://github.com/grazyping/GrazySAI/issues/118) — Windows 11(Vulkan / DirectX 12)의 펜 입력 지연 및 브러시 세트 삭제 전 확인 기능
- 렌즈 효과, 중앙값 필터 및 회전의 GPU 가속
- 간결한 인터페이스에 대한 구체적인 의견과 가져오기에 실패하는 `.sut` 브러시 예시가 필요합니다.
- 이진 선화 도구에는 호환되는 저장 형식이 필요합니다. Wayland에서 직접 펜을 지원하려면 창 라이브러리의 지원이 필요합니다.

## 관련 안내서

- [2017년 이후 SAI 2에 추가된 기능: 분석과 계획](../i18n/41-sai2-after-2017.ko.md)
- [1.4.0 플랜 — Clip Studio Paint에서](../i18n/44-plan-1.4.ko.md)
- [사용 설명서](../i18n/manual.ko.md)

[Milestones](https://github.com/grazyping/GrazySAI/milestones) · [Issues](https://github.com/grazyping/GrazySAI/issues)
