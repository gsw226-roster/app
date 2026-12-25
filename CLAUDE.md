# roster

Claude 세션을 한 화면에서 보는 개인용 데스크톱 앱. Mac과 Windows 호스트, 여러 Claude 계정의 세션을 트리와 아바타로 보여 준다.

기본 규칙은 `~/.claude/CLAUDE.md`를 따른다. 여기에는 이 프로젝트에만 해당하는 것을 쓴다.

## 프로젝트

- 스택: Tauri 2 (Rust), React, TypeScript, Vite, npm
- 기준 문서(소스 오브 트루스): 기획 저장소 `gsw226-roster/plan`의 `requirements.md` (Mac 로컬: `../roster-plan/requirements.md`)
- 폴더 책임:
  - `src-tauri/`: 수집기(Paseo CLI, 로컬 Claude 파일), 상태 계산, 알림
  - `src/`: 트리와 아바타 UI
  - `docs/`: 실측 기록(`spike.md`)
- 연결된 다른 레포: `gsw226-roster/plan`(기획, 명세), `gsw226-roster/sync`(호스트 스냅샷, 앱만 씀)

## Agent verification

Rust는 `~/.cargo/bin`이 PATH에 없을 수 있다. 빌드는 한 번에 하나만 돌린다(Mac 16GB).

- 고친 것이 실제로 되는지: `.claude/skills/verify/SKILL.md`(`/verify`). 앱을 띄우지 않고 지어낸 데이터로 화면을 찍는다
- Rust 단위 테스트: `cd src-tauri && cargo test`
- 프런트 단위 테스트: `npx vitest run`
- 직원 훅 자체 점검: `python3 scripts/crew-guard.py --test`. `crew/`를 고쳤으면 `scripts/install-crew.sh`로 다시 설치한다
- 프런트 빌드(타입 검사 포함): `npm run build`
- Windows 타깃 컴파일 확인: `rustup target add x86_64-pc-windows-msvc` 후 `cd src-tauri && cargo check --target x86_64-pc-windows-msvc`. Mac에는 `llvm-rc`가 없어 tauri-build가 멈춘다. `/fo <파일>` 인자의 파일을 빈 파일로 만드는 셈 스크립트 `llvm-rc`를 PATH 앞에 두면 컴파일만 확인할 수 있다(링크와 실행은 Windows에서)
- 앱 디버그 빌드: `npm run tauri build -- --debug` → `src-tauri/target/debug/bundle/macos/roster.app`
- Windows 디버그 빌드: `npm run tauri build -- --debug --no-bundle` → `src-tauri/target/debug/roster.exe` (설치 프로그램 없이 exe만). Windows에서는 `cargo test` 중 unix 전용 테스트가 빠지고 Windows 전용 테스트(정션 계정, 테스트용 HKCU 키)가 돈다
- 로그인 시 자동 실행을 손으로 확인했으면 반드시 끈 상태로 끝낸다(Windows `HKCU\...\CurrentVersion\Run`의 `roster`, Mac `~/Library/LaunchAgents/dev.gsw226.roster.plist`)
- Mac에 설치(갱신): `scripts/install-mac.sh` → 서명한 릴리스 빌드를 `/Applications/roster.app`에 넣고 다시 띄운다. Apple Development 인증서가 있으면 그걸로 서명해 macOS 권한이 유지된다. 상태줄과 로그인 자동 실행은 이 경로를 가리키므로 위치를 바꾸지 않는다
- Windows에 설치(갱신): `powershell -ExecutionPolicy Bypass -File scripts/install-windows.ps1` → NSIS 설치 프로그램(`src-tauri/tauri.windows.conf.json`, 사용자 단위)을 만들어 `%LOCALAPPDATA%\Programs\roster`에 무인 설치(`/S /D=`)하고 `--hidden`으로 다시 띄운다. 시작 메뉴와 바탕화면 바로가기, "앱 및 기능" 제거 항목(`HKCU\...\Uninstall\roster`)이 생긴다. 상태줄과 로그인 자동 실행이 이 경로를 가리키므로 위치를 바꾸지 않는다
- 백엔드 스냅샷 확인: `<앱 실행 파일> dump` (한 번 수집해 JSON 출력. 대화 내용 일부가 섞이므로 저장소나 보고에 붙이지 않는다)
- 테스트용 데이터 폴더: `ROSTER_DATA_DIR=<임시 폴더>`로 앱 데이터(설정, 사용량 파일) 위치를 바꾼다. `config.json`의 `paseoBin`에 호출 기록용 래퍼를 넣으면 Paseo 호출을 볼 수 있다.

## 이 레포 고유 규칙

- `~/.claude*`, `~/.paseo` 아래에는 기획 `requirements.md` 5절 허용 목록만 쓴다. 쓰기 전에 백업하고 되돌리는 방법을 둔다.
- Paseo CLI는 조회 명령(`ls`, `inspect`, `logs`), `agent open`, 그리고 사용자가 확인한 프로바이더 등록·되돌리기 직후의 `reload`만 호출한다. 에이전트를 만들거나 멈추거나 보내는 명령은 호출하지 않는다.
- Paseo 페어링 URL은 비밀값이다. 파일 경로만 설정에 저장하고, 값은 저장, 출력, 로그, 커밋하지 않는다.
- 대화 내용(트랜스크립트 본문)을 로그나 테스트 픽스처에 넣지 않는다. 픽스처는 지어낸 값으로 만든다.

## 추가 지시

사용자가 말한 "앞으로 ~해" 류 지시를 날짜와 함께 한 줄씩 쌓는다. 최신이 위에 온다.
