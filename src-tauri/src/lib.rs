use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, RunEvent, State, WindowEvent,
};
use tauri_plugin_process::init as process_plugin;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ServiceState {
    status: String,
    port: Option<u16>,
    jar_path: Option<String>,
    message: String,
    runtime_status: String,
    runtime_source: Option<String>,
    java_path: Option<String>,
    java_version: Option<String>,
    /// 本机鉴权 API Key（启动时随机生成，注入 JAR 的 harness.auth.api-keys）。
    /// None 表示该实例以无鉴权模式运行（兼容手动 standalone 启动等场景）。
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GitBranchState {
    branch: String,
    detached: bool,
}

#[derive(Clone, Serialize)]
struct GitBranchesState {
    current: String,
    branches: Vec<String>,
}

#[derive(Clone, Serialize)]
struct WorkspaceSelection {
    name: String,
    path: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalFileSelection {
    name: String,
    path: String,
    mime_type: String,
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct GitChangeSummary {
    is_repo: bool,
    branch: String,
    /// 仓库根目录（GitChangedFile.path 相对于它），前端用它拼出绝对路径打开 Diff
    repo_root: String,
    insertions: u64,
    deletions: u64,
    files: Vec<GitChangedFile>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GitChangedFile {
    status: String,
    path: String,
    insertions: Option<u64>,
    deletions: Option<u64>,
}

#[derive(Deserialize, Serialize)]
struct AgentRuntimeRecord {
    pid: u32,
    port: u16,
    /// 智能体可执行文件路径：Java 模式为 JAR，Rust 模式为 dsh-runtime 二进制。
    jar_path: String,
}

/// 智能体进程句柄。
/// Managed = 由桌面壳拉起的内嵌 JAR（H2 standalone，旧链路，保留兼容）；
/// ManagedRust = 由桌面壳拉起的 dsh-runtime sidecar（0.2.3 推荐路径，不依赖 Java）；
/// External = 复用外部已启动的服务（例如手动以 MySQL profile 跑在 8090 的实例），壳不再托管进程。
enum RuntimeHandle {
    Managed {
        child: Child,
        runtime_path: PathBuf,
        java_runtime: JavaRuntime,
    },
    ManagedRust {
        child: Child,
        runtime_path: PathBuf,
        binary_path: PathBuf,
    },
    External {
        base_url: String,
    },
}

struct AgentRuntime {
    handle: RuntimeHandle,
    port: u16,
    jar_path: Option<PathBuf>,
    /// 本机鉴权 API Key：Managed 模式下随机生成并注入 JAR；
    /// External 模式下取自 DSH_AGENT_API_KEY（外部服务未启用鉴权时为 None）。
    api_key: Option<String>,
}

struct AgentRuntimeState(Mutex<Option<AgentRuntime>>);

#[derive(Clone)]
struct JavaRuntime {
    path: PathBuf,
    source: String,
    version: String,
}

struct RuntimeCheck {
    status: String,
    source: Option<String>,
    java_path: Option<String>,
    java_version: Option<String>,
    message: String,
    runtime: Option<JavaRuntime>,
}

/// 停止托管子进程：先 SIGTERM 等待 ≤10s 优雅退出，再 SIGKILL 兜底。
/// dsh-runtime 收到 SIGTERM 会停监督器、停插件宿主、排空在途 run 后 exit 0；
/// Java JAR 同样支持优雅关闭。兜底强杀确保不留下孤儿进程。
fn stop_child(mut child: Child) {
    let pid = child.id();
    terminate_pid(pid);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
            // 查询失败也走兜底强杀，避免进程残留
            _ => break,
        }
    }
    force_kill_pid(pid);
    let _ = child.kill();
    let _ = child.wait();
}

impl Drop for AgentRuntimeState {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.get_mut().unwrap().take() {
            match runtime.handle {
                RuntimeHandle::Managed { child, runtime_path, .. }
                | RuntimeHandle::ManagedRust { child, runtime_path, .. } => {
                    stop_child(child);
                    let _ = fs::remove_file(runtime_path);
                }
                RuntimeHandle::External { .. } => {}
            }
        }
    }
}

fn shutdown_runtime(state: &AgentRuntimeState) {
    let mut guard = state.0.lock().unwrap();
    if let Some(runtime) = guard.take() {
        // External 模式只断开连接，不终止外部进程（那是用户自己启动的服务）
        match runtime.handle {
            RuntimeHandle::Managed { child, runtime_path, .. }
            | RuntimeHandle::ManagedRust { child, runtime_path, .. } => {
                stop_child(child);
                let _ = fs::remove_file(runtime_path);
            }
            RuntimeHandle::External { .. } => {}
        }
    }
}

/// 外部智能体服务地址：设置 DSH_AGENT_URL（如 http://127.0.0.1:8090 或 8090）后，
/// 桌面端直接复用该服务，不再拉起内嵌 JAR（可用于连手动启动的 MySQL 实例）。
fn external_target() -> Result<Option<(u16, String)>, String> {
    let raw = match std::env::var("DSH_AGENT_URL") {
        Ok(value) => value,
        Err(_) => return Ok(None),
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let (host, port) = match raw.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() => (host, port),
        _ => ("127.0.0.1", raw),
    };
    let host = match host.split_once("://") {
        Some((_, rest)) => rest,
        None => host,
    };
    let host = host.trim_end_matches('/');
    let host = if host.is_empty() { "127.0.0.1" } else { host };
    let port: u16 = port
        .parse()
        .map_err(|_| format!("DSH_AGENT_URL 端口无效：{raw}"))?;
    Ok(Some((port, format!("http://{host}:{port}"))))
}

/// 探测指定主机端口是否可 TCP 连通（短超时），用于默认降级判断。
/// 仅做端口可达性探测，不依赖具体 HTTP 端点，本地连接几乎零延迟。
fn is_port_reachable(host: &str, port: u16) -> bool {
    use std::net::ToSocketAddrs;
    use std::time::Duration;
    let addr = match (host, port).to_socket_addrs() {
        Ok(mut iter) => match iter.next() {
            Some(addr) => addr,
            None => return false,
        },
        Err(_) => return false,
    };
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(800)).is_ok()
}

/// 探测 PID 实际状态：kill -0 会把僵尸进程（已死、等待父进程回收）误判为存活，
/// 导致清理逻辑对僵尸发 TERM 永远无效而报"无法清理旧智能体进程"。
/// 因此用 ps 读取进程状态与命令行：不存在/僵尸 → 不算存活；
/// 命令行与智能体 jar 无关 → 视为 PID 复用被无关进程占用。
fn probe_pid(pid: u32) -> PidProbe {
    #[cfg(unix)]
    {
        let output = Command::new("ps")
            .args(["-o", "stat=,command=", "-p", &pid.to_string()])
            .output();
        match output {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                let mut parts = text.splitn(2, char::is_whitespace);
                let stat = parts.next().unwrap_or("").trim().to_string();
                let command = parts.next().unwrap_or("").trim().to_string();
                if stat.is_empty() {
                    return PidProbe::Gone;
                }
                if stat.starts_with('Z') {
                    return PidProbe::Zombie;
                }
                let ours = command.contains("dsh-java-app")
                    || command.contains("dsh-java")
                    || command.contains("dsh-runtime")
                    || command.ends_with("java");
                if ours {
                    PidProbe::Ours
                } else {
                    PidProbe::Foreign(command)
                }
            }
            _ => PidProbe::Gone,
        }
    }

    #[cfg(windows)]
    {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output();
        match output {
            Ok(output) => {
                let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
                if !text.contains(&pid.to_string()) {
                    return PidProbe::Gone;
                }
                let ours = text.contains("java") || text.contains("dsh-runtime");
                if ours {
                    PidProbe::Ours
                } else {
                    PidProbe::Foreign(text)
                }
            }
            _ => PidProbe::Gone,
        }
    }
}

enum PidProbe {
    Gone,
    Zombie,
    Ours,
    Foreign(String),
}

fn pid_is_alive(pid: u32) -> bool {
    !matches!(probe_pid(pid), PidProbe::Gone | PidProbe::Zombie)
}

fn terminate_pid(pid: u32) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status();
    }
}

fn force_kill_pid(pid: u32) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status();
    }
}

/// 等待进程退出；已返回 true 表示确认退出，false 表示超时仍存活
fn wait_pid_gone(pid: u32, attempts: usize) -> bool {
    for _ in 0..attempts {
        if !pid_is_alive(pid) {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    !pid_is_alive(pid)
}

fn cleanup_stale_runtime(runtime_path: &PathBuf) -> Result<(), String> {
    let record = match fs::read_to_string(runtime_path) {
        Ok(contents) => serde_json::from_str::<AgentRuntimeRecord>(&contents).ok(),
        Err(_) => None,
    };

    if let Some(record) = record {
        match probe_pid(record.pid) {
            // 进程已退出或为僵尸：僵尸无法被信号终结，直接视为可清理
            PidProbe::Gone | PidProbe::Zombie => {}
            PidProbe::Foreign(command) => {
                // PID 已被无关进程复用：不动它，直接清掉过期记录继续启动
                eprintln!(
                    "[agent-runtime] 运行记录 PID {} 已被无关进程占用（{}），跳过清理",
                    record.pid,
                    command
                );
            }
            PidProbe::Ours => {
                terminate_pid(record.pid);
                if !wait_pid_gone(record.pid, 30) {
                    force_kill_pid(record.pid);
                    if !wait_pid_gone(record.pid, 30) {
                        return Err(format!("无法清理旧智能体进程（PID {}）", record.pid));
                    }
                }
            }
        }
    }

    fs::remove_file(runtime_path)
        .or_else(|error| if error.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(error) })
        .map_err(|error| format!("清理智能体运行记录失败：{error}"))
}

fn persist_runtime(runtime_path: &Path, child: &Child, port: u16, jar_path: &Path) -> Result<(), String> {
    let record = AgentRuntimeRecord {
        pid: child.id(),
        port,
        jar_path: jar_path.display().to_string(),
    };
    let temporary_path = runtime_path.with_extension("json.tmp");
    let contents = serde_json::to_vec_pretty(&record).map_err(|error| format!("写入智能体运行记录失败：{error}"))?;
    fs::write(&temporary_path, contents).map_err(|error| format!("写入智能体运行记录失败：{error}"))?;
    fs::rename(temporary_path, runtime_path).map_err(|error| format!("保存智能体运行记录失败：{error}"))
}

fn default_state(message: &str) -> ServiceState {
    ServiceState {
        status: "stopped".to_string(),
        port: None,
        jar_path: None,
        message: message.to_string(),
        runtime_status: "unknown".to_string(),
        runtime_source: None,
        java_path: None,
        java_version: None,
        api_key: None,
    }
}

fn state_with_runtime(
    status: &str,
    port: Option<u16>,
    jar_path: Option<String>,
    message: String,
    runtime: &RuntimeCheck,
) -> ServiceState {
    ServiceState {
        status: status.to_string(),
        port,
        jar_path,
        message,
        runtime_status: runtime.status.clone(),
        runtime_source: runtime.source.clone(),
        java_path: runtime.java_path.clone(),
        java_version: runtime.java_version.clone(),
        api_key: None,
    }
}

fn running_state(runtime: &AgentRuntime, message: String) -> ServiceState {
    match &runtime.handle {
        RuntimeHandle::Managed { java_runtime, .. } => ServiceState {
            status: "running".to_string(),
            port: Some(runtime.port),
            jar_path: runtime.jar_path.as_ref().map(|p| p.display().to_string()),
            message,
            runtime_status: "ready".to_string(),
            runtime_source: Some(java_runtime.source.clone()),
            java_path: Some(java_runtime.path.display().to_string()),
            java_version: Some(java_runtime.version.clone()),
            api_key: runtime.api_key.clone(),
        },
        RuntimeHandle::ManagedRust { binary_path, .. } => ServiceState {
            status: "running".to_string(),
            port: Some(runtime.port),
            jar_path: Some(binary_path.display().to_string()),
            message,
            runtime_status: "ready".to_string(),
            runtime_source: Some("rust-managed".to_string()),
            java_path: None,
            java_version: None,
            api_key: runtime.api_key.clone(),
        },
        RuntimeHandle::External { .. } => ServiceState {
            status: "running".to_string(),
            port: Some(runtime.port),
            jar_path: None,
            message,
            runtime_status: "ready".to_string(),
            runtime_source: Some("external".to_string()),
            java_path: None,
            java_version: None,
            api_key: runtime.api_key.clone(),
        },
    }
}

fn locate_agent_jar(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("DSH_AGENT_JAR") {
        let path = PathBuf::from(path);
        if path.exists() {
            return Ok(path);
        }
        return Err(format!("DSH_AGENT_JAR 指向的文件不存在：{}", path.display()));
    }

    if let Ok(resource_dir) = app.path().resource_dir() {
        let path = resource_dir.join("agent/dsh-java-app.jar");
        if path.exists() {
            return Ok(path);
        }
    }

    let development_resource_jar =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../resources/agent/dsh-java-app.jar");
    if development_resource_jar.exists() {
        return Ok(development_resource_jar);
    }

    let development_jar = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../dsh-java/dsh-java-app/target/dsh-java-app.jar");
    if development_jar.exists() {
        return Ok(development_jar);
    }

    Err("未找到智能体 JAR。请先执行 npm run agent:prepare，或设置 DSH_AGENT_JAR。".to_string())
}

fn runtime_java_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    }
}

fn bundled_java_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    if let Ok(resource_dir) = app.path().resource_dir() {
        let path = resource_dir.join("agent/runtime/bin").join(runtime_java_name());
        if path.is_file() {
            return Some(path);
        }
    }

    let development_runtime = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../resources/agent/runtime/bin")
        .join(runtime_java_name());
    development_runtime.is_file().then_some(development_runtime)
}

fn parse_java_version(output: &[u8]) -> Option<(String, u32)> {
    let text = String::from_utf8_lossy(output);
    let raw_version = text
        .split_once("version \"")
        .and_then(|(_, rest)| rest.split_once('"').map(|(version, _)| version.to_string()))
        .or_else(|| {
            text.split_whitespace()
                .map(|token| token.trim_matches(['"', '\'']))
                .find(|token| token.chars().next().is_some_and(|character| character.is_ascii_digit()))
                .map(ToString::to_string)
        })?;

    let major_text = raw_version
        .strip_prefix("1.")
        .unwrap_or(&raw_version)
        .split(['.', '-'])
        .next()?;
    let major = major_text.parse::<u32>().ok()?;
    Some((raw_version, major))
}

fn runtime_source_message(source: &str, version: &str, path: &str) -> String {
    match source {
        "bundled" => format!("已使用应用内置 Java {version} Runtime"),
        "custom" => format!("已使用 DSH_AGENT_JAVA 指定的 Java {version}"),
        _ => format!("未找到应用内置 Runtime，当前使用系统 Java {version}：{path}"),
    }
}

fn missing_runtime_check(message: &str) -> RuntimeCheck {
    RuntimeCheck {
        status: "missing".to_string(),
        source: None,
        java_path: None,
        java_version: None,
        message: message.to_string(),
        runtime: None,
    }
}

fn inspect_java(path: PathBuf, source: &str) -> RuntimeCheck {
    let java_path = path.display().to_string();
    let output = Command::new(&path).arg("-version").output();
    let output = match output {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return RuntimeCheck {
                status: "missing".to_string(),
                source: Some(source.to_string()),
                java_path: (source != "system").then_some(java_path),
                java_version: None,
                message: "未检测到可用的 Java Runtime。发布版应包含应用内置 Java 17；请重新安装应用。".to_string(),
                runtime: None,
            };
        }
        Err(error) => {
            return RuntimeCheck {
                status: "invalid".to_string(),
                source: Some(source.to_string()),
                java_path: Some(java_path.clone()),
                java_version: None,
                message: format!("Java Runtime 无法启动：{java_path}（{error}）"),
                runtime: None,
            };
        }
    };

    let version_output = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    let parsed_version = parse_java_version(&version_output);
    let Some((version, major)) = parsed_version else {
        return RuntimeCheck {
            status: "invalid".to_string(),
            source: Some(source.to_string()),
            java_path: Some(java_path.clone()),
            java_version: None,
            message: format!("无法识别 Java Runtime 版本：{java_path}"),
            runtime: None,
        };
    };

    if !output.status.success() {
        return RuntimeCheck {
            status: "invalid".to_string(),
            source: Some(source.to_string()),
            java_path: Some(java_path.clone()),
            java_version: Some(version),
            message: format!("Java Runtime 启动检查失败：{java_path}"),
            runtime: None,
        };
    }

    if major < 17 {
        return RuntimeCheck {
            status: "too_old".to_string(),
            source: Some(source.to_string()),
            java_path: Some(java_path.clone()),
            java_version: Some(version.clone()),
            message: format!("检测到 Java {version}，智能体服务需要 Java 17 或更高版本。"),
            runtime: None,
        };
    }

    RuntimeCheck {
        status: "ready".to_string(),
        source: Some(source.to_string()),
        java_path: Some(java_path.clone()),
        java_version: Some(version.clone()),
        message: runtime_source_message(source, &version, &java_path),
        runtime: Some(JavaRuntime {
            path,
            source: source.to_string(),
            version,
        }),
    }
}

fn inspect_java_runtime(app: &tauri::AppHandle) -> RuntimeCheck {
    if let Ok(path) = std::env::var("DSH_AGENT_JAVA") {
        return inspect_java(PathBuf::from(path), "custom");
    }

    if let Some(path) = bundled_java_path(app) {
        return inspect_java(path, "bundled");
    }

    if cfg!(debug_assertions) {
        return inspect_java(PathBuf::from("java"), "system");
    }

    missing_runtime_check("发布包未包含应用内置 Java 17 Runtime，请重新运行 npm run agent:prepare 后构建。")
}

fn find_free_port() -> Result<u16, String> {
    TcpListener::bind(("127.0.0.1", 0))
        .map(|listener| listener.local_addr().map(|addr| addr.port()).unwrap_or(8090))
        .map_err(|error| format!("分配端口失败：{error}"))
}

/// 生成 256 位随机本机鉴权 key（hex）。
/// 用 OS 随机源（/dev/urandom、BCryptGenRandom 等），无需额外依赖。
fn generate_api_key() -> Result<String, String> {
    use std::sync::OnceLock;
    static RNG_ERR: OnceLock<String> = OnceLock::new();

    #[cfg(unix)]
    fn random_bytes(buffer: &mut [u8]) -> Result<(), ()> {
        use std::io::Read;
        let mut file = fs::File::open("/dev/urandom").map_err(|_| ())?;
        file.read_exact(buffer).map_err(|_| ())
    }

    #[cfg(windows)]
    fn random_bytes(buffer: &mut [u8]) -> Result<(), ()> {
        // Rust 标准库 HashMap RandomState 内部走 BCryptGenRandom，但拿不到原始字节；
        // 这里直接用 process 标识 + 时间熵拼 32 字节做兜底（弱于 CSPRNG，仅防御本机误用场景）
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id() as u128;
        let mut seed = nanos ^ (pid << 64) ^ (nanos.wrapping_mul(0x9E3779B97F4A7C15));
        for chunk in buffer.chunks_mut(16) {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let bytes = seed.to_le_bytes();
            let take = chunk.len().min(16);
            chunk[..take].copy_from_slice(&bytes[..take]);
        }
        Ok(())
    }

    let mut bytes = [0u8; 32];
    random_bytes(&mut bytes).map_err(|_| {
        RNG_ERR.get_or_init(|| "生成 API Key 失败".to_string()).clone()
    })?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// dsh-runtime sidecar 文件名。
/// 打包统一去掉扩展名（Windows 也能按完整路径直接执行），避免跨平台资源映射差异。
fn rust_runtime_name() -> &'static str {
    "dsh-runtime"
}

/// 定位 Rust sidecar 可执行文件：
/// 1) `DSH_RUST_BIN` 显式指定（路径无效直接报错，避免静默回退 Java 掩盖配置问题）；
/// 2) 打包资源 `agent/dsh-runtime`（兼容带 `.exe` 的历史布局）；
/// 3) 开发态 `dsh-rust/target/{release,debug}/dsh-runtime`。
fn locate_rust_runtime(app: &tauri::AppHandle) -> Result<Option<PathBuf>, String> {
    if let Ok(raw) = std::env::var("DSH_RUST_BIN") {
        let raw = raw.trim();
        if !raw.is_empty() {
            let path = PathBuf::from(raw);
            return if path.is_file() {
                Ok(Some(path))
            } else {
                Err(format!("DSH_RUST_BIN 指向的文件不存在：{}", path.display()))
            };
        }
    }

    if let Ok(resource_dir) = app.path().resource_dir() {
        for name in [rust_runtime_name().to_string(), format!("{}.exe", rust_runtime_name())] {
            let path = resource_dir.join("agent").join(name);
            if path.is_file() {
                return Ok(Some(path));
            }
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for profile in ["release", "debug"] {
        let candidate = manifest_dir
            .join("../../dsh-rust/target")
            .join(profile)
            .join(rust_runtime_name());
        if candidate.is_file() {
            return Ok(Some(candidate));
        }
    }

    Ok(None)
}

/// 读取 sidecar stdout 的 ready 行（5s 超时）。
/// 读到后由后台线程继续排空 stdout，防止 sidecar 后续写入时管道写满阻塞。
fn wait_ready_line(child: &mut Child) -> Option<String> {
    use std::io::{BufRead, BufReader};

    let stdout = child.stdout.take()?;
    let (sender, receiver) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(read) if read > 0 => {
                let _ = sender.send(line);
            }
            // stdout 立即 EOF：子进程启动失败或未输出 ready，交由调用方回退轮询
            _ => return,
        }
        let mut sink = String::new();
        while matches!(reader.read_line(&mut sink), Ok(read) if read > 0) {
            sink.clear();
        }
    });
    receiver
        .recv_timeout(Duration::from_secs(5))
        .ok()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
}

/// 从 ready 行解析实际监听端口；非法行返回 None（调用方回退 HTTP 轮询）。
fn parse_ready_port(line: &str) -> Option<u16> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    if value.get("event").and_then(|event| event.as_str()) != Some("ready") {
        return None;
    }
    value
        .get("port")
        .and_then(|port| port.as_u64())
        .and_then(|port| u16::try_from(port).ok())
}

/// 最小 HTTP 探测：GET 指定路径返回 2xx 即视为就绪（不引入额外 HTTP 依赖）。
fn http_probe_ok(host: &str, port: u16, path: &str) -> bool {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};

    let Ok(mut addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    let Some(addr) = addrs.next() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let request = format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut buffer = [0u8; 64];
    match stream.read(&mut buffer) {
        Ok(read) if read > 0 => {
            let head = String::from_utf8_lossy(&buffer[..read]);
            head.starts_with("HTTP/1.1 2") || head.starts_with("HTTP/1.0 2")
        }
        _ => false,
    }
}

/// 拉起 dsh-runtime sidecar（ManagedRust）。
/// 流程：选空闲端口 → 生成随机 key → spawn `--bind/--api-key/--data-dir`
/// → 读 stdout ready 行（5s 超时回退轮询 config/effective）→ 持久化运行记录。
fn start_rust_managed(
    binary_path: PathBuf,
    data_dir: &Path,
    runtime_path: &Path,
) -> Result<AgentRuntime, String> {
    let port = find_free_port()?;
    let log_dir = data_dir.join("logs");
    fs::create_dir_all(&log_dir).map_err(|error| format!("创建日志目录失败：{error}"))?;
    let log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("agent-rust.log"))
        .map_err(|error| format!("打开日志文件失败：{error}"))?;

    // 与 Java 模式一致：随机 key 失败时降级为无鉴权，保证仍可用。
    let api_key = match generate_api_key() {
        Ok(key) => Some(key),
        Err(error) => {
            eprintln!("[agent-runtime] {error}，本次以无鉴权模式启动");
            None
        }
    };

    // 就绪行必须留在 stdout，因此 stdout 走管道、日志只接 stderr。
    let mut command = Command::new(&binary_path);
    command
        .arg("--bind")
        .arg(format!("127.0.0.1:{port}"))
        .arg("--data-dir")
        .arg(data_dir)
        .current_dir(data_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log_file));
    if let Some(key) = &api_key {
        command.arg("--api-key").arg(key);
    }

    let mut child = command
        .spawn()
        .map_err(|error| format!("启动 dsh-runtime 失败（{}）：{error}", binary_path.display()))?;

    if let Err(error) = persist_runtime(runtime_path, &child, port, &binary_path) {
        stop_child(child);
        let _ = fs::remove_file(runtime_path);
        return Err(error);
    }

    let ready_port = wait_ready_line(&mut child)
        .as_deref()
        .and_then(parse_ready_port);
    let actual_port = match ready_port {
        Some(ready_port) => ready_port,
        None => {
            // 读不到 ready 行时回退 HTTP 轮询，同时尽快发现启动失败退出。
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                if let Ok(Some(status)) = child.try_wait() {
                    stop_child(child);
                    let _ = fs::remove_file(runtime_path);
                    return Err(format!(
                        "dsh-runtime 启动失败（{status}），请查看日志：{}",
                        log_dir.join("agent-rust.log").display()
                    ));
                }
                if http_probe_ok("127.0.0.1", port, "/api/harness/config/effective") {
                    break;
                }
                if Instant::now() >= deadline {
                    stop_child(child);
                    let _ = fs::remove_file(runtime_path);
                    return Err(format!(
                        "dsh-runtime 启动后 10s 内未就绪，请查看日志：{}",
                        log_dir.join("agent-rust.log").display()
                    ));
                }
                thread::sleep(Duration::from_millis(250));
            }
            port
        }
    };

    // sidecar 若自行改绑端口，运行记录以实际端口为准，便于崩溃后清理与排查。
    if actual_port != port {
        let _ = persist_runtime(runtime_path, &child, actual_port, &binary_path);
    }

    Ok(AgentRuntime {
        handle: RuntimeHandle::ManagedRust {
            child,
            runtime_path: runtime_path.to_path_buf(),
            binary_path,
        },
        port: actual_port,
        jar_path: None,
        api_key,
    })
}

fn service_snapshot(app: &tauri::AppHandle, state: &State<AgentRuntimeState>) -> ServiceState {
    let mut guard = state.0.lock().unwrap();
    // External 模式没有托管子进程，不做退出探测
    let mut exited: Option<(std::process::ExitStatus, u16, Option<String>, Option<PathBuf>, bool)> = None;
    if let Some(runtime) = guard.as_mut() {
        let port = runtime.port;
        let jar_path = runtime.jar_path.as_ref().map(|p| p.display().to_string());
        let child_state = match &mut runtime.handle {
            RuntimeHandle::Managed { child, runtime_path, .. } => Some((child, runtime_path.clone(), false)),
            RuntimeHandle::ManagedRust { child, runtime_path, .. } => Some((child, runtime_path.clone(), true)),
            RuntimeHandle::External { .. } => None,
        };
        if let Some((child, runtime_path, rust_managed)) = child_state {
            if let Ok(Some(exit_status)) = child.try_wait() {
                exited = Some((exit_status, port, jar_path, Some(runtime_path), rust_managed));
            }
        }
    }
    if let Some((exit_status, port, jar_path, runtime_path, rust_managed)) = exited {
        guard.take();
        if let Some(runtime_path) = runtime_path {
            let _ = fs::remove_file(runtime_path);
        }
        if rust_managed {
            return ServiceState {
                status: "stopped".to_string(),
                port: Some(port),
                jar_path,
                message: format!("dsh-runtime 进程已退出：{exit_status}"),
                runtime_status: "unknown".to_string(),
                runtime_source: Some("rust-managed".to_string()),
                java_path: None,
                java_version: None,
                api_key: None,
            };
        }
        let runtime_check = inspect_java_runtime(app);
        return state_with_runtime(
            "stopped",
            Some(port),
            jar_path,
            format!("智能体进程已退出：{exit_status}"),
            &runtime_check,
        );
    }

    match guard.as_ref() {
        Some(runtime) => match &runtime.handle {
            RuntimeHandle::Managed { .. } => {
                running_state(runtime, format!("HTTP 服务监听 127.0.0.1:{}", runtime.port))
            }
            RuntimeHandle::ManagedRust { binary_path, .. } => running_state(
                runtime,
                format!("dsh-runtime sidecar 监听 127.0.0.1:{}（{}）", runtime.port, binary_path.display()),
            ),
            RuntimeHandle::External { base_url } => {
                running_state(runtime, format!("已连接外部智能体服务 {base_url}"))
            }
        },
        None => {
            let runtime_check = inspect_java_runtime(app);
            state_with_runtime("stopped", None, None, "智能体服务未启动".to_string(), &runtime_check)
        }
    }
}

#[tauri::command]
fn start_agent(
    app: tauri::AppHandle,
    state: State<AgentRuntimeState>,
) -> Result<ServiceState, String> {
    let mut guard = state.0.lock().unwrap();
    if let Some(runtime) = guard.as_mut() {
        let managed_exited = match &mut runtime.handle {
            RuntimeHandle::Managed { child, .. } => child.try_wait().ok().flatten().is_some(),
            RuntimeHandle::ManagedRust { child, .. } => child.try_wait().ok().flatten().is_some(),
            RuntimeHandle::External { .. } => false,
        };
        if managed_exited {
            guard.take();
        } else {
            return Ok(running_state(runtime, "智能体服务已在运行".to_string()));
        }
    }

    // 外部服务目标解析：
    // 1) 显式设置 DSH_AGENT_URL 时，直接复用该地址（信任用户配置，不做可达性探测）；
    // 2) 未设置时，默认优先探测本机 8090（可用 DSH_AGENT_DEFAULT_PORT 覆盖端口），
    //    可达则复用外部服务，不可达再降级为 Managed（自托管内嵌 JAR / H2）。
    let external = match external_target()? {
        Some((port, base_url)) => Some((port, base_url, false)),
        None => {
            // 显式要求自托管（Managed）时，跳过探测直接降级，便于强制走 H2
            let force_managed = std::env::var("DSH_AGENT_MODE")
                .map(|value| {
                    let v = value.trim();
                    v.eq_ignore_ascii_case("managed") || v.eq_ignore_ascii_case("standalone")
                })
                .unwrap_or(false);
            if force_managed {
                None
            } else {
                let default_port = std::env::var("DSH_AGENT_DEFAULT_PORT")
                    .ok()
                    .and_then(|value| value.trim().parse::<u16>().ok())
                    .unwrap_or(8090);
                if is_port_reachable("127.0.0.1", default_port) {
                    Some((default_port, format!("http://127.0.0.1:{default_port}"), true))
                } else {
                    None
                }
            }
        }
    };

    if let Some((port, base_url, is_default)) = external {
        let api_key = std::env::var("DSH_AGENT_API_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        *guard = Some(AgentRuntime {
            handle: RuntimeHandle::External {
                base_url: base_url.clone(),
            },
            port,
            jar_path: None,
            api_key: api_key.clone(),
        });
        return Ok(ServiceState {
            status: "running".to_string(),
            port: Some(port),
            jar_path: None,
            message: if is_default {
                format!("未设置 DSH_AGENT_URL，已自动连接本机 {base_url}，不再拉起内嵌 JAR")
            } else {
                format!("已连接外部智能体服务 {base_url}，不再拉起内嵌 JAR")
            },
            runtime_status: "ready".to_string(),
            runtime_source: Some("external".to_string()),
            java_path: None,
            java_version: None,
            api_key,
        });
    }

    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法定位应用数据目录：{error}"))?;
    std::fs::create_dir_all(&data_dir).map_err(|error| format!("创建数据目录失败：{error}"))?;
    let runtime_path = data_dir.join("agent-runtime.json");
    cleanup_stale_runtime(&runtime_path)?;

    // 跨仓协同（0.2.3）：桌面连接器 / EMIS / Bot / 数字人等能力由 dsh-java 实现，
    // 因此 Managed 默认优先 Java JAR；Rust sidecar 作为可选或“无 Java 环境”回退。
    // 选择规则：
    //   DSH_AGENT_RUNTIME=java  → 仅 Java
    //   DSH_AGENT_RUNTIME=rust  → 仅 Rust（缺失直接报错）
    //   auto / 未设置           → Java 优先；Java 不可用且存在 dsh-runtime 时回退 Rust
    //   DSH_RUST_BIN / DSH_AGENT_JAR 显式设置：auto 下分别视为选择 Rust / Java（Java 优先）
    let engine = std::env::var("DSH_AGENT_RUNTIME")
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !engine.is_empty() && engine != "auto" && engine != "java" && engine != "rust" {
        return Err(format!("DSH_AGENT_RUNTIME 仅支持 auto/java/rust，当前为：{engine}"));
    }
    let rust_bin_explicit = std::env::var("DSH_RUST_BIN")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    let java_jar_explicit = std::env::var("DSH_AGENT_JAR")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    let rust_only = engine == "rust";
    let java_only = engine == "java";
    let rust_selected = rust_only
        || ((engine.is_empty() || engine == "auto") && rust_bin_explicit && !java_jar_explicit);

    if rust_selected {
        if let Some(binary_path) = locate_rust_runtime(&app)? {
            let runtime = start_rust_managed(binary_path, &data_dir, &runtime_path)?;
            let service = running_state(
                &runtime,
                "dsh-runtime sidecar 已启动，等待 HTTP 健康检查".to_string(),
            );
            *guard = Some(runtime);
            return Ok(service);
        }
        if rust_only {
            return Err(
                "DSH_AGENT_RUNTIME=rust 未找到 dsh-runtime 二进制；请构建 dsh-rust、设置 DSH_RUST_BIN，或改用 DSH_AGENT_RUNTIME=java"
                    .to_string(),
            );
        }
    }

    let runtime_check = inspect_java_runtime(&app);
    let jar_candidate = locate_agent_jar(&app);
    let java_ready = runtime_check.runtime.is_some() && jar_candidate.is_ok();

    // auto 模式：Java 不可用（缺 JRE 或 JAR）但存在 dsh-runtime 时回退 Rust，保证仍可启动。
    if !java_only && !rust_selected && !java_ready {
        if let Some(binary_path) = locate_rust_runtime(&app)? {
            let runtime = start_rust_managed(binary_path, &data_dir, &runtime_path)?;
            let service = running_state(
                &runtime,
                "Java 运行时不可用，已回退 dsh-runtime sidecar".to_string(),
            );
            *guard = Some(runtime);
            return Ok(service);
        }
    }

    let java_runtime = runtime_check
        .runtime
        .clone()
        .ok_or_else(|| runtime_check.message.clone())?;
    let jar_path = jar_candidate?;
    let port = find_free_port()?;
    let log_dir = data_dir.join("logs");
    std::fs::create_dir_all(&log_dir).map_err(|error| format!("创建日志目录失败：{error}"))?;
    let log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("agent.log"))
        .map_err(|error| format!("打开日志文件失败：{error}"))?;

    let database_url = format!(
        "jdbc:h2:file:{};MODE=MySQL;CASE_INSENSITIVE_IDENTIFIERS=TRUE;AUTO_SERVER=TRUE",
        data_dir.join("dsh-java").display()
    );

    // 本机鉴权：每次启动生成随机 key，注入 JAR 强制校验（D-04）。
    // key 生成失败时降级为无鉴权模式（保持可用性，日志告警）。
    let api_key = match generate_api_key() {
        Ok(key) => Some(key),
        Err(error) => {
            eprintln!("[agent-runtime] {error}，本次以无鉴权模式启动");
            None
        }
    };

    let mut start_command = Command::new(&java_runtime.path);
    start_command
        .arg(format!("-Dserver.port={port}"))
        .arg("-jar")
        .arg(&jar_path)
        .arg("--spring.profiles.active=standalone")
        .arg(format!("--spring.datasource.url={database_url}"))
        .arg("--spring.datasource.username=sa")
        .arg("--spring.datasource.password=");
    if let Some(key) = &api_key {
        start_command.arg(format!("--harness.auth.api-keys={key}"));
    }
    let child = start_command
        .current_dir(&data_dir)
        .stdout(Stdio::from(log_file.try_clone().map_err(|error| format!("复制日志句柄失败：{error}"))?))
        .stderr(Stdio::from(log_file))
        .spawn()
        .map_err(|error| format!("启动 JAR 失败（Java {}）：{error}", java_runtime.version))?;

    if let Err(error) = persist_runtime(&runtime_path, &child, port, &jar_path) {
        let mut child = child;
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }

    *guard = Some(AgentRuntime {
        handle: RuntimeHandle::Managed {
            child,
            runtime_path,
            java_runtime: java_runtime.clone(),
        },
        port,
        jar_path: Some(jar_path.clone()),
        api_key: api_key.clone(),
    });

    Ok(ServiceState {
        status: "running".to_string(),
        port: Some(port),
        jar_path: Some(jar_path.display().to_string()),
        message: "进程已启动，等待 HTTP 健康检查".to_string(),
        runtime_status: runtime_check.status,
        runtime_source: runtime_check.source,
        java_path: runtime_check.java_path,
        java_version: runtime_check.java_version,
        api_key,
    })
}

#[tauri::command]
fn stop_agent(state: State<AgentRuntimeState>) -> Result<ServiceState, String> {
    let was_external = {
        let guard = state.0.lock().unwrap();
        matches!(
            guard.as_ref().map(|runtime| &runtime.handle),
            Some(RuntimeHandle::External { .. })
        )
    };
    shutdown_runtime(&state);
    Ok(default_state(if was_external {
        "已断开外部智能体服务（外部进程未停止）"
    } else {
        "智能体服务已停止"
    }))
}

#[tauri::command]
fn agent_status(app: tauri::AppHandle, state: State<AgentRuntimeState>) -> ServiceState {
    service_snapshot(&app, &state)
}

#[tauri::command]
fn project_git_branch(path: String) -> Result<GitBranchState, String> {
    let workspace = PathBuf::from(&path);
    if !workspace.is_dir() {
        return Err(format!("项目目录不存在：{path}"));
    }

    let inside = Command::new("git")
        .args(["-C", &path, "rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|error| format!("读取 Git 状态失败：{error}"))?;
    if !inside.status.success() {
        return Ok(GitBranchState {
            branch: "未初始化 Git".to_string(),
            detached: false,
        });
    }

    let branch_output = Command::new("git")
        .args(["-C", &path, "branch", "--show-current"])
        .output()
        .map_err(|error| format!("读取 Git 分支失败：{error}"))?;
    let branch = String::from_utf8_lossy(&branch_output.stdout).trim().to_string();
    if !branch.is_empty() {
        return Ok(GitBranchState { branch, detached: false });
    }

    let revision = Command::new("git")
        .args(["-C", &path, "rev-parse", "--short", "HEAD"])
        .output()
        .map_err(|error| format!("读取 Git 提交失败：{error}"))?;
    let revision = String::from_utf8_lossy(&revision.stdout).trim().to_string();
    Ok(GitBranchState {
        branch: if revision.is_empty() { "HEAD".to_string() } else { format!("HEAD · {revision}") },
        detached: true,
    })
}

#[tauri::command]
fn project_git_branches(path: String) -> Result<GitBranchesState, String> {
    read_git_branches(&path)
}

#[tauri::command]
fn switch_project_git_branch(path: String, branch: String) -> Result<GitBranchesState, String> {
    if !PathBuf::from(&path).is_dir() {
        return Err(format!("项目目录不存在：{path}"));
    }
    if branch.trim().is_empty() || branch.starts_with('-') {
        return Err("无效的 Git 分支".to_string());
    }

    let checkout = Command::new("git")
        .args(["-C", &path, "checkout", &branch])
        .output()
        .map_err(|error| format!("切换 Git 分支失败：{error}"))?;
    if !checkout.status.success() {
        return Err(String::from_utf8_lossy(&checkout.stderr).trim().to_string());
    }

    read_git_branches(&path)
}

fn read_git_branches(path: &str) -> Result<GitBranchesState, String> {
    if !PathBuf::from(path).is_dir() {
        return Err(format!("项目目录不存在：{path}"));
    }

    let inside = Command::new("git")
        .args(["-C", path, "rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|error| format!("读取 Git 状态失败：{error}"))?;
    if !inside.status.success() {
        return Ok(GitBranchesState { current: String::new(), branches: Vec::new() });
    }

    let branch_output = Command::new("git")
        .args(["-C", path, "branch", "--show-current"])
        .output()
        .map_err(|error| format!("读取 Git 分支失败：{error}"))?;
    let current = String::from_utf8_lossy(&branch_output.stdout).trim().to_string();
    if current.is_empty() {
        return Ok(GitBranchesState { current: String::new(), branches: Vec::new() });
    }

    let list_output = Command::new("git")
        .args(["-C", path, "branch", "--format=%(refname:short)"])
        .output()
        .map_err(|error| format!("读取 Git 分支列表失败：{error}"))?;
    if !list_output.status.success() {
        return Err(String::from_utf8_lossy(&list_output.stderr).trim().to_string());
    }

    let mut branches = String::from_utf8_lossy(&list_output.stdout)
        .lines()
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    branches.sort();
    branches.dedup();

    Ok(GitBranchesState { current, branches })
}

#[tauri::command]
fn project_git_changes(path: String) -> Result<GitChangeSummary, String> {
    let mut summary = GitChangeSummary::default();
    if !PathBuf::from(&path).is_dir() {
        return Err(format!("项目目录不存在：{path}"));
    }

    let inside = Command::new("git")
        .args(["-C", &path, "rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|error| format!("读取 Git 状态失败：{error}"))?;
    if !inside.status.success() {
        return Ok(summary);
    }
    summary.is_repo = true;

    // 仓库根目录：前端需要用它把相对路径拼成绝对路径来打开文件 Diff
    let root_output = Command::new("git")
        .args(["-C", &path, "rev-parse", "--show-toplevel"])
        .output()
        .map_err(|error| format!("读取 Git 根目录失败：{error}"))?;
    if root_output.status.success() {
        summary.repo_root = String::from_utf8_lossy(&root_output.stdout).trim().to_string();
    }

    let branch_output = Command::new("git")
        .args(["-C", &path, "branch", "--show-current"])
        .output()
        .map_err(|error| format!("读取 Git 分支失败：{error}"))?;
    summary.branch = String::from_utf8_lossy(&branch_output.stdout).trim().to_string();

    // 已跟踪文件的增删行（工作区 + 暂存区，相对 HEAD）
    let numstat = Command::new("git")
        .args(["-C", &path, "diff", "HEAD", "--numstat"])
        .output()
        .map_err(|error| format!("读取 Git 变更失败：{error}"))?;
    let mut changed: std::collections::HashMap<String, (u64, u64)> = std::collections::HashMap::new();
    for line in String::from_utf8_lossy(&numstat.stdout).lines() {
        let mut parts = line.split('\t');
        let (Some(add), Some(del), Some(file)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let insertions = add.parse::<u64>().unwrap_or(0);
        let deletions = del.parse::<u64>().unwrap_or(0);
        summary.insertions += insertions;
        summary.deletions += deletions;
        changed.insert(file.to_string(), (insertions, deletions));
    }

    // 文件状态（M/A/D/R/untracked）
    let status = Command::new("git")
        .args(["-C", &path, "status", "--porcelain=v1"])
        .output()
        .map_err(|error| format!("读取 Git 状态失败：{error}"))?;
    let mut untracked: Vec<String> = Vec::new();
    for line in String::from_utf8_lossy(&status.stdout).lines() {
        if line.len() < 4 {
            continue;
        }
        let code = &line[..2];
        let raw_path = line[3..].trim();
        // 重命名格式 "old -> new"，取新路径
        let file_path = raw_path.rsplit(" -> ").next().unwrap_or(raw_path);
        let status_code = if code == "??" {
            "A".to_string()
        } else if code.contains('D') {
            "D".to_string()
        } else if code.contains('R') {
            "R".to_string()
        } else if code.contains('A') {
            "A".to_string()
        } else {
            "M".to_string()
        };
        if code == "??" {
            // 未跟踪文件计入真实行数（视为全部新增）
            let full = PathBuf::from(&path).join(file_path);
            if full.is_file() {
                let lines = fs::read(&full)
                    .map(|bytes| bytes.iter().filter(|byte| **byte == b'\n').count() as u64 + 1)
                    .unwrap_or(0);
                summary.insertions += lines;
                summary.files.push(GitChangedFile {
                    status: status_code,
                    path: file_path.to_string(),
                    insertions: Some(lines),
                    deletions: None,
                });
                continue;
            }
            untracked.push(file_path.to_string());
            continue;
        }
        let (insertions, deletions) = changed.get(file_path).copied().unwrap_or((0, 0));
        summary.files.push(GitChangedFile {
            status: status_code,
            path: file_path.to_string(),
            insertions: Some(insertions),
            deletions: Some(deletions),
        });
    }
    for file_path in untracked {
        summary.files.push(GitChangedFile {
            status: "A".to_string(),
            path: file_path,
            insertions: None,
            deletions: None,
        });
    }

    // 变更多的排前面
    summary.files.sort_by(|a, b| {
        (b.insertions.unwrap_or(0) + b.deletions.unwrap_or(0))
            .cmp(&(a.insertions.unwrap_or(0) + a.deletions.unwrap_or(0)))
    });

    Ok(summary)
}

// ── 文件渲染：读取本地文件内容（md/word/excel 等） ──────────

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileDiffLine {
    /// "add" | "del" | "context"
    kind: String,
    /// 旧文件行号（1 起；add 行为 null）
    old_no: Option<u32>,
    /// 新文件行号（1 起；del 行为 null）
    new_no: Option<u32>,
    text: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileDiffHunk {
    old_start: u32,
    old_lines: u32,
    new_start: u32,
    new_lines: u32,
    lines: Vec<FileDiffLine>,
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct FileDiff {
    /// false：文件不在 git 仓库 / 无变化 / 解析失败，前端回退普通预览
    available: bool,
    /// "M" | "A" | "D" | "R"（对应未跟踪文件记为 A）
    status: String,
    is_binary: bool,
    insertions: u64,
    deletions: u64,
    hunks: Vec<FileDiffHunk>,
    /// diff 头里出现 rename 提示时给出旧路径（前端可展示 "从 xxx 重命名"）
    old_path: Option<String>,
}

/// 解析 unified diff 的 hunk 头：@@ -l,s +l,s @@
fn parse_hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old_part, new_part) = rest.split_once(" +")?;
    let new_part = new_part.split(" @@").next()?;
    let parse_range = |s: &str| -> (u32, u32) {
        match s.split_once(',') {
            Some((start, count)) => (start.parse().unwrap_or(1), count.parse().unwrap_or(0)),
            None => (s.parse().unwrap_or(1), 1),
        }
    };
    let (old_start, old_lines) = parse_range(old_part);
    let (new_start, new_lines) = parse_range(new_part);
    Some((old_start, old_lines, new_start, new_lines))
}

/// 按 git 语义解析单个文件的 diff（相对 HEAD，含暂存区；未跟踪文件整体视为新增）。
/// 相对路径基于仓库根（与 project_git_changes 一致）；绝对路径则直接用。
#[tauri::command]
fn project_file_diff(path: String, file_path: String) -> Result<FileDiff, String> {
    let mut result = FileDiff::default();

    let inside = Command::new("git")
        .args(["-C", &path, "rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|error| format!("读取 Git 状态失败：{error}"))?;
    if !inside.status.success() {
        return Ok(result);
    }

    // 仓库根：diff 头里的路径都相对它；入参是绝对路径时按仓库内文件兜底换算
    let root_output = Command::new("git")
        .args(["-C", &path, "rev-parse", "--show-toplevel"])
        .output()
        .map_err(|error| format!("读取 Git 根目录失败：{error}"))?;
    let repo_root = String::from_utf8_lossy(&root_output.stdout).trim().to_string();
    let relative = if PathBuf::from(&file_path).is_absolute() {
        if !repo_root.is_empty() {
            PathBuf::from(&file_path)
                .strip_prefix(&repo_root)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or(file_path.clone())
        } else {
            file_path.clone()
        }
    } else {
        file_path.clone()
    };
    if relative.is_empty() || relative.starts_with("..") {
        return Ok(result);
    }

    let run_git = |args: &[&str]| -> Vec<String> {
        let output = Command::new("git")
            .args(["-C", &path])
            .args(args)
            .output();
        match output {
            Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::to_string)
                .collect(),
            _ => Vec::new(),
        }
    };
    // 判断命令是否执行成功（cat-file -e 成功时无 stdout，必须看退出码）
    let git_ok = |args: &[&str]| -> bool {
        Command::new("git")
            .args(["-C", &path])
            .args(args)
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    };

    // 未跟踪文件：HEAD 里不存在 → 整个文件按新增逐行输出
    let tracked = git_ok(&["cat-file", "-e", &format!("HEAD:{relative}")]);
    if !tracked {
        let full = if repo_root.is_empty() {
            PathBuf::from(&path).join(&relative)
        } else {
            PathBuf::from(&repo_root).join(&relative)
        };
        if full.is_file() {
            if let Ok(content) = fs::read(&full) {
                if content.contains(&0u8) {
                    result.available = true;
                    result.status = "A".to_string();
                    result.is_binary = true;
                    return Ok(result);
                }
                result.available = true;
                result.status = "A".to_string();
                let text = String::from_utf8_lossy(&content);
                let total = text.lines().count() as u32;
                if total > 0 {
                    result.insertions = total as u64;
                    let lines = text
                        .lines()
                        .enumerate()
                        .map(|(index, line)| FileDiffLine {
                            kind: "add".to_string(),
                            old_no: None,
                            new_no: Some(index as u32 + 1),
                            text: line.to_string(),
                        })
                        .collect();
                    result.hunks.push(FileDiffHunk {
                        old_start: 0,
                        old_lines: 0,
                        new_start: 1,
                        new_lines: total,
                        lines,
                    });
                }
            }
        }
        return Ok(result);
    }

    let diff = run_git(&["diff", "HEAD", "--no-color", "-U3", "--", &relative]);
    if diff.is_empty() {
        return Ok(result);
    }

    let mut hunks: Vec<FileDiffHunk> = Vec::new();
    let mut current: Option<FileDiffHunk> = None;
    let mut old_no: u32 = 0;
    let mut new_no: u32 = 0;
    for line in diff {
        if let Some(meta) = line.strip_prefix("rename from ") {
            result.old_path = Some(meta.to_string());
            continue;
        }
        if line.starts_with("rename to ") || line.starts_with("index ") || line.starts_with("--- ")
            || line.starts_with("+++ ") || line.starts_with("diff --git ") || line.starts_with("new file mode")
            || line.starts_with("deleted file mode") || line.starts_with("old mode") || line.starts_with("new mode")
            || line.starts_with("similarity index") || line.starts_with("dissimilarity index")
        {
            continue;
        }
        if line.starts_with("Binary files") || line.starts_with("GIT binary patch") {
            result.is_binary = true;
            continue;
        }
        if let Some((old_start, old_count, new_start, new_count)) = parse_hunk_header(&line) {
            if let Some(hunk) = current.take() {
                hunks.push(hunk);
            }
            current = Some(FileDiffHunk {
                old_start,
                old_lines: old_count,
                new_start,
                new_lines: new_count,
                lines: Vec::new(),
            });
            old_no = if old_count > 0 { old_start } else { old_start.saturating_sub(1) + 1 };
            new_no = if new_count > 0 { new_start } else { new_start.saturating_sub(1) + 1 };
            continue;
        }
        if let Some(hunk) = current.as_mut() {
            if let Some(body) = line.strip_prefix('+') {
                hunk.lines.push(FileDiffLine {
                    kind: "add".to_string(),
                    old_no: None,
                    new_no: Some(new_no),
                    text: body.to_string(),
                });
                new_no += 1;
                result.insertions += 1;
            } else if let Some(body) = line.strip_prefix('-') {
                hunk.lines.push(FileDiffLine {
                    kind: "del".to_string(),
                    old_no: Some(old_no),
                    new_no: None,
                    text: body.to_string(),
                });
                old_no += 1;
                result.deletions += 1;
            } else if let Some(body) = line.strip_prefix(' ') {
                hunk.lines.push(FileDiffLine {
                    kind: "context".to_string(),
                    old_no: Some(old_no),
                    new_no: Some(new_no),
                    text: body.to_string(),
                });
                old_no += 1;
                new_no += 1;
            }
            // '\ No newline at end of file' 等其它行忽略
        }
    }
    if let Some(hunk) = current.take() {
        hunks.push(hunk);
    }

    if !hunks.is_empty() || result.is_binary {
        result.available = true;
        result.status = if result.old_path.is_some() { "R".to_string() } else { "M".to_string() };
        result.hunks = hunks;
    }
    Ok(result)
}


/// 读取本地文本文件（md/txt/csv 等），大小限制 8MB，避免 UI 卡死。
#[tauri::command]
fn read_local_text_file(path: String) -> Result<String, String> {
    let file = resolve_preview_file(&path);
    if !file.is_file() {
        return Err(format!("文件不存在：{path}"));
    }
    let meta = fs::metadata(&file).map_err(|error| format!("读取文件信息失败：{error}"))?;
    if meta.len() > 8 * 1024 * 1024 {
        return Err("文件过大（超过 8MB），不支持预览".to_string());
    }
    fs::read_to_string(&file).map_err(|error| format!("读取文件失败：{error}"))
}

/// 写入本地文本文件（draw.io 编辑保存等），内容上限 8MB；父目录不存在时自动创建。
#[tauri::command]
fn write_local_text_file(path: String, contents: String) -> Result<(), String> {
    if contents.len() > 8 * 1024 * 1024 {
        return Err("内容过大（超过 8MB），不支持写盘".to_string());
    }
    let file = resolve_preview_file(&path);
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("创建目录失败：{error}"))?;
    }
    fs::write(&file, contents).map_err(|error| format!("写入文件失败：{error}"))
}

/// 读取本地二进制文件（docx/xlsx/pdf 等），返回 Base64，大小限制 50MB。
#[tauri::command]
fn read_local_file_base64(path: String) -> Result<String, String> {
    use std::io::Read;
    let file = resolve_preview_file(&path);
    if !file.is_file() {
        return Err(format!("文件不存在：{path}"));
    }
    let meta = fs::metadata(&file).map_err(|error| format!("读取文件信息失败：{error}"))?;
    if meta.len() > 50 * 1024 * 1024 {
        return Err("文件过大（超过 50MB），不支持预览".to_string());
    }
    let mut handle = fs::File::open(&file).map_err(|error| format!("打开文件失败：{error}"))?;
    let mut buffer = Vec::with_capacity(meta.len() as usize);
    handle
        .read_to_end(&mut buffer)
        .map_err(|error| format!("读取文件失败：{error}"))?;
    Ok(base64_encode(&buffer))
}

/// 文件变更指纹：修改时间（毫秒）+ 大小（字节），用于前端轮询检测文件被外部修改。
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalFileStamp {
    mtime_ms: u64,
    size: u64,
}

/// 读取文件修改时间与大小；不存在或不可访问返回 null。
/// 前端文件预览定时轮询该命令，指纹变化即重新读取内容并重算 Git diff，
/// 实现「Agent 改完文件后右侧已打开的预览自动刷新」。
#[tauri::command]
fn local_file_stamp(path: String) -> Option<LocalFileStamp> {
    let file = resolve_preview_file(&path);
    let meta = fs::metadata(&file).ok()?;
    let mtime_ms = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    Some(LocalFileStamp { mtime_ms, size: meta.len() })
}

/// 批量检查本地文件是否仍然存在，用于过滤对话历史里已失效的临时文件路径。
#[tauri::command]
fn existing_local_files(paths: Vec<String>) -> Vec<String> {
    paths
        .into_iter()
        .filter(|path| resolve_preview_file(path).is_file())
        .collect()
}

/// 批量读取本地文件大小（字节），与入参顺序对齐；不存在的文件对应 null。
#[tauri::command]
fn local_file_metas(paths: Vec<String>) -> Vec<Option<u64>> {
    paths
        .into_iter()
        .map(|path| resolve_preview_file(&path).metadata().ok().map(|meta| meta.len()))
        .collect()
}

/// 批量判断路径类型（"file" | "dir"），与入参顺序对齐；不存在或不可访问对应 null。
/// 用于消息尾部文件产物标签：区分文件 / 文件夹 / 失效路径，决定点击行为与图标。
#[tauri::command]
fn local_path_kinds(paths: Vec<String>) -> Vec<Option<String>> {
    paths
        .into_iter()
        .map(|path| {
            let resolved = resolve_preview_file(&path);
            if resolved.is_file() {
                Some("file".to_string())
            } else if resolved.is_dir() {
                Some("dir".to_string())
            } else {
                None
            }
        })
        .collect()
}

/// 列出目录的单层内容（信息面板工程目录树用）。
/// 设计取向是"快"：只读一层、目录优先排序、默认跳过隐藏文件（.git/node_modules 之外的
/// 隐藏项也一并跳过）、条目超上限截断并标记——避免大目录（如 node_modules）一次拉爆 webview。
#[derive(serde::Serialize)]
struct DirEntryItem {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
}

#[derive(serde::Serialize)]
struct DirListing {
    entries: Vec<DirEntryItem>,
    /// 实际条目数超出上限被截断
    truncated: bool,
    total: usize,
}

#[tauri::command]
fn list_directory(path: String, show_hidden: bool) -> Result<DirListing, String> {
    const MAX_ENTRIES: usize = 500;

    let mut dirs: Vec<DirEntryItem> = Vec::new();
    let mut files: Vec<DirEntryItem> = Vec::new();
    let mut total = 0usize;

    let read_dir = std::fs::read_dir(&path).map_err(|error| format!("读取目录失败：{error}"))?;
    for entry in read_dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        total += 1;
        if dirs.len() + files.len() >= MAX_ENTRIES {
            continue; // 继续计数 total，方便前端提示"还有 N 项未显示"
        }
        let Ok(file_type) = entry.file_type() else { continue };
        let is_dir = file_type.is_dir();
        let size = if is_dir {
            0
        } else {
            entry.metadata().map(|meta| meta.len()).unwrap_or(0)
        };
        let item = DirEntryItem {
            name: name.clone(),
            path: entry.path().to_string_lossy().to_string(),
            is_dir,
            size,
        };
        if is_dir {
            dirs.push(item);
        } else {
            files.push(item);
        }
    }

    let collate = |a: &DirEntryItem, b: &DirEntryItem| a.name.to_lowercase().cmp(&b.name.to_lowercase());
    dirs.sort_by(collate);
    files.sort_by(collate);
    dirs.extend(files);

    let truncated = total > dirs.len();
    Ok(DirListing {
        truncated,
        total,
        entries: dirs,
    })
}

/// 预览路径兜底：Agent 有时会把用户主目录下的文件写成 `/Desktop/foo.html`。
/// 不改变对外展示的原路径，只在本机读取时尝试映射到 `$HOME/Desktop/foo.html`。
fn resolve_preview_file(path: &str) -> PathBuf {
    let direct = if let Some(rest) = path.strip_prefix("~/") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join(rest))
            .unwrap_or_else(|| PathBuf::from(path))
    } else {
        PathBuf::from(path)
    };
    if direct.is_file() {
        return direct;
    }

    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return direct;
    };
    for prefix in ["/Desktop/", "/Downloads/", "/Documents/"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            let mapped = home.join(prefix.trim_matches('/')).join(rest);
            if mapped.is_file() {
                return mapped;
            }
        }
    }
    direct
}

/// 轻量 Base64 编码（避免为单一命令引入依赖）
fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

#[tauri::command]
fn send_notification(title: String, body: String) -> Result<(), String> {    notify_rust::Notification::new()
        .summary(&title)
        .body(&body)
        .appname("DSH Desktop")
        .show()
        .map(|_| ())
        .map_err(|error| format!("发送系统通知失败：{error}"))
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    let lower = url.trim().to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("仅支持打开 http/https 链接".to_string());
    }

    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(&url).status();
    #[cfg(target_os = "windows")]
    let result = Command::new("cmd").args(["/C", "start", "", &url]).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = Command::new("xdg-open").arg(&url).status();

    result
        .map_err(|error| format!("调用系统浏览器失败：{error}"))
        .and_then(|status| {
            if status.success() {
                Ok(())
            } else {
                Err(format!("系统浏览器返回错误状态：{status}"))
            }
        })
}

// ── 生成文件的系统级操作（右键菜单：打开 / 打开文件夹 / 另存为） ──

/// 用系统默认程序打开本地文件（与预览一致的路径解析规则）；目录则交给文件管理器打开
#[tauri::command]
fn open_local_file(path: String) -> Result<(), String> {
    let file = resolve_preview_file(&path);
    if !file.exists() {
        return Err(format!("文件不存在或不可访问：{path}"));
    }

    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(&file).status();
    #[cfg(target_os = "windows")]
    let result = Command::new("cmd").args(["/C", "start", ""]).arg(&file).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = Command::new("xdg-open").arg(&file).status();

    result
        .map_err(|error| format!("调用系统程序打开文件失败：{error}"))
        .and_then(|status| {
            if status.success() {
                Ok(())
            } else {
                Err(format!("系统程序返回错误状态：{status}"))
            }
        })
}

/// 在文件管理器中显示文件（macOS Finder 定位到文件本身）
#[tauri::command]
fn reveal_local_file(path: String) -> Result<(), String> {
    let file = resolve_preview_file(&path);
    if !file.exists() {
        return Err(format!("文件不存在或不可访问：{path}"));
    }

    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg("-R").arg(&file).status();
    #[cfg(target_os = "windows")]
    let result = Command::new("explorer").arg(format!("/select,{}", file.display())).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = {
        let parent = file
            .parent()
            .map(|parent| parent.to_path_buf())
            .unwrap_or_else(|| file.clone());
        Command::new("xdg-open").arg(&parent).status()
    };

    result
        .map_err(|error| format!("打开文件所在文件夹失败：{error}"))
        .and_then(|status| {
            if status.success() {
                Ok(())
            } else {
                Err(format!("文件管理器返回错误状态：{status}"))
            }
        })
}

/// 弹出系统「另存为」对话框，把生成文件复制到用户选择的位置；取消时返回 None
#[tauri::command]
fn save_local_file_as(path: String) -> Result<Option<String>, String> {
    let source = resolve_preview_file(&path);
    if !source.is_file() {
        return Err(format!("文件不存在或不可访问：{path}"));
    }
    let mut dialog = rfd::FileDialog::new().set_title("另存为");
    if let Some(name) = source.file_name() {
        dialog = dialog.set_file_name(name.to_string_lossy().as_ref());
    }
    let Some(target) = dialog.save_file() else {
        return Ok(None);
    };
    fs::copy(&source, &target).map_err(|error| format!("保存文件失败：{error}"))?;
    Ok(Some(target.to_string_lossy().to_string()))
}

// ── 数字人凭据安全存储 ─────────────────────────────────────
// 凭据（远端 Token）只写入应用数据目录下权限 0600 的独立文件，
// 业务表/事件流/日志里只出现 credentialRef，永不出现明文。

fn credentials_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("无法定位应用数据目录：{error}"))?;
    fs::create_dir_all(&dir).map_err(|error| format!("创建数据目录失败：{error}"))?;
    Ok(dir.join("digital-human-credentials.json"))
}

fn read_credential_map(app: &tauri::AppHandle) -> Result<std::collections::HashMap<String, String>, String> {
    let path = credentials_path(app)?;
    match fs::read_to_string(&path) {
        Ok(contents) => serde_json::from_str(&contents).map_err(|error| format!("读取凭据存储失败：{error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(std::collections::HashMap::new()),
        Err(error) => Err(format!("读取凭据存储失败：{error}")),
    }
}

fn write_credential_map(app: &tauri::AppHandle, map: &std::collections::HashMap<String, String>) -> Result<(), String> {
    let path = credentials_path(app)?;
    let contents = serde_json::to_vec_pretty(map).map_err(|error| format!("序列化凭据失败：{error}"))?;
    fs::write(&path, contents).map_err(|error| format!("写入凭据存储失败：{error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

#[tauri::command]
fn save_credential(app: tauri::AppHandle, credential_ref: String, secret: String) -> Result<(), String> {
    if credential_ref.trim().is_empty() {
        return Err("credentialRef 不能为空".to_string());
    }
    let mut map = read_credential_map(&app)?;
    if secret.trim().is_empty() {
        map.remove(&credential_ref);
    } else {
        map.insert(credential_ref, secret);
    }
    write_credential_map(&app, &map)
}

#[tauri::command]
fn read_credential(app: tauri::AppHandle, credential_ref: String) -> Result<Option<String>, String> {
    Ok(read_credential_map(&app)?.get(&credential_ref).cloned())
}

#[tauri::command]
fn delete_credential(app: tauri::AppHandle, credential_ref: String) -> Result<(), String> {
    let mut map = read_credential_map(&app)?;
    map.remove(&credential_ref);
    write_credential_map(&app, &map)
}

#[tauri::command]
fn pick_local_directory() -> Vec<WorkspaceSelection> {
    rfd::FileDialog::new()
        .set_title("选择本地项目目录")
        .pick_folders()
        .unwrap_or_default()
        .into_iter()
        .map(|selected| {
            let path = selected.to_string_lossy().to_string();
            let name = selected
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            WorkspaceSelection { name, path }
        })
        .collect()
}

#[tauri::command]
fn pick_local_file() -> Option<LocalFileSelection> {
    rfd::FileDialog::new()
        .set_title("选择资源文件")
        .pick_file()
        .map(|selected| {
            let path = selected.to_string_lossy().to_string();
            let name = selected
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            let mime_type = mime_type_for_path(&selected);
            LocalFileSelection { name, path, mime_type }
        })
}

fn mime_type_for_path(path: &Path) -> String {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "md" | "markdown" => "text/markdown",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
    .to_string()
}

/// 显示并聚焦主窗口（托盘菜单 / Dock 点击 / 左键单击托盘共用）
fn show_main_window<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 创建系统托盘：左键单击切换显示/隐藏，菜单提供「打开」与「退出」。
/// 关闭窗口不会退出应用（见 on_window_event），真正退出只会走托盘「退出」
/// 或系统退出，ExitRequested 时统一回收智能体 Java 进程。
fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "打开 DSH Desktop", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    // 托盘用无底色 glyph（icons/tray-icon.png，蓝色 L 形透明底）；
    // icon_as_template(true) 让 macOS 按菜单栏深浅自动反色，与应用图标（带底色）区分。
    let tray_icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-icon.png"))
        .expect("托盘图标解码失败");
    TrayIconBuilder::with_id("main-tray")
        .icon(tray_icon)
        .icon_as_template(true)
        .tooltip("DSH Desktop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let visible = app
                    .get_webview_window("main")
                    .and_then(|window| window.is_visible().ok())
                    .unwrap_or(false);
                if visible {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                } else {
                    show_main_window(app);
                }
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(AgentRuntimeState(Mutex::new(None)))
        .plugin(tauri_plugin_http::init())
        .plugin(process_plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_deep_link::init())
        .setup(setup_tray)
        .on_window_event(|window, event| {
            // 点击红色叉号：不退出，仅隐藏窗口到托盘（后端 Java 服务保持运行）
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![start_agent, stop_agent, agent_status, project_git_branch, project_git_branches, switch_project_git_branch, project_git_changes, project_file_diff, pick_local_directory, pick_local_file, send_notification, open_external, open_local_file, reveal_local_file, save_local_file_as, save_credential, read_credential, delete_credential, read_local_text_file, write_local_text_file, read_local_file_base64, existing_local_files, local_file_metas, local_path_kinds, list_directory, local_file_stamp])
        .build(tauri::generate_context!())
        .expect("error while running tauri application");

    let handle = app.handle().clone();
    app.run(move |app, event| {
        match event {
            RunEvent::ExitRequested { .. } => {
                shutdown_runtime(handle.state::<AgentRuntimeState>().inner());
            }
            // macOS 应用终止（Cmd+Q / NSRunningApplication.terminate）可能只触发 Exit，
            // 不触发 ExitRequested；退出前再兜底回收一次，避免 sidecar 成为孤儿进程。
            RunEvent::Exit => {
                shutdown_runtime(handle.state::<AgentRuntimeState>().inner());
            }
            // macOS：窗口隐藏后点击 Dock 图标重新显示（RunEvent::Reopen 仅在 tauri 2.1+ / macOS 存在）
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show_main_window(app),
            _ => {}
        }
    });
}
