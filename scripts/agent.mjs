import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { copyFile, mkdir, readdir, stat } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";

// 跨平台替代 package.json 里原来的 POSIX 脚本：
//   agent:build  = cd "${DSH_JAVA_DIR:-../dsh-java}" && mvn -DskipTests package
//   agent:copy   = cp "${DSH_JAVA_DIR:-../dsh-java}"/dsh-java-app/target/dsh-java-app-*-exec.jar resources/agent/dsh-java-app.jar
//   agent:verify = test -f resources/agent/dsh-java-app.jar
const command = process.argv[2];
const javaDir = resolve(process.env.DSH_JAVA_DIR || "../dsh-java");
const appTarget = join(javaDir, "dsh-java-app", "target");
const jarDest = resolve("resources", "agent", "dsh-java-app.jar");

async function build() {
  // Windows 上 npm 的 PATH 暴露的是 mvn.cmd，Unix 是 mvn；显式命令避免 shell:true 的转义风险
  const mvn = process.platform === "win32" ? "mvn.cmd" : "mvn";
  const result = spawnSync(mvn, ["-DskipTests", "package"], {
    cwd: javaDir,
    stdio: "inherit",
    shell: false,
  });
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

async function verify() {
  if (!existsSync(jarDest)) {
    throw new Error(`缺少 agent JAR：${jarDest}`);
  }
  console.log(`agent JAR 已就绪：${jarDest}`);
}

try {
  if (command === "build") await build();
  else if (command === "copy") await copyJar();
  else if (command === "verify") await verify();
  else throw new Error(`未知命令：${command}（可用：build / copy / verify）`);
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
