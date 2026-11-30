#!/bin/bash
# DSH Desktop — Rust 模式一键启动（开发环境）
#
# 作用：以 ManagedRust 方式启动桌面端——由 Tauri 壳负责拉起 dsh-runtime sidecar，
#       本脚本只负责「环境变量 + sidecar 构建/复制 + 桌面进程拉起」，不直接启动 sidecar。
#
# 用法：
#   ./start-rust.sh                 # fake 模型 + clock 审批策略（默认，免 API Key 可跑通对话/审批）
#   DEEPSEEK_API_KEY=sk-xxx ./start-rust.sh   # 使用 DeepSeek 真实模型
#   DSH_MODEL=deepseek DEEPSEEK_API_KEY=sk-xxx ./start-rust.sh
#
# 可覆盖的环境变量：
#   DSH_RUST_DIR        dsh-rust 仓库路径（默认 ../dsh-rust）
#   DSH_MODEL           fake | deepseek（默认：有 DEEPSEEK_API_KEY 用 deepseek，否则 fake）
#   DSH_FAKE_SCRIPT     fake 模型脚本 echo | tool（默认 tool，用于演示工具审批）
#   DSH_TOOL_POLICY     工具策略 JSON 路径（默认生成 clock=approve 的策略）
#   DSH_WORKSPACE_ROOT  read_file 允许根（默认当前目录）
#   DSH_RUST_BIN        显式指定 sidecar 二进制（设置后跳过构建/复制）

set -euo pipefail
cd "$(dirname "$0")" || exit 1
ROOT="$(pwd)"
APP_SUPPORT="$HOME/Library/Application Support/net.linlan.desktop"
RECORD="$APP_SUPPORT/agent-runtime.json"

echo "=========================================="
echo " DSH Desktop · Rust 模式启动"
echo "=========================================="

# ---- 0. 关键环境变量：强制 Managed + Rust，避免复用 8090 外部 Java 服务 ----
export DSH_AGENT_MODE=managed
export DSH_AGENT_RUNTIME=rust
export DSH_MODEL="${DSH_MODEL:-$([ -n "${DEEPSEEK_API_KEY:-}" ] && echo deepseek || echo fake)}"
export DSH_FAKE_SCRIPT="${DSH_FAKE_SCRIPT:-tool}"
export DSH_STORE="${DSH_STORE:-sqlite}"
export DSH_APPROVAL_TIMEOUT_S="${DSH_APPROVAL_TIMEOUT_S:-180}"
export DSH_APPROVAL_ON_TIMEOUT="${DSH_APPROVAL_ON_TIMEOUT:-deny}"
export DSH_WORKSPACE_ROOT="${DSH_WORKSPACE_ROOT:-$ROOT}"
DSH_RUST_DIR="${DSH_RUST_DIR:-$ROOT/../dsh-rust}"

# 默认审批策略：clock 需要审批，其余工具放行（真实模型下同样生效，可用 DSH_TOOL_POLICY 覆盖）
if [ -z "${DSH_TOOL_POLICY:-}" ]; then
  DSH_TOOL_POLICY="${TMPDIR:-/tmp}/dsh-rust-tool-policy.json"
  cat > "$DSH_TOOL_POLICY" <<'JSON'
{
  "rules": [
    { "tool": "clock", "action": "approve", "reason": "Rust 模式默认策略：clock 需人工审批" },
    { "tool": "*", "action": "allow" }
  ],
  "default": "allow"
}
JSON
fi
export DSH_TOOL_POLICY

# ---- 1. 清理上一次 dev 实例与遗留 sidecar（不动已安装的 DSH Desktop.app）----
if [ -f "$RECORD" ]; then
  OLD_PID="$(/usr/bin/python3 -c "import json;print(json.load(open('$RECORD')).get('pid',''))" 2>/dev/null || true)"
  if [ -n "$OLD_PID" ] && kill -0 "$OLD_PID" 2>/dev/null; then
    OLD_CMD="$(ps -ww -o command= -p "$OLD_PID" 2>/dev/null || true)"
    case "$OLD_CMD" in
      *dsh-runtime*)
        echo "[1/4] 停止遗留 dsh-runtime (pid=$OLD_PID)"
        kill -TERM "$OLD_PID" 2>/dev/null || true
        sleep 2
        kill -KILL "$OLD_PID" 2>/dev/null || true
        ;;
      *) echo "[1/4] 运行记录属于其它进程，跳过" ;;
    esac
  fi
  rm -f "$RECORD"
fi
if pgrep -f "target/debug/dsh-desktop" >/dev/null 2>&1; then
  echo "      停止旧 dev 桌面实例"
  pkill -f "target/debug/dsh-desktop" 2>/dev/null || true
  sleep 1
fi

# ---- 2. 准备 sidecar 二进制（显式 DSH_RUST_BIN 时跳过）----
if [ -z "${DSH_RUST_BIN:-}" ]; then
  BIN_RELEASE="$DSH_RUST_DIR/target/release/dsh-runtime"
  BIN_DEBUG="$DSH_RUST_DIR/target/debug/dsh-runtime"
  if [ ! -f "$BIN_RELEASE" ] && [ ! -f "$BIN_DEBUG" ]; then
    echo "[2/4] 构建 dsh-runtime（release）"
    cargo build --release -p dsh-runtime --manifest-path "$DSH_RUST_DIR/Cargo.toml"
  else
    echo "[2/4] 复用已有 dsh-runtime 二进制"
  fi
  # 复制到 resources/agent/dsh-runtime（tauri 资源映射与打包都依赖它）
  DSH_RUST_DIR="$DSH_RUST_DIR" node scripts/agent.mjs rust
else
  echo "[2/4] 使用 DSH_RUST_BIN=$DSH_RUST_BIN"
  export DSH_RUST_BIN
fi

# ---- 3. 拉起桌面进程（Tauri 壳会自动 spawn sidecar 并注入 --bind/--api-key/--data-dir）----
echo "[3/4] 启动桌面端（Rust 模式）"
echo "      DSH_AGENT_MODE=$DSH_AGENT_MODE  DSH_AGENT_RUNTIME=$DSH_AGENT_RUNTIME"
echo "      DSH_MODEL=$DSH_MODEL  DSH_FAKE_SCRIPT=$DSH_FAKE_SCRIPT"
echo "      DSH_TOOL_POLICY=$DSH_TOOL_POLICY"
npm run tauri dev &
DEV_PID=$!
trap 'kill "$DEV_PID" 2>/dev/null || true' EXIT

# ---- 4. 等待就绪并输出证据（端口 / pid / 日志位置）----
echo "[4/4] 等待 sidecar 就绪…"
READY=""
for _ in $(seq 1 90); do
  if grep -q "dsh-runtime" "$RECORD" 2>/dev/null; then READY=1; break; fi
  if ! kill -0 "$DEV_PID" 2>/dev/null; then
    echo "桌面进程提前退出，请检查上方日志"
    exit 1
  fi
  sleep 1
done
if [ -n "$READY" ]; then
  echo "✅ Rust 模式已就绪："
  cat "$RECORD"
  echo
  echo "日志：$APP_SUPPORT/logs/agent-rust.log"
  echo "退出：托盘「退出」或 Cmd+Q（会 SIGTERM sidecar 并清理运行记录）"
else
  echo "⚠️ 90s 内未检测到 sidecar，请查看 $APP_SUPPORT/logs/agent-rust.log"
fi

wait "$DEV_PID"
