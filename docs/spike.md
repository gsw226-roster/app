# 1단계 실측 기록

측정: 2026-11-28 01:05~01:15 KST, Mac (Paseo CLI 0.17.5, Claude Code 2.1.332). 실행 중인 Paseo 에이전트는 이 작업 자신의 에이전트 하나뿐이었다. 다른 에이전트와 세션에는 조회만 했다.

## 1. Paseo CLI

### `paseo ls -a -g --json`
- 배열. 항목 필드: `id`, `shortId`, `name`, `provider`, `thinking`, `status`, `cwd`, `created`, `background`, `labels`, `workspaceId`.
- `provider`는 `claude/<model>`, `claude-work/<model>`, 모델 없는 `claude`도 있다.
- `cwd`는 `~/...`로 줄인 경로다. `created`는 "1 days ago" 같은 상대 문자열이라 시각 계산에 쓸 수 없다.
- 보관 여부 필드가 없다. 보관 여부와 시각은 `inspect`에서 얻는다.
- Mac: `-a` 13개, 기본(보관 제외) 3개. 응답 0.3초.
- 관측한 `status` 값: `running`, `closed`. 그 밖의 값(`idle` 등)은 이번에 관측하지 못했다(미확인). 앱은 모르는 값을 그대로 보여 준다.

### `paseo inspect <id> --json`
- 필드: `Id`, `Name`, `Provider`(모델 없이 `claude`), `Model`, `Thinking`, `Status`, `Archived`, `ArchivedAt`, `Mode`, `Cwd`(전체 경로), `CreatedAt`, `UpdatedAt`(ISO 시각), `LastUsage`, `Capabilities`, `AvailableModes`, `PendingPermissions`(배열), `Worktree`, `ParentAgentId`.
- `LastUsage`: 실행 중인 에이전트에서 `{InputTokens:0, OutputTokens:0, CachedTokens:0, CostUsd:0}`. 실제로 대화가 오간 뒤에도 0이었다. 종료된 에이전트는 `null`. **비용 원본으로 믿을 수 없다.** 값이 0보다 클 때만 쓴다.
- `ParentAgentId`: 관측한 에이전트 전부 `null`. Claude 내부 서브에이전트(Task)는 Paseo 에이전트로 나오지 않았다.
- `PendingPermissions`: 관측 시점에 전부 빈 배열. 항목의 형식은 미확인이라, 앱은 개수만 쓴다.
- Claude 세션 ID는 `inspect`에 **없다**.

### `paseo logs <id> --tail 20 --json`
- `{agentId, items:[...]}`. `--tail 20`에 11개가 왔다.
- 항목 종류: `user_message`(`messageId`, `text`), `assistant_message`(`messageId`, `text`), `tool_call`(`callId`, `name`, `status`, `error`, `detail{type, command, output}`).
- 시각 필드가 없다. "현재 작업 한 줄"은 마지막 항목에서 만든다(도구 호출이면 도구 이름과 명령 앞부분, 아니면 메시지 첫 줄).

### `paseo host ls --json`
- `registrationId`, `serverId`, `label`, `enabled`, `status`, `targetDescription`, `lastOnlineAt`, `error`.
- **`targetDescription`에 연결 문자열이 그대로 들어 있다.** 앱은 이 필드를 읽지 않는다.

### Windows 호스트 (`--host <연결 문자열>`)
- 이번 측정 동안 `ls`는 15초 뒤 `DAEMON_UNREACHABLE`(Connection timed out)로 끝났다. 요구사항 12절의 "2~3초 응답"은 재현하지 못했다.
- **오류 메시지에 연결 문자열이 그대로 들어간다.** 앱은 CLI 출력에서 연결 문자열과 URL 형태 문자열을 가린 뒤에만 화면에 보낸다.
- `paseo agent open`은 `--host`와 `--server <server-id>`를 받는다. 원격 에이전트를 `--host`로 열 때의 동작은 미확인이다.

### Paseo 로컬 파일 (`~/.paseo`, 읽기만)
- `config.json`: `agents.providers.<이름>.extends`, `.env.CLAUDE_CONFIG_DIR`. `claude-work`가 `~/.claude-work`를 가리킨다.
- `agents/<경로>/<agentId>.json`: `persistence.sessionId`가 **Claude 세션 ID**다(이 작업 에이전트에서 `~/.claude/sessions/<pid>.json`의 `sessionId`와 일치 확인). `sessionMetrics`에 "Cost" 같은 표시용 문자열이 있다.
  - 이 폴더에는 `ls`에 안 나오는(삭제된) 에이전트 파일도 남아 있다(17개 대 13개). 목록 원본으로 쓰지 않고 세션 ID 연결에만 쓴다.
  - 같은 Claude 세션 ID가 두 에이전트(`claude`와 `claude-work`)에 동시에 있는 경우가 있었다(세션을 다른 계정으로 가져온 흔적). 계정은 에이전트의 프로바이더로 정한다.
  - Mac에서만 읽을 수 있다. 원격 호스트 에이전트에는 세션 ID 연결이 없다.

## 2. 로컬 Claude 파일

- 설정 폴더: `~/.claude`(main), `~/.claude-work`(work). work의 `projects`, `settings.json`, `file-history` 등은 `~/.claude`로 가는 심볼릭 링크.
- main의 `.claude.json`은 `~/.claude.json`(홈), work는 `~/.claude-work/.claude.json`.

### `<configDir>/sessions/<pid>.json`
- **main도 등록한다.** Paseo가 띄운 이 작업 세션(`entrypoint: sdk-cli`)이 `~/.claude/sessions/52097.json`에 있었다.
- 필드: `pid`, `sessionId`, `cwd`, `startedAt`(ms), `procStart`, `version`, `kind`, `entrypoint`, `name`, `status`, `updatedAt`(ms), `statusUpdatedAt`, `messagingSocketPath` 등.
- 관측한 `status`: `busy`, `idle`, `shell`. 권한 대기를 뜻하는 값은 관측하지 못했다(미확인).
- 옆에 `<pid>.<hash>.key` 파일이 있다. 앱은 `.key` 파일을 읽지 않는다.
- 끝난 세션의 파일이 남는지는 확인하지 못했다. 앱은 `pid`가 살아 있는지 함께 본다.

### `<configDir>/history.jsonl`
- 줄마다 `display`, `pastedContents`, `project`, `sessionId`, `timestamp`. 계정 판별에는 `sessionId`만 쓴다.
- main의 `history.jsonl`은 11-25 이후 갱신되지 않았다. Paseo(sdk-cli) 세션이 여기에 남는지는 미확인.

### 트랜스크립트 `projects/<인코딩된 경로>/<sessionId>.jsonl`
- 폴더 이름 인코딩은 손실이 있다(`ai_project` → `ai-project`). 작업 폴더는 줄 안의 `cwd`를 쓴다.
- `type: "assistant"` 줄의 `message.model`, `message.usage`(`input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens`). 마지막 assistant 줄의 입력 합계를 **컨텍스트 사용량(토큰 수)** 으로 쓴다. 모델별 컨텍스트 창 크기는 파일에 없어 백분율은 내지 않는다.
- `type: "session-owner"` 줄에 `accountUuid`가 있다. 각 계정 `.claude.json`의 `oauthAccount.accountUuid`와 비교하면 계정을 가릴 수 있다(main, work 값이 서로 다름을 확인). 104개 중 84개 트랜스크립트에 이 줄이 있었다.
- 비용 필드는 없다.

### 서브에이전트 `projects/<...>/<sessionId>/subagents/agent-<id>.jsonl` + `.meta.json`
- `meta.json`: `agentType`, `description`, `model`, `finished`, `toolUseId`, `spawnDepth` 등.
- jsonl 줄에 `agentId`, `isSidechain: true`, 부모 `sessionId`.
- 실행 중일 때 `finished` 값이 무엇인지는 미확인. 앱은 `finished: true`면 완료, 아니면 파일이 2분 안에 바뀌었을 때만 작업 중으로 본다.

### `<configDir>/usage-cache.json`
- 계정별 요금제 한도. `five_hour.utilization`, `five_hour.resets_at`, `seven_day.utilization`, `seven_day.resets_at`, `limits[]` 등. 갱신 시각 필드가 없어 파일 수정 시각을 기준 시각으로 보여 준다. 측정 시점 두 계정 모두 11-26 16:46 이후 갱신되지 않았다.

## 3. 항목별 가능 여부 (AC-3)

| 항목 | Paseo 에이전트 (Mac) | Paseo 에이전트 (원격) | Paseo 밖 로컬 세션 |
|---|---|---|---|
| 상태 | `ls`/`inspect` `status` | 같음 | `sessions/<pid>.json` `status`, pid 생존 |
| 현재 작업 한 줄 | `logs` 마지막 항목 | 같음 | 트랜스크립트 마지막 assistant 줄 |
| 모델 | `inspect` `Model` | 같음 | 트랜스크립트 `message.model` |
| 컨텍스트 사용량 | 트랜스크립트(세션 ID 연결 시) | 정보 없음 | 트랜스크립트 |
| 비용 | `~/.paseo/agents` `sessionMetrics` Cost 문자열, 또는 `LastUsage.CostUsd`>0 | `LastUsage.CostUsd`>0일 때만 | 정보 없음 |
| 요금제 한도 | 계정별 `usage-cache.json` (Mac 계정만) | 정보 없음 | 계정별 `usage-cache.json` |
| 권한 대기 | `PendingPermissions` 개수 | 같음 | 미확인 |
| 서브에이전트 | Paseo `ParentAgentId` + 트랜스크립트 `subagents/` | `ParentAgentId`만 | 트랜스크립트 `subagents/` |

## 4. 계정 판별 순서 (구현 기준)

1. Paseo 에이전트: 프로바이더 이름. `claude`는 기본 설정 폴더(`~/.claude`, main), 그 밖의 이름은 `config.json`의 `extends`가 `claude`이고 `env.CLAUDE_CONFIG_DIR`이 있을 때 그 폴더의 계정. 폴더 이름 `.claude-<이름>`에서 라벨을 만든다.
2. 로컬 세션: `<configDir>/sessions/*.json`에 그 세션 ID가 있는 폴더.
3. `<configDir>/history.jsonl`에 그 세션 ID가 있는 폴더.
4. 트랜스크립트 `session-owner`의 `accountUuid`가 그 폴더 `.claude.json`의 값과 같은 폴더 (실측으로 추가한 단서).
5. 모두 실패하면 "계정 불명".

## 5. 미확인으로 남긴 것
- Paseo `status`의 전체 값 목록(`idle` 등).
- `PendingPermissions` 항목 형식과 로컬 세션의 권한 대기 표시.
- 원격 호스트 에이전트에 대한 `agent open --host` 동작.
- 실행 중 서브에이전트의 `finished` 값.
- Paseo(sdk-cli) 세션이 `history.jsonl`에 남는지.
- 끝난 세션의 `sessions/<pid>.json`이 지워지는지.

## 6. 추가 실측 (2026-11-28, 1단계 앱 작업 중)

측정: Mac, Paseo 0.18.0(측정 도중 0.17.5에서 업데이트), Claude Code 2.1.332.

### Paseo
- `ls -a -g --json` 응답: Mac `--host 127.0.0.1:6767` 0.3초 14개(claude 10, claude-work 4), Windows(연결 문자열 파일) 2.6초 27개(claude 25, opencode 2). Windows도 이번에는 응답했다.
- 새로 관측한 `status`: `error`(Windows). Mac을 0.18.0으로 올린 뒤에는 0.17.5에서 `closed`였던 Mac 에이전트 13개가 `idle`로 나왔다(Windows 데몬 0.18.0은 계속 `closed`). 지금까지 관측한 값은 `running`, `idle`, `closed`, `error`. 앱은 `running`이 아닌 에이전트의 `inspect`/`logs`를 상태가 바뀔 때와 60초에 한 번만 다시 부른다.
- Windows 항목의 `cwd`는 `~`로 줄지 않은 `C:\Users\...` 형식이다. 경로 구분자가 `\`다.
- `inspect`는 Windows에서도 같은 필드(`Archived`, `UpdatedAt`, `PendingPermissions`, `ParentAgentId`)를 준다.
- `paseo agent open`은 `--host`와 `--server <server-id>`를 받는다(`--help` 확인).
- 부모 라벨(2026-11-28, Paseo 0.18.0): 다른 에이전트가 띄운 에이전트의 `ls` 항목 `labels`에 `paseo.parent-agent-id`(부모 에이전트 UUID)와 `paseo.parent-server-id`(`srv_...`)가 있다. 부모 없는 에이전트에는 키가 없다. 이 시점 Mac 27개 중 13개에 있었고 부모는 모두 같은 호스트 목록에 있었다. Windows 30개에는 없었다. 앱은 이 값, 없으면 손으로 단 `lead=<id>`를 `parent`로 싣는다.

### 상태줄 입력의 `rate_limits` (Claude Code 2.1.332 실행 파일 분석)
실제 상태줄 호출을 가로채 본 값이 아니라, 실행 파일 안의 상태줄 입력을 만드는 코드에서 읽은 형식이다. 실제 호출 확인은 상태줄 교체 후 따로 적는다.

```json
"rate_limits": {
  "five_hour": { "used_percentage": 23.5, "resets_at": 1795800000 },
  "seven_day": { "used_percentage": 41.0, "resets_at": 1796200000 }
}
```

- `rate_limits`는 `five_hour`, `seven_day`(게이트웨이 사용 시 `spend_limit`) 중 하나라도 있을 때만 들어간다. 없으면 키 자체가 없다.
- `used_percentage`: 0~100, 소수 첫째 자리 반올림, 100에서 자른다.
- `resets_at`: 초 단위 Unix 시각(숫자). 같은 코드에서 `resets_at*1000 > Date.now()`로 비교한다.
- 위 숫자는 지어낸 값이다.

### 로컬 세션
- 측정 시점 `~/.claude/sessions/`는 비어 있었고, `~/.claude-work/sessions/`에 5개가 있었다(모두 pid 살아 있음, `entrypoint` `cli` 4개와 `sdk-cli` 1개). 앞선 측정의 main 세션 파일은 그 세션이 끝난 뒤 사라졌다. 끝난 세션의 파일은 지워지는 것으로 보인다.
- `status`는 이번에도 `busy`, `idle`, `shell`만 관측했다.
- `session-owner` 줄은 트랜스크립트 첫 줄과 중간에 여러 번 들어 있다.

## 7. Windows 실측 (2026-11-28, 2단계 Windows 작업 중)

측정: Windows 11 Pro, Paseo 데스크톱 0.18.0, Rust 1.100.0, Node 22.17.1, WebView2 158.

### Paseo CLI
- 데스크톱 앱에 든 CLI: `%LOCALAPPDATA%\Programs\Paseo\resources\bin\paseo.cmd`(0.18.0). PATH의 `paseo`는 npm 전역 `@getpaseo/cli` 0.16.1과 `~/.local/bin/paseo.cmd`(데스크톱 CLI로 넘기는 셈)다.
- Rust `Command::new("paseo")`는 `.exe`만 찾아 `.cmd`를 못 찾는다. 앱 기본값은 데스크톱 CLI의 전체 경로다.
- `ls -a -g --json --host 127.0.0.1:6767`: 0.4초, 28개(claude 26, opencode 2). 상태는 `closed` 27, `running` 1.
- `.cmd`를 시간 초과로 죽이면 `cmd.exe`만 죽고 그 아래 `Paseo.exe`(node 모드)는 남을 수 있다(미확인, 이번에는 시간 초과 없음).

### 계정 폴더
- `mklink /J` 정션은 관리자 권한이나 개발자 모드 없이 만들어진다. 정션을 통해 쓴 파일이 main 폴더에 생기고, 정션만 지워도 main은 그대로다(임시 HOME 테스트).
- 파일(`settings.json`, `CLAUDE.md`, `openpets.md`)은 복사라서 main을 고친 뒤에는 새 계정 쪽과 달라진다.
- 이 PC에는 `%USERPROFILE%\.claude`(main)만 있다. main의 계정 파일은 `%USERPROFILE%\.claude.json`.

### Claude 실행
- `cmd /c start "roster claude" /d <홈> cmd /k claude`는 기본 터미널이 Windows Terminal이라 새 창이 아니라 이미 열린 Windows Terminal 창의 새 탭으로 열렸다. `claude.exe`는 npm 전역 설치본이 떴다.

### 동기화
- 이 PC에는 전역 git `user.name`/`user.email`이 없었다. 없으면 앱의 `git commit`이 실패한다. 이번에는 `roster-sync` 클론에 저장소 범위로 Mac 커밋과 같은 작성자를 넣었다.

### 상주
- 디버그 exe는 콘솔 서브시스템이라 실행하면 콘솔 창(Windows Terminal 탭)이 같이 뜬다. 릴리스 빌드는 `windows_subsystem = "windows"`라 뜨지 않는다.
- 트레이 아이콘은 처음에 작업 표시줄의 숨겨진 아이콘(넘침 영역)에 들어간다.

## 8. `claude --agent` 세션 기록 (2026-11-28, 4단계 직원 작업 중)

측정: Mac, Claude Code 2.1.332. 임시 폴더에 프로젝트 범위 에이전트 `.claude/agents/roster-spike.md`를 두고 `claude --agent roster-spike -p "한 줄로 답해"`를 한 번 돌렸다.

- 트랜스크립트(`~/.claude/projects/<폴더>/<세션>.jsonl`) 첫 줄이 `{"type":"agent-setting","agentSetting":"roster-spike","sessionId":"…"}`다. 같은 줄이 `session-owner` 줄과 함께 중간과 끝에 두 번 더 들어 있었다(모두 3번).
- `-p` 세션은 끝나면 `sessions/<pid>.json`이 남지 않아 거기서는 확인하지 못했다.
- `agentSetting`은 `name`과 같은 값이다. 앱은 이 줄을 읽어 세션의 직원으로 쓴다(직원 id일 때만).
- 확인한 시점의 다른 세션 트랜스크립트에는 이 줄이 없었다. `--agent` 없이 연 세션에는 쓰지 않는 것으로 보인다.

## 9. 배터리: Paseo 호출 비용과 데몬 직접 연결 (2026-12-15)

측정: Mac(M3), Paseo 0.19.2, 설치본 roster(이 작업 전 빌드). 창을 닫은 상태, 노치 켜짐, claude 에이전트 running 2개와 closed 77개.

- `paseo` CLI는 `ELECTRON_RUN_AS_NODE=1`로 Paseo Helper(Electron)를 매번 새로 띄운다. `ls` 한 번에 약 0.9초, CPU 약 0.3초.
- 5분 동안 roster가 띄운 Paseo Helper는 487개(자식 CPU 28초 이상), roster 본체 CPU는 15.4초였다. 5초마다 하는 `ls`보다 큰 원인은 closed 에이전트마다 60초에 한 번씩 다시 부르던 `inspect`와 `logs`였다(77개 × 2 / 분).
- 그래서 끝난 에이전트는 `ls`의 `status`, `updatedAt`, `archivedAt`가 바뀔 때만 다시 읽는다. running 에이전트의 `inspect`는 승인 대기(`pendingPermissions`)가 `inspect`에만 나오므로 `ls`마다 부른다. `logs`(작업 줄)는 창이 보이면 15초, 숨기면 60초에 한 번이다.

### 데몬 직접 연결: 하지 않음

앱 번들의 `@getpaseo/client`(`app.asar` 안 `daemon-client-core.js`)를 읽어 확인했다.

- CLI는 `127.0.0.1:6767` 데몬에 WebSocket으로 붙는다. 첫 메시지 `hello`에 인증(`localCredential` 토큰은 `~/.paseo/local-credential`, 아니면 비밀번호)과 `clientId`를 담는다.
- 목록은 `fetch_agents_request`이고, `subscribe: {}`를 붙이면 `agent_update`(upsert 또는 삭제)가 계속 밀려온다. 구독 자체는 있으므로 폴링을 없앨 수는 있다.
- 하지 않은 이유
  - Rust 쪽에 WebSocket 클라이언트가 없다. Cargo.lock에 `tungstenite` 같은 크레이트가 없어서 새 의존성이 필요하다(이번 작업 범위 밖).
  - 로컬 인증 토큰을 앱이 읽어야 한다. 지금은 Paseo 비밀값을 파일 경로로만 다루는데, 토큰을 메모리에 들고 다루는 경로가 새로 생긴다.
  - 메시지는 버전이 붙은 코덱(`codec.parseInbound`)으로 검사되고 0.18에서 0.19 사이에도 바뀌었다. CLI의 `--json` 출력보다 깨지기 쉽다.
- 위 폴링 간격 조정만으로 Paseo Helper 생성이 크게 줄어서 CLI 경로를 유지한다. 다시 검토한다면 WebSocket 크레이트 추가를 먼저 정하고, CLI는 대체 경로로 남긴다.
