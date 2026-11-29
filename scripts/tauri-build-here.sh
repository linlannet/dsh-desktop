#!/bin/zsh
# 打包 dsh-desktop 桌面应用（供任意工作目录调用）：先构建前端，再 tauri build
cd "$(dirname "$0")/.." || exit 1

# 注意：若 shell 环境设置了 NODE_ENV=production，npm 会跳过 devDependencies 安装，
# 导致 tsc/vite/vitest/tauri CLI 缺失、构建"一会儿好一会儿坏"。这里显式清除。
unset NODE_ENV
export npm_config_include=dev
export npm_config_omit=

# 依赖自检：缺 bin 时提示重新安装（不要用 npm ci 清理旧目录，环境 safe-delete 会拦截）
if [ ! -x node_modules/.bin/tsc ] || [ ! -x node_modules/.bin/vite ] || [ ! -x node_modules/.bin/tauri ]; then
  echo "[dsh-build] 开发依赖缺失，请先执行：NODE_ENV=development npm install" >&2
  exit 1
fi

npm run build || exit 1
npx tauri build "$@"
