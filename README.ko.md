# Pet Cursor for Windows — 슈나우저 에디션 (Rust)

[简体中文](README.md) | [English](README.en.md) | [日本語](README.ja.md) | **한국어**

Rust로 작성된 네이티브 Windows 바탕화면 펫 커서입니다(Win32 삼중 레이어드 투명 클릭 통과 창). 오리지널 **솔트&페퍼 미니어처 슈나우저** 3D 피규어풍 스티커 캐릭터, **14종 효과음(내장 11 + 생성 터그 SFX 3)**, **중공 터그 스네이크** 및 **구멍 공 / 테니스공** 다중 선택 장난감, **포물선 공놀이·공중 캐치**, **바탕화면 아이콘 상호작용**, **4개 국어 트레이 UI 및 설정 자동 저장**을 지원합니다.

> **감사 인사 및 원작 안내**: 본 프로젝트는 웹 작품 **Cat Cursor**에서 영감을 받았습니다. 원작자를 존중하여 공개판에는 오리지널 **슈나우저**만 포함되어 있으며(검은 고양이/치즈 고양이 프리셋 및 고양이 소리 제외), 원작의 귀여운 고양이 커서는 **Bitan Paul** 님의 공식 웹사이트 **[cat-cursor-xi.vercel.app](https://cat-cursor-xi.vercel.app/)** (X: [@bitan_builds](https://x.com/bitan_builds))에서 만나보실 수 있습니다.

## 동작 미리보기

### `v0.4.0` 신규 장난감: 중공 터그 스네이크 (2×2 실제 물리 데모)

![Pet Cursor 중공 터그 스네이크 4가지 플레이 데모](docs/assets/pet_cursor_snake_tug.gif)

### 8가지 동작 한눈에 보기 (2배 확대판)

![Pet Cursor 슈나우저 8가지 동작 2배 데모](docs/assets/pet_cursor_2x4.gif)

## 다운로드 및 설치 (Windows)

[Releases 페이지](https://github.com/awu5425/pet-cursor-win/releases)에서 `v0.4.0`을 받으실 수 있습니다:

- **설치 버전 (권장)**: `PetCursor-Setup-v0.4.0.exe` — 관리자 권한 불필요(Zero-UAC) 사용자별 설치. 시작 메뉴 바로가기(실행 / 커서 복원 / 제거), 선택형 바탕화면 바로가기 및 자동 실행 지원. 업그레이드·제거 시 이전 프로세스(구 `cat-cursor.exe` 포함)를 안전하게 종료하고 시스템 커서를 복원합니다.
- **포터블 ZIP**: `PetCursor-Portable-v0.4.0-win64.zip` — 압축 해제 후 즉시 실행 (`pet-cursor.exe`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, 실행/복원 `.bat` 스크립트 포함).
- **4개 국어 전환 및 설정 자동 저장**: 언어, 렌더링 스타일, 크기, 사운드, 커서 모드(회색 점 / 원래 시스템 커서 유지)를 트레이 메뉴에서 즉시 전환하고 `%APPDATA%\PetCursor\`에 자동 저장합니다(`lang.txt`, `style.txt`, `scale.txt`, `sound.txt`, `cursor.txt`).
- **트레이 원클릭 업데이트 확인**: 트레이 우클릭 → **업데이트 확인 (v0.4.0)**으로 백그라운드에서 GitHub Releases 최신 버전을 확인하고 설치 파일을 바로 다운로드·실행할 수 있습니다.

## 주요 특징 (`v0.4.0`)

### 신규 장난감, 물리 개선 및 입력 최적화
- **중공 터그 스네이크 (`v0.4.0`)**: 노랑/보라 50/50 빳빳한 중공 4마디 다이아몬드 간식 뱀(구멍 디테일, 빨간 갈래 혀, 노란 납작 스트랩, **소프트 입체 / 깔끔한 외곽선** 양쪽 지원) 및 터그 전용 효과음 3종 추가.
- **4가지 플레이**: 공중 흔들기·점프 물기(`TugWatch`/`TugLeap`) → 버티기 당기기 & 엎드린 앵커(`TugStand`/`TugSploot`) → 놓아주면 승리 흔들기(`TugShake`) → 던져 날리면 쫓아가 물어와 자연스럽게 옆으로 흔들며 반환(`FetchChase`~`FetchReturn`).
- **다중 장난감 메뉴 및 한 번에 정리 (`v0.4.0`)**: 트레이 장난감 하위 메뉴에서 구멍 공과 터그 스네이크를 개별 토글하거나 원클릭으로 모두 숨길 수 있습니다.
- **마우스 훅 격리 및 비동기 아이콘 스캔 (`v0.4.0`)**: 전역 `WH_KEYBOARD_LL`을 제거하고 `WH_MOUSE_LL`을 전용 스레드에 분리하여 IME/에디터 커서 간섭을 없앴습니다. 바탕화면 아이콘 스캔도 백그라운드 STA 스레드로 이동했습니다.
- **2가지 렌더링 스타일 실시간 전환 (`v0.3.3`)**: 트레이 우클릭 메뉴에서 **부드러운 입체 (3D)**와 **깔끔한 외곽선 (2D)** 스타일을 즉시 전환하고 트레이 아이콘도 함께 갱신합니다(`%APPDATA%\PetCursor\style.txt` 자동 저장, `--style soft|line` 지원).
- **화면 가장자리 이탈 방지 및 자연스러운 착석 (`v0.3.2`)**: 모니터별 화면 경계를 감지해 네 모서리·가장자리에서도 화면 밖으로 나가지 않습니다. 오른쪽 끝에서는 커서 왼쪽으로 대칭 이동하며, 상·하단과 코너에서는 반복 이동 없이 바로 앉기/수면으로 전환됩니다(다중 모니터 경계는 자연스럽게 통과).
- **API 제한 없는 업데이트 확인 (`v0.3.2`)**: GitHub 웹 `HEAD /releases/latest` 302 리다이렉트로 최신 태그를 확인하여 공용 VPN/프록시 환경의 REST API 60회/시간 제한을 피하며, 기존 API 폴백도 유지합니다.
- **4개 국어 트레이 UI (`v0.3.1`)**: 트레이 메뉴, 툴팁, 업데이트 창이 모두 **简体中文 / English / 日本語 / 한국어**를 지원합니다.
- **3D 스튜디오 조명 피규어 & 픽셀 단위 Z-buffer 털 표현**: 몸통과 다리를 세밀한 그리드의 3D Z-buffer로 렌더링하고 부위 간 부드러운 깊이 블렌딩, 마스크 분리 블러, 5×5 거리 가중 음영을 적용해 기존 검은 아크·계단 현상·등 대각선 이음새를 해결했습니다.
- **슈나우저 디테일**: 좌우 대칭 옆얼굴과 눈썹 뼈 라인, 시야각에 따라 자연스럽게 보이는 반대쪽 눈썹, 한 줄 속눈썹, 움직임에 따라 들썩이는 접힌 V귀, 서거나 자도 보이는 동그란 은빛 폼폼 꼬리, 앞발 발가락 선.
- **다리 교차 방지 보행 모션**: `DOG_WALK_STRIDE = 26.0`과 스트레치 제한을 적용해 대각선 아래/위로 걸을 때도 앞다리와 뒷다리가 겹치지 않고 자연스럽게 분리됩니다.
- **바탕화면 아이콘 외곽선 맞춤 기지개**: `IconPawStretch` 위치(`30.0 * sc`)를 보정해 앞발이 아이콘 바깥 테두리에 정확히 올라갑니다.

### 공놀이 모드 (`Ctrl + Alt + B`)
- 코랄 오렌지 **구멍 공**을 드래그해서 던지면 중력·공기 저항·바운드가 적용된 포물선으로 날아갑니다.
- **순간이동 없는 달리기 및 물고 오기**: 낙하 지점을 예측해 달려가 공을 입에 물고 커서 위치까지 돌아와 내려놓은 뒤 꼬리를 흔듭니다.
- **공중 캐치 (`MidAirCatch`)**: 가까이 살짝 던져주면 앞발을 들고 뛰어올라 공중에서 받아냅니다.
- **거리 기반 스태미나와 휴식 쿨타임**: 단거리 약 7~10회, 장거리 질주 약 3~5회 후 `16s` 헐떡임 휴식(`Sit`/`Sploot`)에 들어가며 이후 자동 회복됩니다.

### 바탕화면 아이콘 놀이
비주입 방식의 Windows MSAA(`oleacc.dll`)로 가려지지 않은 바탕화면 아이콘만 인식하여 3가지 동작을 펼칩니다(트레이에서 ON/OFF):
- **돌기 (`IconOrbit`)**: 아이콘 주위를 신나게 맴돕니다.
- **점프 (`IconHop`)**: 아이콘 상단으로 뛰어올라 주변을 살핍니다.
- **기지개 (`IconPawStretch`)**: 여유 있는 방향에서 아이콘 외곽선에 앞발을 걸치고 기지개를 켭니다.

### 단축키 및 안전 복원
- `Ctrl + Alt + R`: 원래 시스템 커서로 복원 및 일시중지
- `Ctrl + Alt + C`: 켜기 / 끄기 전환
- `Ctrl + Alt + B`: 공놀이 모드 전환
- `panic` 훅 / `Drop` / `WM_ENDSESSION` / `--restore`에서 항상 `SystemParametersInfoW(SPI_SETCURSORS)`로 커서를 복원합니다.

## 소스에서 빌드

```powershell
cargo test
cargo build --release
.\target\release\pet-cursor.exe
.\target\release\pet-cursor.exe --lang ko
.\target\release\pet-cursor.exe --style line
.\target\release\pet-cursor.exe --restore
```

## 라이선스

- 소스 코드, 설치 스크립트, 문서 및 프로그램으로 합성한 슈나우저 짖는 소리(`bark1.wav`, `bark2.wav`, `yip1.wav`)는 **[MIT License](LICENSE)**로 배포됩니다.
- 원작자 **Bitan Paul** 님([@bitan_builds](https://x.com/bitan_builds) / [cat-cursor-xi.vercel.app](https://cat-cursor-xi.vercel.app/))께 다시 한번 감사드립니다. `assets/sfx/`의 나머지 8개 기본 상호작용 효과음 권리는 원저작권자에게 있으며 학습·비상업적 데모 용도로만 포함됩니다. 자세한 내용은 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)를 참고해 주세요.
