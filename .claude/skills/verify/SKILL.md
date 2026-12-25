---
name: verify
description: roster에서 고친 것이 실제로 되는지 확인한다. 화면은 지어낸 데이터로 찍어서 보고, Rust는 디버그 실행 파일의 dump로 본다. src/나 src-tauri/를 고친 뒤, 끝났다고 말하기 전에 쓴다.
---

# roster 확인

앱을 띄우거나 설치하지 않는다. 사용자가 쓰는 창과 트레이에 끼어든다. 테스트 통과는 확인이 아니다. 아래에서 고친 것에 맞는 쪽을 한다. 화면과 Rust에 걸쳤으면 둘 다 한다.

## 화면 (`src/`)

```sh
node .claude/skills/verify/shots.mjs            # 전부
node .claude/skills/verify/shots.mjs home crew  # 고른 장면만
```

장면: `home` `narrow`(최소 폭 560) `dark` `empty` `org` `crew` `accounts` `settings` `notch`. 장면마다 PNG 경로가 한 줄씩 나온다. **고친 곳이 보이는 PNG를 Read로 직접 본다.** 레이아웃을 고쳤으면 `narrow`와 `dark`도 본다.

눌러야 보이는 상태는 `--run`에 브라우저 코드를 넣는다(async 함수 본문). `--query`, `--width`, `--height`, `--dark`, `--out <폴더>`도 있다.

```sh
node .claude/skills/verify/shots.mjs home --run 'document.querySelector(".toggle input").click()'
```

- `[call] 명령 {인자}`: 화면이 Rust에 보낸 쓰기 명령. 버튼을 고쳤으면 이 줄로 명령과 인자를 확인한다. 실제로는 아무것도 쓰지 않는다.
- `ERROR`가 있으면 종료 코드 1이다. 예외, 콘솔 오류, 가로 넘침, `mock.ts`에 없는 명령을 잡는다.
- 새 명령, 새 필드, 새 상태를 만들었으면 `mock.ts`에 지어낸 값으로 넣는다. 실제 `dump` 출력은 넣지 않는다(대화 내용이 섞인다).

## Rust (`src-tauri/`)

```sh
export PATH="$HOME/.cargo/bin:$PATH" D=$(mktemp -d)
cargo build --manifest-path src-tauri/Cargo.toml && ROSTER_DATA_DIR=$D src-tauri/target/debug/roster dump > $D/dump.json
jq '[.hosts[] | {label, connected, n: (.sessions | length)}]' $D/dump.json   # 고친 필드에 맞게 바꾼다
rm -r $D
```

실제 Paseo와 Claude 파일을 읽기만 한다(15초쯤). 대화 내용이 섞이니 고친 필드나 개수만 뽑고, 출력 전체를 보고, 로그, 커밋에 붙이지 않는다. 계정, 상태줄, 자동 실행, 직원 설치처럼 `~/.claude*`에 쓰는 기능은 실행하지 말고 `cargo test`까지만 하고, 직접 확인하지 못했다고 보고한다.

## 여기서 못 보는 것

노치 창의 위치와 크기, 트레이, 알림, Paseo 열기는 설치한 앱에서만 보인다. 확인하지 못한 것으로 적고 사용자에게 `scripts/install-mac.sh`를 권한다.

## 보고

무엇을 어떤 장면이나 명령으로 봤고 무엇이 보였는지 한 줄씩. 못 본 것도 적는다.
