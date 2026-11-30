import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { chmod, copyFile, mkdir, readdir, stat } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";

// 跨平台替代 package.json 里原来的 POSIX 脚本：
//   agent:build  = cd "${DSH_JAVA_DIR:-../dsh-java}" && mvn -DskipTests package
//   agent:copy   = cp "${DSH_JAVA_DIR:-../dsh-java}"/dsh-java-app/target/dsh-java-app-*-exec.jar resources/agent/dsh-java-app.jar
//   agent:rust   = cp "${DSH_RUST_DIR:-../dsh-rust}"/target/{release,debug}/dsh-runtime resources/agent/dsh-runtime
//   agent:verify = test -f resources/agent/dsh-java-app.jar && test -f resources/agent/dsh-runtime
const command = process.argv[2];
const javaDir = resolve(process.env.DSH_JAVA_DIR || "../dsh-java");
const appTarget = join(javaDir, "dsh-java-app", "target");
const jarDest = resolve("resources", "agent", "dsh-java-app.jar");
const rustDir = resolve(process.env.DSH_RUST_DIR || "../dsh-rust");
const rustDest = resolve("resources", "agent", "dsh-runtime");

async function build() {
  // Windows: .cmd 批处理必须经 cmd.exe /c 执行（spawnSync 直接跑 .cmd 会 EINVAL）
  // Unix: 直接执行 mvn
  const isWin = process.platform === "win32";
  const args = ["-DskipTests", "package"];
  const result = isWin
    ? spawnSync("cmd.exe", ["/c", "mvn", ...args], { cwd: javaDir, stdio: "inherit" })
    : spawnSync("mvn", args, { cwd: javaDir, stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

async function copyJar() {
  let names;
  try {
    names = await readdir(appTarget);
  } catch (e) {
    throw new Error(`读取 dsh-java 构建目录失败：${appTarget}（${e.message}）`);
  }
  const jars = names.filter((name) => /^dsh-java-app-.*-exec\.jar$/.test(name));
  if (jars.length === 0) {
    throw new Error(`未找到 dsh-java-app-*-exec.jar：${appTarget}`);
  }
  // 多版本残留时取最近修改的一个
  let newest = jars[0];
  let newestTime = 0;
  for (const name of jars) {
    const info = await stat(join(appTarget, name));
    if (info.mtimeMs > newestTime) {
      newest = name;
      newestTime = info.mtimeMs;
    }
  }
  await mkdir(dirname(jarDest), { recursive: true });
  await copyFile(join(appTarget, newest), jarDest);
  console.log(`已复制 ${basename(newest)} → ${jarDest}`);
}

async function copyRust() {
  const candidates = [
    join(rustDir, "target", "release", "dsh-runtime"),
    join(rustDir, "target", "release", "dsh-runtime.exe"),
    join(rustDir, "target", "debug", "dsh-runtime"),
    join(rustDir, "target", "debug", "dsh-runtime.exe"),
  ];
  const source = candidates.find((candidate) => existsSync(candidate));
  if (!source) {
    throw new Error(`未找到 dsh-runtime 二进制：${candidates[0]}（请先在 dsh-rust 执行 cargo build --release）`);
  }
  await mkdir(dirname(rustDest), { recursive: true });
  // 统一去掉 .exe 后缀：Windows 也能按完整路径直接执行，跨平台资源映射保持一致
  await copyFile(source, rustDest);
  if (process.platform !== "win32") {
    await chmod(rustDest, 0o755);
  }
  console.log(`已复制 ${basename(source)} → ${rustDest}`);
}

async function verify() {
  if (!existsSync(jarDest)) {
    throw new Error(`缺少 agent JAR：${jarDest}`);
  }
  if (!existsSync(rustDest)) {
    throw new Error(`缺少 Rust sidecar：${rustDest}`);
  }
  console.log(`agent JAR 已就绪：${jarDest}`);
  console.log(`agent sidecar 已就绪：${rustDest}`);
}

try {
  if (command === "build") await build();
  else if (command === "copy") await copyJar();
  else if (command === "rust") await copyRust();
  else if (command === "verify") await verify();
  else throw new Error(`未知命令：${command}（可用：build / copy / rust / verify）`);
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
