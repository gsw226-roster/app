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

이 레포에서 에이전트가 실제로 돌려 확인하는 명령은 구현하면서 채운다.

## 이 레포 고유 규칙

- `~/.claude*`, `~/.paseo` 아래에는 기획 `requirements.md` 5절 허용 목록만 쓴다. 쓰기 전에 백업하고 되돌리는 방법을 둔다.
- Paseo CLI는 조회 명령과 `agent open`만 호출한다. 에이전트를 만들거나 멈추거나 보내는 명령은 호출하지 않는다.
- Paseo 페어링 URL은 비밀값이다. 파일 경로만 설정에 저장하고, 값은 저장, 출력, 로그, 커밋하지 않는다.
- 대화 내용(트랜스크립트 본문)을 로그나 테스트 픽스처에 넣지 않는다. 픽스처는 지어낸 값으로 만든다.

## 추가 지시

사용자가 말한 "앞으로 ~해" 류 지시를 날짜와 함께 한 줄씩 쌓는다. 최신이 위에 온다.
