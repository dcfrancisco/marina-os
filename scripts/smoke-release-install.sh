#!/usr/bin/env bash
set -euo pipefail

ARCHIVE="${1:?usage: $0 RELEASE_ARCHIVE [PREVIOUS_RELEASE_ARCHIVE]}"
PREVIOUS="${2:-}"
[[ $# -le 2 ]] || { echo "usage: $0 RELEASE_ARCHIVE [PREVIOUS_RELEASE_ARCHIVE]" >&2; exit 2; }
# Do not let a developer's shell select their real registry/config/model state.
for variable in $(compgen -v); do
  case "$variable" in TALVIK_*|MARINA_*|OID_*) unset "$variable" ;; esac
done
unset DYLD_LIBRARY_PATH LD_LIBRARY_PATH LLAMA_CPP_LIB_DIR
WORK="$(mktemp -d "${TMPDIR:-/tmp}/talvik-release-smoke.XXXXXX")"
PREFIX="$WORK/prefix"
STATE="$WORK/state"
SOCKET="$STATE/marina.sock"
stop_daemon() {
  if [[ -n "${DAEMON_PID:-}" ]]; then
    kill "$DAEMON_PID" 2>/dev/null || true
    wait "$DAEMON_PID" 2>/dev/null || true
    DAEMON_PID=""
  fi
}
cleanup() {
  stop_daemon
  rm -rf "$WORK"
}
trap cleanup EXIT

mkdir -p "$PREFIX" "$STATE/models" "$WORK/home"
export HOME="$WORK/home"
export TALVIK_HOME="$STATE" TALVIK_STATE_DIR="$STATE" TALVIK_MODEL_DIR="$STATE/models"
export TALVIK_SOCKET="$SOCKET" TALVIK_AUTO_DOWNLOAD=false TALVIK_AUTO_LOAD=false
export TALVIK_HTTP_ADDR=127.0.0.1:0
printf '%s\n' 'Talvik smoke test state' > "$WORK/state-reference"
cp "$WORK/state-reference" "$STATE/.qualification-state"
cp "$WORK/state-reference" "$STATE/models/.qualification-state"

check_state() {
  cmp "$WORK/state-reference" "$STATE/.qualification-state"
  cmp "$WORK/state-reference" "$STATE/models/.qualification-state"
}

check_archive_digest() {
  local archive="$1" expected actual
  if [[ -f "$archive.sha256" ]]; then
    read -r expected _ < "$archive.sha256"
    actual="$(shasum -a 256 < "$archive")"
    [[ "$expected" =~ ^[[:xdigit:]]{64}$ && "${actual%% *}" == "$expected" ]] || {
      echo "archive checksum mismatch: $archive" >&2; return 1;
    }
  fi
}

install_and_probe() {
  local archive="$1" phase="$2" payload="$WORK/$2/talvik" status="" ready=false library
  local healthy='"health"[[:space:]]*:[[:space:]]*"Healthy"'
  check_archive_digest "$archive"
  mkdir -p "$WORK/$phase"
  case "$archive" in
    *.tar.gz|*.tgz) tar -xzf "$archive" -C "$WORK/$phase" ;;
    *) echo "unsupported Unix archive: $archive" >&2; return 2 ;;
  esac
  [[ -x "$payload/bin/talvik" && -x "$payload/bin/talvikd" ]] || {
    echo "archive does not contain talvik/bin/talvik and talvikd" >&2; return 1;
  }
  (cd "$payload" && ./install-model-runner.sh --prefix "$PREFIX")
  cmp "$payload/bin/talvik" "$PREFIX/bin/talvik"
  cmp "$payload/bin/talvikd" "$PREFIX/bin/talvikd"
  for library in "$payload/lib/"lib{llama,ggml*,mtmd,oid-chat-template}.*; do
    if [[ -e "$library" ]]; then
      cmp "$library" "$PREFIX/lib/${library##*/}"
    fi
  done
  check_state

  "$PREFIX/bin/talvik" --help >/dev/null
  "$PREFIX/bin/talvik" --version
  "$PREFIX/bin/talvikd" --help >/dev/null
  "$PREFIX/bin/talvikd" >"$WORK/$phase-daemon.log" 2>&1 &
  DAEMON_PID=$!
  for _ in $(seq 1 30); do
    kill -0 "$DAEMON_PID" 2>/dev/null || break
    if status=$("$PREFIX/bin/talvik" --json status 2>/dev/null) &&
       [[ "$status" =~ $healthy ]]; then
      ready=true
      break
    fi
    sleep 1
  done
  [[ "$ready" == true ]] || {
    echo "$phase daemon did not reach healthy status" >&2; return 1;
  }
  printf '%s\n' "$status"
  "$PREFIX/bin/talvik" --json models >/dev/null
  stop_daemon
  check_state
}

if [[ -n "$PREVIOUS" ]]; then
  install_and_probe "$PREVIOUS" previous
fi
install_and_probe "$ARCHIVE" candidate
"$WORK/candidate/talvik/install-model-runner.sh" --prefix "$PREFIX" --uninstall
[[ ! -e "$PREFIX/bin/talvik" && ! -e "$PREFIX/bin/talvikd" ]]
check_state
echo "Talvik release install smoke: PASS"
