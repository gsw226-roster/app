#!/bin/sh
# Builds a release and installs it as /Applications/roster.app, then starts it.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

# A stable signing identity keeps macOS permissions (notifications, Documents access)
# across updates; an ad-hoc signature makes macOS ask again after every rebuild.
if [ -z "$APPLE_SIGNING_IDENTITY" ]; then
  APPLE_SIGNING_IDENTITY=$(security find-identity -v -p codesigning | awk -F'"' '/Apple Development|Developer ID Application/ {print $2; exit}')
fi
if [ -n "$APPLE_SIGNING_IDENTITY" ]; then
  export APPLE_SIGNING_IDENTITY
else
  echo "서명 인증서를 찾지 못해 임시 서명으로 빌드합니다." >&2
fi

npm run tauri build

APP=/Applications/roster.app
pkill -f "$APP/Contents/MacOS/roster" || true
# Opening while the old process is still exiting fails with LaunchServices error -600.
while pgrep -f "$APP/Contents/MacOS/roster" >/dev/null; do sleep 0.2; done
rm -rf "$APP"
ditto src-tauri/target/release/bundle/macos/roster.app "$APP"
# LaunchServices can still refuse (-600) for a moment after the old process exits.
for i in 1 2 3 4 5; do open "$APP" && break; sleep 2; done
echo "설치했습니다: $APP"
