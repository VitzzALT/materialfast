#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"
BIN="$PROJECT_DIR/target/debug/tubefast"
LOG_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/materialfast-dev"
LOG_FILE="$LOG_DIR/build.log"

mkdir -p "$LOG_DIR"
cd "$PROJECT_DIR"

notify_error() {
  local msg="$1"
  if command -v notify-send >/dev/null 2>&1; then
    notify-send -a "Materialfast (Dev)" -u critical "Materialfast (Dev) - Falha na compilação" "$msg" || true
  fi
  if command -v zenity >/dev/null 2>&1; then
    zenity --error --title="Materialfast (Dev)" --text="$msg\n\nLog: $LOG_FILE" --width=500 >/dev/null 2>&1 || true
    return 0
  fi
  if command -v kdialog >/dev/null 2>&1; then
    kdialog --error "$msg\n\nLog: $LOG_FILE" --title "Materialfast (Dev)" >/dev/null 2>&1 || true
    return 0
  fi
  if command -v gxmessage >/dev/null 2>&1; then
    gxmessage -center -title "Materialfast (Dev)" "$msg\n\nLog: $LOG_FILE" >/dev/null 2>&1 || true
    return 0
  fi
  # Fallback: try opening terminal only if a terminal emulator is available.
  if command -v x-terminal-emulator >/dev/null 2>&1; then
    x-terminal-emulator -e bash -lc "echo 'Materialfast (Dev) - Falha na compilação'; echo; cat '$LOG_FILE'; echo; echo 'Pressione Enter para fechar...'; read -r" >/dev/null 2>&1 || true
  elif command -v xdg-open >/dev/null 2>&1; then
    xdg-open "$LOG_FILE" >/dev/null 2>&1 || true
  fi
}

echo "==> Materialfast (Dev): compilando em $PROJECT_DIR" > "$LOG_FILE"
echo "==> $(date -Is)" >> "$LOG_FILE"

CARGO_BIN=""
if command -v cargo >/dev/null 2>&1; then
  CARGO_BIN="$(command -v cargo)"
elif [ -x "$HOME/.cargo/bin/cargo" ]; then
  CARGO_BIN="$HOME/.cargo/bin/cargo"
fi

if [ -z "$CARGO_BIN" ]; then
  msg="Rust/Cargo não foi encontrado. Instale o Rust (https://rustup.rs) ou verifique se 'cargo' está no PATH ou em \$HOME/.cargo/bin/cargo."
  echo "==> $msg" >> "$LOG_FILE"
  notify_error "$msg"
  exit 1
fi

echo "==> Usando cargo: $CARGO_BIN" >> "$LOG_FILE"

if ! "$CARGO_BIN" build >> "$LOG_FILE" 2>&1; then
  echo "==> Compilação falhou. Veja $LOG_FILE" >> "$LOG_FILE"
  notify_error "A compilação falhou. O binário antigo não será executado."
  exit 1
fi

if [ ! -x "$BIN" ]; then
  echo "==> Binário não encontrado: $BIN" >> "$LOG_FILE"
  notify_error "Binário compilado não encontrado: $BIN"
  exit 1
fi

# Preserve dev profile isolation. Pass through extra args.
if [ "${MATERIALFAST_DEV_NOEXEC:-0}" = "1" ]; then
  echo "NOEXEC:$BIN --profile dev $*" >> "$LOG_FILE"
  exit 0
fi

exec "$BIN" --profile dev "$@"
