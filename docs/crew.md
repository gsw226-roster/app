# 직원(crew) 정의

`crew/<id>.md` 한 파일이 직원 한 명이다. Claude Code 서브에이전트 정의 형식 그대로라서, `~/.claude/agents/roster/`에 복사하면 Claude Code가 그 직원으로 일할 수 있다. 같은 파일에 roster가 화면에 쓰는 이름, 직무, 아바타가 같이 들어 있다. 기준 명세는 기획 저장소 `specs/phase-4-crew.md`다.

## 직원 명단

| id | 이름 | 직무 | avatar | 모델 | effort | 쓰는 스킬 | 도구 |
|---|---|---|---|---|---|---|---|
| builder | 곰 | 구현 | bear | opus | medium | superpowers:test-driven-development, karpathy-guidelines, ponytail:ponytail, frontend-design, vercel-composition-patterns, hallmark, superpowers:systematic-debugging, animate, choreograph, reanimate, animation-performance | 전부 |
| designer | 푸딩 | 디자인 다듬기 | pudding | opus | medium | impeccable, kill-ai-slop, web-design-guidelines | 전부 |
| reviewer | 코알라 | 코드 리뷰 | koala | opus | medium | ponytail:ponytail-review | 편집 도구 없음 (`disallowedTools`) |
| tester | 문어 | 테스트·QA | octopus | sonnet | medium | superpowers:verification-before-completion | 전부 |
| researcher | 박쥐 | 조사 | bat | sonnet | medium | aside-browser, qmd | 편집 도구 없음 (`disallowedTools`) |
| writer | 모찌 | 문서·윤문 | mochi | sonnet | medium | humanize-scan, interfaces:better-writing | 읽기, 편집, Bash (`tools`로 제한) |
| releaser | 강아지 | 통합·릴리스 | puppy | sonnet | medium | superpowers:finishing-a-development-branch, superpowers:verification-before-completion | 전부 |
| explorer | 올챙이 | 코드 탐색 | tadpole | sonnet | medium | graphify | Read, Grep, Glob, Bash |
| experimenter | 공룡 | 학습·실험 | dino | opus | medium | 없음 | 전부 |
| lead | 도토리 | 팀장·지휘 | acorn | fable | high | superpowers:dispatching-parallel-agents, paseo | 전부 |
| security | 고슴도치 | 보안 리뷰 | hedgehog | opus | medium | differential-review, sharp-edges, supply-chain-risk-auditor, static-analysis:semgrep (Trail of Bits 플러그인) | 편집 도구 없음 (`disallowedTools`) |
| desktop-qa | 꽃게 | 데스크톱 앱 QA | crab | sonnet | medium | agent-desktop-macos, superpowers:verification-before-completion | 전부 |
| cad | 달팽이 | 3D CAD | snail | opus | medium | cad, functional-3dprint-design, print-prep, fea, print-checklist | 전부 (프린터와 SSH는 훅이 막음) |

모델 기본값: 팀장은 fable, 직원은 opus(가벼운 직무는 sonnet), haiku는 쓰지 않는다. effort는 팀장 high, 직원 medium이다. 팀장이 생각하고 결정해 브리핑에 담고, 직원은 브리핑대로만 하고 브리핑 밖 결정은 질문으로 돌려준다. `builder`만 목표에 꼭 필요한 수정을 스스로 하고 보고한다. 13명 모두 `permissionMode: bypassPermissions`로 권한을 묻지 않고 돈다.

`lead`는 일을 나누고 다른 직원을 지휘하는 팀장이다. roster는 프로젝트마다 팀장 자리의 세션을 가장 먼저 보이고, 이름 "도토리"는 실제로 `lead`로 돈 세션에만 붙인다. 팀장의 몸은 고정하지 않는다. 팀장 자리의 세션과 `lead`로 돈 세션은 세션 id로 36종 가운데 하나를 골라 팀장끼리 서로 달라 보인다(표의 `acorn`은 직원 화면에 쓰는 그림이다). 다른 직원의 몸은 표대로 고정이다.

표의 "전부"는 팀장만 말 그대로 전부다. 직원은 `Skill, Agent, Workflow, ScheduleWakeup, ReportFindings, SavePlugin`을 뺀다. `Skill` 도구가 있으면 설치된 스킬 120개의 목록이 띄울 때마다 약 11k토큰 들어가서, 직원은 본문에 적힌 `SKILL.md`를 필요할 때 직접 읽는다(테스트가 막는다). MCP와 웹 도구는 그대로다. `skills`도 전문을 미리 넣으므로 쓰지 않는다. `useSkills`는 roster만 읽는다.

직원 18명을 서브에이전트로 한 번씩 띄운 첫 요청의 합계는 440,864토큰에서 198,833토큰으로 55% 줄었다(2026-12-22, Claude Code 2.1.355, roster 폴더의 CLAUDE.md 포함).

`description`은 모든 세션의 컨텍스트에 13개가 함께 들어가므로 80자 안으로 쓴다. 자세한 일하는 방식은 본문에 쓴다.

## 지시 정책 (2026-12-22, Opus 5.6과 Sonnet 5.6 기준)

공식 가이드는 쓰던 프롬프트를 그대로 두고 문제가 보이는 곳만 고치라고 한다. 그래서 직무에 맞는 것만 넣었다.

| 모델 특성 | 넣은 규칙 | 파일 |
|---|---|---|
| Opus 5.6은 목표와 채점 방법만 줄 때 새 방법을 잘 찾는다 | 숫자나 테스트로 판정되는 문제는 방법을 정하지 않는다 | lead |
| Opus 5.6은 검증을 많이 해서 오래 걸릴 수 있다 | 검증 범위를 브리핑에 적고, 구현 직원은 바꾼 곳 한 번, 전체 한 번 | lead, builder |
| Opus 5.6은 그림을 잘 읽지만 화면은 단순하게 만든다 | 스크린샷이나 시안을 주고, 완성도가 중요하면 적는다. 검토는 두 번까지 | lead |
| Opus 5.6은 다른 에이전트가 반대하면 멈출 때가 있다 | 경고는 확인할 거리로 본다. 사용자 확인 규칙은 그대로 | lead |
| Sonnet 5.6은 보고에서 중요한 것을 빠뜨릴 때가 있다 | 실패, 가정, 못 본 것을 적는다 | sonnet 직원 6명 |
| Sonnet 5.6은 검색을 오래 할 때가 있다 | 부분마다 좋은 출처가 생기면 답을 쓴다 | researcher |

- effort는 바꾸지 않았다. 두 모델 모두 기본값이 medium이다.
- 넣지 않은 것: 생각을 줄이는 문구(정확도가 떨어질 수 있다), 묻지 말고 끝내라는 문구(브리핑 밖 결정은 질문으로 돌려준다는 정책과 충돌한다), API 설정(Claude Code가 알아서 한다).
- 출처: [Opus 5.6 가이드](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-opus-5-6), [Sonnet 5.6 가이드](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-sonnet-5-6), [Opus 5.6 활용 글](https://claude.dev/blog/getting-the-most-out-of-opus-5-6)

## 구현 직원 합치기 (2026-12-25)

`frontend`와 `backend`를 `builder` 하나로 합쳤다. roster의 옛 커밋 3개(Rust만, 화면만, 둘 다)를 커밋 전 상태로 되돌려 역할 직원과 `general-purpose`에 3번씩 시키고(Opus 5.6, medium) 원래 커밋의 테스트로 채점했다.

| 작업 | 직원 | 통과 | 평균 시간 | 평균 비용(API 정가) |
|---|---|---|---|---|
| Rust만 | backend | 3/3 | 151초 | $0.40 |
| Rust만 | general-purpose | 3/3 | 106초 | $0.56 |
| 화면만 | frontend | 3/3 | 81초 | $0.58 |
| 화면만 | general-purpose | 3/3 | 50초 | $0.58 |
| 둘 다 | backend 다음 frontend | 3/3 | 295초 | $1.38 |
| 둘 다 | general-purpose | 2/3 (브리핑의 동점 규칙이 애매했다) | 172초 | $1.14 |

- 나누면 층 사이 문제가 남았다. `tag_crew`가 `crew=lead`를 지워 팀장 규칙이 안 먹는 것을 `general-purpose`는 3번 다 고쳤고, 나눈 쪽은 3번 다 못 고쳤다(2번은 질문으로 넘김, 1번은 모름). 그래서 `builder`는 목표에 필요한 수정을 스스로 한다.
- 지시문 덕을 본 것은 남겼다: 화면 직접 보기(`frontend` 6번 중 5번, `general-purpose` 0번), 테스트 먼저, `Skill` 도구 빼기.
- `reviewer`도 위 문제를 3번 다 놓쳐서, 새 값을 끝까지 따라가라는 줄을 넣었다.
- `builder` 자체는 같은 방식으로 재지 않았다. `debugger`, `refactorer`도 비교하지 않았다(아래처럼 사용 기록으로 정리했다).

## 사용 기록으로 줄이기 (2026-12-26)

남아 있는 Claude Code 기록에서 호출 ID로 중복을 뺀 횟수다(서브에이전트 + 직원 파일을 읽고 시작한 Paseo 작업자).

| 직원 | 횟수 | 결정 |
|---|---|---|
| reviewer | 66 + 8 | 유지 |
| backend, frontend | 17 + 46 | `builder`로 합침 |
| writer | 6 + 16 | 유지 |
| tester | 8 + 9 | 유지 |
| researcher | 12 + 4 | 유지 |
| experimenter, designer | 1 + 6, 4 + 3 | 유지 |
| security, explorer, desktop-qa, releaser | 4, 2, 1 + 1, 1 | 유지(권한이나 도구가 다르다) |
| debugger | 2 + 2 | `builder`로. 3번은 분류 작업, 1번은 구현이었다 |
| refactorer | 0 + 1 | `builder`로 |
| planner | 2 + 0 | 뺌. 계획은 팀장이 쓴다 |
| motion | 0 | `builder`로 |
| video, explainer | 0 | 뺌. `general-purpose`에 스킬 경로를 준다 |

`refactorer`, `motion`, `video`, `explainer`는 2026-12-19에 넣어 기록이 6일뿐이다. 다시 필요하면 git 기록이나 `~/.claude/agents/roster/`의 백업에서 되살린다.

새 직원은 권한이나 도구가 달라야 할 때만 만든다. 지식만 다르면 스킬로 충분하다.

## 강제하는 규칙 (2026-12-24)

본문의 규칙은 부탁이라 가끔 빠진다. 기계가 판정할 수 있는 것은 `scripts/crew-guard.py`(`PreToolUse` Bash 훅)가 막는다. `bypassPermissions`에서도 돈다.

| 대상 | 막는 것 |
|---|---|
| 직원(`lead`, `releaser`를 뺀 모든 서브에이전트, `orch/*` 브랜치의 세션) | `git push`, `git merge`, `gh pr merge`, `rebase`, `reset --hard`, `branch -D`, main으로 옮기기, main에 커밋 |
| 읽기만 하는 직원(`reviewer`, `researcher`, `security`, `explorer`) | git으로 바꾸는 명령 전부, `sed -i`, `perl -i` |
| 모든 서브에이전트와 `orch/*` 세션 | 3D 프린터와 파이(OctoPrint) 주소로 가는 `ssh`, `scp`, `curl` 등 |
| `cad` | `ssh`, `scp`, `sftp`, `rsync` 전부 |
| 모든 세션 | 커밋과 PR의 `Co-Authored-By: Claude`, `Generated with Claude` |

- 설치: `~/.claude/hooks/crew-guard.py`가 이 레포의 스크립트를 가리키는 링크이고, `~/.claude/settings.json`의 `PreToolUse`에 한 줄이 있다. 되돌리려면 그 항목과 링크를 지운다(바꾸기 전 설정은 `settings.json.before-crew-guard-*`).
- 직원 파일을 고치면 `scripts/install-crew.sh`로 `~/.claude/agents/roster/`에 다시 넣는다. `crew/`에서 뺀 직원은 이름을 바꿔 백업하고 내린다. 안 넣으면 직원은 옛 규칙으로 돈다(12-22 수정이 12-24까지 안 들어가 있었다).
- Paseo 작업자는 직원 파일을 스스로 읽지 않는다. 팀장이 브리핑 첫 줄에 읽으라고 적는다.
- 못 막는 것: "시킨 것만 한다" 같은 판단 규칙, 읽기만 하는 직원이 `>`로 파일을 쓰는 것. 팀장 검수가 맡는다.
- 프린터 주소는 저장소가 공개라서 `~/.claude/hooks/printer-hosts.txt`에만 한 줄에 하나씩 적는다. 파이 주소가 바뀌면 이 파일을 고친다. 파일이 없으면 `octopi`만 막는다. 스크립트 파일 안에 숨은 접속과 브라우저 도구는 못 막는다.
- 2026-12-24 확인(Claude Code 2.1.355): 임시 프로젝트에서 `backend`의 `git push`, `reviewer`의 `git add -A`가 막혔다. 훅 입력에 `agent_type`, `agent_id`가 들어온다.

## 파일 형식

```markdown
---
name: reviewer
description: "맡는 일 한 줄과 맡지 않는 일. 80자 안."
model: opus
effort: medium
color: green
disallowedTools: Write, Edit, NotebookEdit, Skill, Agent, Workflow, ScheduleWakeup, ReportFindings, SavePlugin
useSkills:
  - ponytail:ponytail-review
displayName: 코알라
role: 코드 리뷰
avatar: koala
---

본문 = 이 직원의 시스템 프롬프트(페르소나와 일하는 방식).
```

- 첫 줄은 `---`. frontmatter에는 문자열과 문자열 목록만 쓴다. 중첩 객체, 여러 줄 문자열은 쓰지 않는다(roster가 표준 라이브러리만으로 읽는다).
- 값에 `:`나 `#`이 있으면 큰따옴표로 감싼다. `description`은 늘 큰따옴표로 감싸고, 안에 큰따옴표를 쓰지 않는다.
- 목록은 `useSkills:` 다음 줄부터 `  - 이름`. `skills:`는 쓰지 않는다(테스트가 막는다).
- Claude Code가 읽는 항목: `name`(파일 이름과 같은 영문 id), `description`, `model`, `effort`(`low`~`max`), `color`, `tools` 또는 `disallowedTools`(쉼표로 구분한 문자열), `permissionMode`.
- roster가 읽는 항목: `displayName`(한글 이름), `role`(화면에 그대로 보이는 직무), `useSkills`(직원 화면에 보이는 스킬), `avatar`(`src/avatars.ts`의 몸 키, 직원끼리 겹치지 않게).
- `color`는 Claude Code가 8가지만 받아서 13명 중 몇은 같은 색을 쓴다.

## 직원을 추가하거나 고치기

1. `crew/<id>.md`를 만들거나 고친다. `name`은 파일 이름과 같게, `avatar`는 아직 아무 직원도 안 쓰는 몸으로 고른다.
2. 본문에는 이 직무에만 해당하는 것을 쓴다: 일하는 순서, 판단 기준, 끝내기 전에 확인할 것, 맡지 않는 일과 넘길 직원 id, 보고 형식. `~/.claude/CLAUDE.md`의 공통 규칙(한국어 보고, 커밋 규칙, 비밀값 금지 등)은 같이 읽히므로 옮겨 적지 않는다.
3. 다른 직원과 맡는 일이 겹치지 않게 `description`의 "맡지 않는 일"과 본문의 넘길 곳을 맞춘다.
4. 스킬을 넣으면 아래 방법으로 이름을 확인한다.
5. 아래 "확인하기"를 돌린다.

## 스킬 이름 확인

- 개인 스킬: `~/.claude/skills/<이름>/SKILL.md`. 이름은 그대로 쓴다(`brainstorming`).
- 플러그인 스킬: `~/.claude/settings.json`의 `enabledPlugins`에 켜진 플러그인의 `~/.claude/plugins/cache/<마켓>/<플러그인>/<버전>/skills/<이름>/SKILL.md`. 이름은 `<플러그인>:<이름>`으로 쓴다(`interfaces:better-writing`). 같은 스킬이 개인 스킬에도 있으면 개인 쪽 이름을 쓴다.
- `SKILL.md` frontmatter에 `disable-model-invocation: true`가 있으면 사용자만 부를 수 있는 스킬이라 직원에게 넣지 않는다. `review-animations`, `untangle-codebase`, `interfaces:break`가 그래서 빠졌다(전에는 불러도 오류가 났다).
- 다른 에이전트를 꼭 띄워야 하는 스킬은 직원에게 넣지 않는다. 직원에게는 `Agent` 도구가 없다(예: `humanize-korean`).
- 본문에는 경로로 적는다. 플러그인은 버전 자리에 `*`를 쓴다: `~/.claude/plugins/cache/*/superpowers/*/skills/<이름>/SKILL.md`.

## 확인하기

실제 `~/.claude/agents`는 쓰지 않고, 임시 프로젝트 폴더로 확인한다.

```sh
P=$(mktemp -d); mkdir -p "$P/.claude/agents"; cp crew/*.md "$P/.claude/agents/"
cd "$P" && claude -p --model haiku --debug-file "$P/debug.log" "List the names of subagent types defined in this project's .claude/agents, comma separated."
grep 'does not recognize' "$P/debug.log"   # 직원마다 "displayName", "role", "avatar"만 나와야 한다
```

스킬을 실제로 읽는지는 그 직원에게 작은 일을 시키고 `--output-format stream-json --verbose` 출력에서 `SKILL.md`를 읽는 명령을 찾는다.

2026-11-28 확인 결과(Claude Code 2.1.332, Mac): 12명 모두 인식, 무시된 항목은 roster용 3개뿐. `writer`를 띄워 `humanize-scan`, `interfaces:better-writing`이 미리 불러와지는 것을 로그로 봤다. 나머지 직원의 스킬은 파일이 있는지만 확인했다.

## 같은 분야 직원 나누기 (2026-12-19)

같은 분야를 둘이 나눠 맡는 경우: 리뷰는 `reviewer`(일반)와 `security`(보안), QA는 `tester`(테스트 코드, 경계값)와 `desktop-qa`(실제 앱 창 조작).

새 스킬 출처(2026-12-19 설치, 사용자 전역): reanimate(NiazMorshed2007/reanimate), hyperframes와 hyperframes-cli(heygen-com/hyperframes), explainer-video(doorlessai/explainer-video), directing-stickman-videos(doorlessai/stickman-video-director), hallmark(Nutlope/hallmark)은 `npx skills add -g --agent claude-code`로 `~/.claude/skills`에 넣었다. Trail of Bits 플러그인 4개(static-analysis, differential-review, sharp-edges, supply-chain-risk-auditor)는 `claude plugin install <이름>@trailofbits`. choreograph, review-animations, animation-performance, web-design-guidelines, untangle-codebase는 `~/.agents/skills`에 이미 있던 것을 `~/.claude/skills`에 링크했다. reanimate, explainer-video, directing-stickman-videos는 처음 쓸 때 bun, Node 패키지, Chromium, ffmpeg 준비가 필요할 수 있다(직원은 설치하지 않고 보고한다).

## 3D CAD 직원 (2026-12-26)

전용 도구(build123d)를 써서 `cad`를 새로 뒀다. 파일(STEP, STL)까지만 만들고 슬라이싱과 출력은 맡지 않는다.

스킬은 모두 MIT이고 필요한 폴더만 `~/.claude/skills`에 복사했다. 다시 받으면 아래의 고친 곳도 다시 넣는다.

- `cad`, `fea`: earthtojake/text-to-cad 0.11.30(커밋 `284418e`). 플러그인으로 깔면 안 쓰는 스킬까지 9개가 모든 세션에 붙어서 두 폴더만 넣었다. 실행 프로그램은 `uv tool install --python 3.13 cad==0.11.30`으로 깔았다. 버전을 고정해야 스스로 올라가 스킬과 어긋나지 않는다. 사용 통계는 `cad telemetry off`로 껐다.
- `functional-3dprint-design`: tamer-afifi/3d-print-design-skill(커밋 `c354145`). `helpers/fit_test.py`를 CadQuery에서 build123d로 옮겼다.
- `print-prep`: kerryhatcher/cad-skills(커밋 `506bdce`). `printability.py`의 `BEDS`에 `ENDER5`(220×220×270) 한 줄을 더했다.

- `print-checklist`: 직접 만든 것(`skills/print-checklist/`). `scripts/install-crew.sh`가 `~/.claude/skills`에 링크한다. 실제로 난 출력 실수를 모으고, `gcode_check.py`가 이음매 위치, 속 채움 변화, 팬을 G-code에서 잰다. 달팽이는 슬라이싱을 하지 않으므로, 홈서버의 슬라이스 스크립트도 같은 검사기를 돌린다. 검사기를 고치면 서버에도 다시 복사한다.

처음에 쓰던 `cadquery`는 같은 일을 하는 `cad`로 바꾸면서 뺐다.
