<div align="center">

<img src="./public/logo.svg" height="64" alt="JigSmith logo" />

# JigSmith

**PCB 3D 모델에서 3D 프린트 가능한 스루홀 납땜 지그를 생성**
*STEP 어셈블리 분석 · 실제 B-rep 불리언 · three.js 실시간 미리보기 · 클라우드 없음*

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [🐛 Issues](https://github.com/kxgx/jigsmith/issues) · [📝 Releases](https://github.com/kxgx/jigsmith/releases) · [📄 라이선스](./LICENSE)

[![CI](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml/badge.svg)](https://github.com/kxgx/jigsmith/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-3E7D62.svg)](./LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB.svg)](https://tauri.app)
[![Vue 3](https://img.shields.io/badge/Vue-3-42b883.svg)](https://vuejs.org)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584.svg)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-3E7D62)](#-빠른-시작)

</div>

---

## 📌 개요

JigSmith는 **PCB의 3D STEP 모델에서 스루홀(THT) 납땜 지그를 생성하는** 데스크톱
도구입니다. 보드의 3D 모델을 끌어다 놓으면 부품면이 아래로, 납땜면이 위로 향하고 보드
표면이 지그 상면과 같은 높이가 되는 베이스를 얻습니다.

문제는 분명합니다. 수작업 납땜이 번거로운 이유는 납땜 자체가 아니라 **보드가 평평하게
놓이지 않고 누르면 들뜨는 것**입니다. 아래에 있는 부품이 받치기 때문입니다. CAD에서 수백
개의 부품을 하나씩 불리언 컷하는 것은 느리고 언더컷도 생깁니다. JigSmith는 판단을
바꿉니다:

- **THT 부품**(핀이 보드를 관통하거나 부품 아래에 보드 구멍이 있음) → 정확하게: 부품마다
  밀착 포켓 하나, 포켓 바닥에서 부품 최저점까지 0.4 mm 여유;
- **SMD 부품**(나머지) → 정밀할 필요 없음: 같은 층에서 병합 간격보다 가까운 것들은 큰
  포켓으로 합칩니다. 불리언 연산이 줄고, 보드를 내려놓기도 쉬워집니다(수직 벽, 언더컷 없음).

부품 70개 보드에서 **약 2초**(STEP 파싱 0.25 s + 불리언과 메시 1.7 s)에 슬라이서로 넘길
수 있는 STL을 출력합니다.

> JigSmith는 [Mason](https://github.com/NingZiXi/mason)(MIT)의 개조판입니다. Tauri 2 +
> Vue 3 셸은 그대로 두고, Python 기반 "스텐실 / 트레이" 기하 엔진을
> **[solidcore](https://github.com/tangency-labs/solidcore)**(SolidCraft가 쓰는 B-rep
> 커널, NVIDIA SMLib의 Rust 포팅)로 교체해 실제 불리언 연산을 합니다.

## ✨ 기능

### THT 정밀 포켓

- THT 부품 자동 판별: **핀이 보드를 관통**(부품 바운딩 박스가 보드 면을 가로지름)하거나
  **부품 투영 범위 안에 보드 구멍이 있음**, 둘 중 하나면 THT로 처리;
- THT 부품마다 독립 포켓, 한쪽 여유 기본 **0.15 mm**, 포켓 바닥에서 부품 최저점까지
  **0.40 mm**;
- 포켓 바닥 Z는 **0.5 mm 단위**로 올림해, 0.1 mm 단차가 표면을 어지럽히지 않게 합니다.

### SMD 병합 포켓

- 같은 층("SMD 단일 레벨" 켜짐이면 모든 SMD가 같은 바닥)에서 가장자리 간격이
  **1.0 mm**보다 가까운 SMD 포켓을 병합;
- 병합 포켓에는 크기 상한(기본 **12 mm**)이 있어 긴 홈이 되지 않습니다;
- "SMD 단일 레벨"을 끄면 높이별로 묶어 각 묶음마다 바닥을 깎습니다. 높이 차가 큰 보드에
  적합합니다.

### 실제 B-rep 커널

- 플레이트와 각 포켓은 `solidcore` 박스이며 `boolean_difference`로 실제 불리언 컷을 하고,
  `TessPlan::welded`로 **단일 닫힌 셸**로 용접해 내보냅니다(단위 테스트가 "모든 모서리가
  정확히 두 삼각형에 공유됨"을 검증, `kernel.rs` 참고);
- 포켓 박스는 먼저 플레이트로 클리핑하고 퇴화·범위 밖은 버립니다. 커널이 거부한 포켓은
  안내에 남기고 이후 컷을 멈추며, 깨진 형상을 조용히 내보내지 않습니다;
- 의존성은 `solidcore`의 특정 리비전에 고정되어 있어 한 번 빌드하면 오프라인으로 동작합니다.

### UI와 엔지니어링

- 3단계: **STEP 드롭 → 파라미터 조정 → 생성 / 내보내기**. 분석 후 초록/주황 박스로 THT와
  SMD 분포를 먼저 확인한 뒤 솔리드를 생성;
- three.js 실시간 미리보기, 그리드와 축은 부품 바닥면(Z = 0)에 정렬;
- 시작 실패를 조용히 넘기지 않습니다: 로그를 exe 옆(다음 `%TEMP%`, `%LOCALAPPDATA%`)에
  쓰고, 실패 시 네이티브 메시지 박스를 띄웁니다;
- WebView2 데이터 폴더 3단계 대체(`%LOCALAPPDATA%` → `%TEMP%` → exe 옆
  `JigSmithData`), 제한된 토큰에서도 시작;
- 모든 파라미터 조정 가능: 여유, 깊이 여유, 단차, 병합 간격, 병합 상한, 림, 외곽 모서리
  반경(0 = 직각), 바닥 두께, 플레이트 두께, 보드 노치.

## 🖼️ 화면

![JigSmith 화면](docs/gui.png)

왼쪽은 소스 모델·파라미터·동작, 오른쪽은 three.js 뷰포트. 상태 표시줄에 "THT 부품 →
정밀 포켓 / SMD 부품 → 병합 포켓 / 삼각형 수"가 표시됩니다.

## 🛠️ 빠른 시작

### 요구 사항

| 의존성 | 버전 | 비고 |
|---|---|---|
| Rust | ≥ 1.100 | stable, Windows는 MSVC 툴체인 |
| Node.js | ≥ 22 | 프런트엔드 빌드 |
| WebView2 | 설치됨 | Windows 10/11은 보통 기본 포함 |

### 개발 모드

```bash
npm ci
npm run tauri dev
```

### 패키징

```bash
npm run tauri build                 # 설치 프로그램 + exe
npm run tauri build -- --no-bundle  # exe만
```

> 첫 빌드는 10–20분(`solidcore`는 완전한 B-rep 커널). 이후 증분 빌드는 빠릅니다. Windows
> 에서 서명되지 않은 exe는 SmartScreen의 "알 수 없는 게시자"를 띄웁니다. 개발 PC에서는
> `scripts/sign-local.ps1`로 자체 서명하세요(다시 빌드할 때마다 필요).

### 명령행(창 없이)

```bash
cd src-tauri
cargo run --release --example report -- "board.step"                 # 분석 보고서
cargo run --release --example report -- "board.step" --jig out.stl   # 지그 STL
```

## 📖 사용 흐름

1. **먼저 부품을 꽂습니다**: 작업대에서 THT 부품을 모두 보드에 삽입;
2. JigSmith를 열고 보드의 3D STEP 모델을 선택(또는 드롭);
3. 분석 결과 확인: 보드 크기, 솔리드 수, 부품 수, THT/SMD 수, 구멍 수;
4. 필요하면 파라미터 조정(기본값은 1.6 mm 보드 대부분에 맞음);
5. "생성"을 누르고 뷰포트에서 포켓을 확인한 뒤 "STL 내보내기";
6. 보드를 뒤집어 위치 결정 포켓에 맞춰 내려놓기 — 보드 면이 지그 상면과 동일;
7. 핀을 하나씩 납땜하고, 마지막에 양쪽 노치에서 보드를 들어냅니다.

## 🏗️ 아키텍처

```
STEP 파일
  │  tht/step.rs           최소 ISO-10303-21 파서: 엔티티 표 + 참조 순회, 바운딩 박스만
  │  tht/step_assembly.rs  어셈블리 트리: NEXT_ASSEMBLY_USAGE_OCCURRENCE + ITEM_DEFINED_TRANSFORMATION
  │  tht/recipe.rs         부품 그룹화, THT/SMD 판정, 포켓 병합, 플레이트 두께
  │  tht/kernel.rs         플레이트 − N개 포켓 = Brep(solidcore boolean_difference) → 용접 메시
  │  tht/mod.rs            Tauri 명령, STEP 캐시, 미리보기 출력(제한 토큰 시 대체 경로)
  ▼
STL
```

### 주요 파일

| 파일 | 역할 |
|---|---|
| `src-tauri/src/tht/step.rs` | STEP 읽기: 엔티티 표, 참조 순회, 바운딩 박스 |
| `src-tauri/src/tht/step_assembly.rs` | 어셈블리 변환과 인스턴스 그룹화 |
| `src-tauri/src/tht/recipe.rs` | 지그 레시피: 어떤 부품에 정밀 포켓, 무엇을 병합, 플레이트 두께 |
| `src-tauri/src/tht/kernel.rs` | solidcore 불리언 + 삼각화 + 용접 |
| `src-tauri/src/lib.rs` | 시작, 크래시 로그, 창과 WebView2 데이터 폴더 |
| `src/App.vue` | 메인 화면과 흐름 |
| `src/components/StlViewer.vue` | three.js 미리보기(그리드, 축, 카메라) |

## 🧪 테스트

```bash
cd src-tauri
cargo test --release --lib     # 단위 테스트 28개: 파서 상한, 경로 검증, 파라미터, 레시피, 불리언, 닫힌 셸
npm run build                  # 프런트엔드 빌드(vite)
```

## 📁 구성

```
jigsmith/
├─ src/                   Vue 3 UI(App.vue, components/, api.ts, i18n.ts)
├─ src-tauri/
│  ├─ src/lib.rs          시작, 로깅, 창
│  ├─ src/tht/            지그 엔진(STEP → 레시피 → solidcore → STL)
│  ├─ examples/report.rs  CLI 예제
│  └─ tauri.conf.json     창, 번들, asset 프로토콜 스코프
├─ docs/                  스크린샷과 예제 지그
├─ scripts/               로컬 서명 스크립트
└─ public/, index.html    프런트엔드 진입점
```

## ❓ FAQ

**더블클릭해도 창이 뜨지 않습니다.**
exe 옆의 `jigsmith-startup.log`(다음 `%TEMP%\jigsmith-startup.log`)를 확인하세요. 로그조차
없다면 SmartScreen이나 백신이 프로세스 생성 전에 막은 것입니다. "추가 정보 → 실행"을
선택하거나 `scripts/sign-local.ps1`을 실행하세요.

**"알 수 없는 게시자 / 알 수 없는 서명"이 뜹니다.**
코드 서명이 없습니다. Windows는 평판이 없는 새 빌드를 매번 막습니다. 로컬에서는
`scripts/sign-local.ps1`, 공개 릴리스에는 OV/EV 인증서가 필요합니다.

**포켓이 부품보다 한 바퀴 큽니다.**
바운딩 박스 + 한쪽 여유의 결과입니다. THT는 기본 0.15 mm, 병합 SMD는 0.35 mm이며 둘 다
파라미터로 바꿀 수 있습니다.

**이형 보드(노치·둥근 모서리)가 흔들리나요?**
위치 결정 포켓은 보드 **바운딩 박스**(+0.25 mm)로 열기 때문에 약간의 여유가 남습니다.
정밀도가 필요하면 다웰 핀을 추가하세요.

**부품면 판정이 반대로 나옵니다.**
파라미터의 "부품면"을 "부품이 위 / 아래"로 강제할 수 있습니다. 자동 모드는 부품 바운딩
박스 중심의 다수결입니다.

**양면 보드는 지원하나요?**
현재는 단면 지그입니다. 아래를 향한 면만 처리하고, 반대 면 부품은 안내에 개수로
표시됩니다.

## ⚠️ 알려진 한계

- 위치 결정 포켓이 바운딩 박스 기준이라 이형 보드는 여유가 남습니다;
- SMD 병합이 바운딩 박스 기준이라 대형 부품(모듈, 커넥터) 주변은 여백이 큽니다;
- STEP은 **어셈블리**여야 합니다(EasyEDA/JLCPCB, Altium, KiCad의 3D 내보내기 모두 해당).
  부품은 AABB 근사(회전 부품은 조금 큼), 인치/미터 단위 파일은 거부합니다;
- 출력은 STL뿐입니다. `solidcore`는 STEP도 쓸 수 있으므로
  `solidcore-step-export`를 연결하면 추가할 수 있습니다.

## 📄 라이선스

[MIT](./LICENSE). 데스크톱 셸, 빌드 체인, 아이콘은
[Mason](https://github.com/NingZiXi/mason)(MIT), 기하 커널은
[solidcore](https://github.com/tangency-labs/solidcore)(Apache-2.0)에서 왔습니다. 제3자
고지는 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md).

## 🙏 감사의 말

- [Mason](https://github.com/NingZiXi/mason) — 데스크톱 셸과 빌드 체인;
- 앱 아이콘은 `public/logo.svg`에서 생성;
- [solidcore](https://github.com/tangency-labs/solidcore) — B-rep 커널(NVIDIA SMLib의
  Rust 포팅, Apache-2.0);
- [Tauri](https://tauri.app), [Vue 3](https://vuejs.org),
  [Element Plus](https://element-plus.org), [three.js](https://threejs.org).

<div align="center">

이 도구로 몇 시간을 아꼈다면 ⭐를 남겨 주세요.

</div>
