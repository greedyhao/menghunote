//! relay 的 HTTP/1.1 传输层（TLS 与重定向门禁）。
//!
//! 评审 0002「生产阻断」要求客户端真实 TLS（校验证书链/主机名/有效期）、拒绝明文降级与
//! 跨 origin 重定向。本模块把这类**传输层安全策略**收口在一处，`http_relay` 只消费
//! [`HttpTransport`]，不自己碰 socket。
//!
//! 策略（全部默认拒绝，显式放行才可用）：
//! - `https://`：rustls（ring provider）。信任根 = 系统证书存储 + 可选注入的私有 CA
//!   （[`StdTcpTransport::with_extra_roots`]）；SNI/证书链/主机名/有效期由 rustls-webpki
//!   校验，IP 字面量按 IP SAN 校验。TLS 1.2/1.3。
//! - `http://`：只允许 loopback 目标（`127.0.0.1`、`::1`、`localhost`），且必须显式选择
//!   [`TransportPolicy::localhost_development`]（或环境变量 [`ALLOW_PLAINTEXT_HTTP_ENV`]`=1`）。
//!   非 loopback 明文在任何策略下都拒绝。**生产默认必须 https**。
//! - 3xx：只跟随**同 origin**（scheme/host/port 完全相同）的重定向，最多
//!   [`MAX_REDIRECTS`] 跳；跨 origin、协议相对 `//host/...`、`https→http` 降级一律返回
//!   [`SyncError::TransportPolicy`]（不跟随、不重试）。
//!
//! 完整性：响应必须自洽（`Content-Length` 不足即报错，超出按长度截断）；支持
//! `Transfer-Encoding: chunked` 并按帧解码。
//! 所有请求协商 HTTP/1.1 keep-alive；**写请求复用失败绝不重试**（避免传输层隐式重放），
//! GET/HEAD 复用失败才重建一次。响应无长度/显式 close 时连接不入池。
//!
//! 超时（ADR 0009「传输超时」）：连接逐个地址 `connect_timeout`（默认 30s）、单次读写 30s、
//! 可选整次请求总 deadline（默认关）；全部可配，超时错误一律 [`SyncError::Transport`]，
//! 不 panic、不改 TLS/重定向语义。

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::error::SyncError;
use crate::trace;

/// 明文 http 开发开关的环境变量名（只对 loopback 目标生效；`1`/`true`/`yes` 视为开启）。
pub const ALLOW_PLAINTEXT_HTTP_ENV: &str = "MENGHUNOTE_ALLOW_PLAINTEXT_HTTP";

/// 同 origin 重定向最多跟随的跳数（防止恶意 relay 用无限 30x 拖死客户端）。
pub const MAX_REDIRECTS: usize = 4;

/// 成功完成的 TLS 握手计数（诊断/真实 TLS 验收用；不含明文与失败握手）。
static TLS_HANDSHAKES: AtomicUsize = AtomicUsize::new(0);

/// 读取本进程成功 TLS 握手总数（只读诊断；不参与授权/重试判断）。
#[doc(hidden)]
#[must_use]
pub fn tls_handshake_count() -> usize {
    TLS_HANDSHAKES.load(Ordering::Relaxed)
}

/// 默认连接超时（与既有的读写 30s 语义一致；见 [`StdTcpTransport::with_connect_timeout`]）。
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// 默认单次读写超时（本模块从第一版起就是 30s，保持不变）。
pub const DEFAULT_IO_TIMEOUT: Duration = Duration::from_secs(30);

/// 允许配置的最小超时。
///
/// `std::net::TcpStream::connect_timeout` **遇到 0 会 panic**，`set_read_timeout` 对 0 返回
/// `InvalidInput`；这里统一夹到 1ms，保证"超时配置错误"只会失败、不会崩（ADR 0009 要求
/// 超时错误映射成既有 [`SyncError::Transport`]，不 panic）。
const MIN_TIMEOUT: Duration = Duration::from_millis(1);

/// [`StdTcpTransport`] 当前生效的超时配置（诊断/测试用；不参与 wire）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportTimeouts {
    /// 连接超时（每个候选地址）。
    pub connect: Duration,
    /// 单次读写超时。
    pub io: Duration,
    /// 整次请求的总预算；`None` = 不额外限制。
    pub request_deadline: Option<Duration>,
}

/// 历史默认预算（手动同步 / CLI / create / join 沿用）：连接/读写各 30s，无整次请求预算。
///
/// 与 [`StdTcpTransport::new_local_dev`] 的默认值**逐项相同**，所以把它显式传进去
/// 不会改变任何既有行为（ADR 0012 S1 的向后兼容入口）。
pub const DEFAULT_TRANSPORT_TIMEOUTS: TransportTimeouts = TransportTimeouts {
    connect: DEFAULT_CONNECT_TIMEOUT,
    io: DEFAULT_IO_TIMEOUT,
    request_deadline: None,
};

/// ADR 0012 建议的**自动同步**预算：连接 5s / 读写 10s / 整次请求 30s。
///
/// 只描述"自动同步场景"该用什么；**S1 不启用自动同步**，手动路径仍用
/// [`DEFAULT_TRANSPORT_TIMEOUTS`]。S3 接线时由 `ServiceConfig` 显式选中它。
pub const AUTOSYNC_TRANSPORT_TIMEOUTS: TransportTimeouts = TransportTimeouts {
    connect: Duration::from_secs(5),
    io: Duration::from_secs(10),
    request_deadline: Some(Duration::from_secs(30)),
};

/// 一个 HTTP 请求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// 方法（GET/PUT/POST）。
    pub method: &'static str,
    /// 路径 + query（以 `/` 开头）。
    pub path: String,
    /// 头（小写名）。
    pub headers: Vec<(String, String)>,
    /// 请求体。
    pub body: Vec<u8>,
}

/// 一个 HTTP 响应。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// 状态码。
    pub status: u16,
    /// 响应体。
    pub body: Vec<u8>,
}

/// HTTP 传输抽象（测试注入点）。
pub trait HttpTransport {
    /// 发送请求并返回响应。
    ///
    /// 网络/读截断返回 [`SyncError::Transport`]；本地证书校验失败返回 [`SyncError::Tls`]；
    /// 对端 alert/握手协议失败返回 [`SyncError::TlsHandshake`]（可重试，不是信任结论）；
    /// 明文/重定向策略拒绝返回 [`SyncError::TransportPolicy`]。
    fn send(&mut self, request: &HttpRequest) -> Result<HttpResponse, SyncError>;
}

/// 传输安全策略。
///
/// 默认（[`TransportPolicy::production`]）只允许 `https://`。明文 `http://` **只在**
/// 目标是 loopback 且显式选择本地开发策略时可用；非 loopback 明文在任何策略下都拒绝。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportPolicy {
    /// 是否允许 loopback 明文 http（仅开发）。
    pub allow_plaintext_localhost: bool,
}

impl TransportPolicy {
    /// 生产策略：只允许 https（明文一律拒绝）。
    #[must_use]
    pub const fn production() -> Self {
        Self {
            allow_plaintext_localhost: false,
        }
    }

    /// 本地开发策略：额外允许 `http://127.0.0.1|localhost`（非 loopback 仍拒绝）。
    #[must_use]
    pub const fn localhost_development() -> Self {
        Self {
            allow_plaintext_localhost: true,
        }
    }

    /// 从环境变量 [`ALLOW_PLAINTEXT_HTTP_ENV`] 读取（未设置即生产策略）。
    #[must_use]
    pub fn from_env() -> Self {
        let enabled = std::env::var(ALLOW_PLAINTEXT_HTTP_ENV)
            .map(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes"
                )
            })
            .unwrap_or(false);
        Self {
            allow_plaintext_localhost: enabled,
        }
    }
}

/// URL scheme（只支持 http/https）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scheme {
    Http,
    Https,
}

impl Scheme {
    fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
        }
    }

    fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

/// 解析后的 URL（绝对路径，不含 fragment）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedUrl {
    scheme: Scheme,
    /// 已规范化为 ASCII 小写（DNS 大小写不敏感；比较 origin 时直接比字符串）。
    host: String,
    port: u16,
    path: String,
}

/// 使用 `std::net::TcpStream` 的极简 HTTP/1.1 传输。
///
/// 构造时只做 URL/策略校验；TLS 信任根在第一次 https 请求时装配（系统证书存储的加载
/// 失败只在该次请求上体现为 [`SyncError::Tls`]，不阻止 http 本地开发）。
///
/// ## 超时（ADR 0009「传输超时」）
///
/// 三层，全部可配、默认保持既有行为（连接/读写各 30s、无总 deadline）：
///
/// 1. **连接**（[`StdTcpTransport::with_connect_timeout`]）：解析出的**每个**地址都用
///    `TcpStream::connect_timeout` 尝试，任一成功即用；超时/拒绝都映射成
///    [`SyncError::Transport`]（不 panic、不暴露底层地址）。
/// 2. **单次读写**（[`StdTcpTransport::with_io_timeout`]）：沿用第一版的 30s。
/// 3. **整次请求**（[`StdTcpTransport::with_request_deadline`]）：`send` 的总预算，覆盖
///    重定向的各跳、连接与全部读写；每跳的 socket 超时取 `min(剩余预算, 读写超时)`，
///    预算耗尽立即返回 [`SyncError::Transport`]。
pub struct StdTcpTransport {
    scheme: Scheme,
    host: String,
    port: u16,
    /// 单次读写超时。
    timeout: Duration,
    /// 连接超时（逐个地址尝试时每个地址的上限）。
    connect_timeout: Duration,
    /// 整次 `send` 的总预算；`None` = 不额外限制（默认，保持第一版行为）。
    request_deadline: Option<Duration>,
    policy: TransportPolicy,
    extra_roots: Vec<CertificateDer<'static>>,
    tls_config: Option<Arc<ClientConfig>>,
    /// 空闲的 keep-alive 连接（所有方法成功后都可入池；克隆体各自持有空池）。
    ///
    /// 大同步会给 relay 发成百上千次请求；每次新建 TCP+TLS 在当前部署上会触发
    /// 握手排队/超时（现场约 19s 的 `relay TLS 读写超时`）。复用连接后同一对象
    /// 的分片/状态/控制请求共享一条 TLS 通道，握手次数从 O(请求数) 降到 O(轮次)。
    pool: Arc<Mutex<Option<(PooledStream, Instant)>>>,
    /// 可选共享池；origin/策略不匹配时退回 `pool`。
    shared_pool: Option<SharedTransportPool>,
}

/// 跨客户端共享的 keep-alive 连接池（app worker 注入；按 origin + 传输策略绑定）。
///
/// `StdTcpTransport::clone()`（并发预取 fork）仍返回**独立空池**；共享池只给主
/// 同步路径顺序复用，避免把并发预取退化成串行。
#[derive(Clone)]
pub struct SharedTransportPool {
    origin: String,
    policy: TransportPolicy,
    /// 额外信任根的 SHA-256 指纹（空根为固定哈希）；不同根集不得复用 TLS 连接。
    trust_roots_hash: [u8; 32],
    pool: Arc<Mutex<Option<(PooledStream, Instant)>>>,
}

/// 额外信任根的稳定指纹（长度前缀 + DER 字节；空集也有确定值）。
pub(crate) fn trust_roots_hash<'a>(roots: impl IntoIterator<Item = &'a [u8]>) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for root in roots {
        hasher.update(u64::try_from(root.len()).unwrap_or(u64::MAX).to_be_bytes());
        hasher.update(root);
    }
    hasher.finalize().into()
}

impl SharedTransportPool {
    pub(crate) fn new(origin: String, policy: TransportPolicy, trust_roots_hash: [u8; 32]) -> Self {
        Self {
            origin,
            policy,
            trust_roots_hash,
            pool: Arc::new(Mutex::new(None)),
        }
    }

    fn matches(&self, origin: &str, policy: TransportPolicy, trust_roots_hash: [u8; 32]) -> bool {
        self.origin == origin && self.policy == policy && self.trust_roots_hash == trust_roots_hash
    }
}

/// 一条可复用的连接（明文或 TLS）。
enum PooledStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl PooledStream {
    fn set_timeouts(&self, timeout: Duration) -> std::io::Result<()> {
        match self {
            Self::Plain(stream) => {
                stream.set_read_timeout(Some(timeout))?;
                stream.set_write_timeout(Some(timeout))
            }
            Self::Tls(stream) => {
                stream.sock.set_read_timeout(Some(timeout))?;
                stream.sock.set_write_timeout(Some(timeout))
            }
        }
    }

    const fn is_tls(&self) -> bool {
        matches!(self, Self::Tls(_))
    }
}

impl Read for PooledStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.read(buf),
            Self::Tls(stream) => stream.read(buf),
        }
    }
}

impl Write for PooledStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.write(buf),
            Self::Tls(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Plain(stream) => stream.flush(),
            Self::Tls(stream) => stream.flush(),
        }
    }
}

impl Clone for StdTcpTransport {
    fn clone(&self) -> Self {
        Self {
            scheme: self.scheme,
            host: self.host.clone(),
            port: self.port,
            timeout: self.timeout,
            connect_timeout: self.connect_timeout,
            request_deadline: self.request_deadline,
            policy: self.policy,
            extra_roots: self.extra_roots.clone(),
            tls_config: self.tls_config.clone(),
            // 并发预取的每个 fork 各自独立一条连接，避免共享池把并发退化成串行。
            pool: Arc::new(Mutex::new(None)),
            shared_pool: None,
        }
    }
}

impl StdTcpTransport {
    /// 按**环境变量**策略构造（默认只允许 https）。
    ///
    /// ⚠️ 生产入口**不得**调用本函数：它读 [`ALLOW_PLAINTEXT_HTTP_ENV`]，等于允许
    /// 环境变量放宽传输策略（ADR 0013 §1 禁止）。生产统一走
    /// [`crate::relay_policy::production_transport`]（显式
    /// [`TransportPolicy::production`]）；本函数只保留给既有测试/历史调用点。
    pub fn new(base_url: &str) -> Result<Self, SyncError> {
        Self::new_with_policy(base_url, TransportPolicy::from_env())
    }

    /// 本机开发构造：显式允许 `http://127.0.0.1|localhost`。
    ///
    /// 仅用于本地联调（例如 `examples/e2e_localhost.rs` 对 `dev_server`）；生产路径必须用
    /// [`StdTcpTransport::new`] + https。
    pub fn new_local_dev(base_url: &str) -> Result<Self, SyncError> {
        Self::new_with_policy(base_url, TransportPolicy::localhost_development())
    }

    /// 本机开发构造 + **显式传输预算**（ADR 0012 S1：预算由调用方/配置决定，不在这里硬编）。
    ///
    /// `timeouts = None` 时与 [`Self::new_local_dev`] 完全一致（历史默认，向后兼容）；
    /// `Some` 时逐项应用连接 / 读写 / 整次请求预算。0 仍会被夹到 1ms（配置错误不 panic）。
    pub fn new_local_dev_with(
        base_url: &str,
        timeouts: Option<TransportTimeouts>,
    ) -> Result<Self, SyncError> {
        let transport = Self::new_local_dev(base_url)?;
        let Some(timeouts) = timeouts else {
            return Ok(transport);
        };
        let transport = transport
            .with_connect_timeout(timeouts.connect)
            .with_io_timeout(timeouts.io);
        Ok(match timeouts.request_deadline {
            Some(deadline) => transport.with_request_deadline(deadline),
            None => transport,
        })
    }

    /// 按显式策略构造。
    pub fn new_with_policy(base_url: &str, policy: TransportPolicy) -> Result<Self, SyncError> {
        let parsed = parse_url(base_url)?;
        if parsed.path != "/" {
            return Err(SyncError::TransportPolicy(format!(
                "base_url 不支持路径前缀（收到 {:?}）；只接受 scheme://host:port",
                parsed.path
            )));
        }
        if parsed.scheme == Scheme::Http {
            if !policy.allow_plaintext_localhost {
                return Err(SyncError::TransportPolicy(format!(
                    "拒绝明文 http://{}:{}：生产必须 https；本机开发需显式开启（{ALLOW_PLAINTEXT_HTTP_ENV}=1 或 \
                     TransportPolicy::localhost_development）",
                    parsed.host, parsed.port
                )));
            }
            if !is_loopback_host(&parsed.host) {
                return Err(SyncError::TransportPolicy(format!(
                    "拒绝明文 http://{}:{}：明文只允许 loopback（127.0.0.1 / ::1 / localhost），\
                     非 loopback 主机必须使用 https",
                    parsed.host, parsed.port
                )));
            }
        }
        Ok(Self {
            scheme: parsed.scheme,
            host: parsed.host,
            port: parsed.port,
            timeout: DEFAULT_IO_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            request_deadline: None,
            policy,
            extra_roots: Vec::new(),
            tls_config: None,
            pool: Arc::new(Mutex::new(None)),
            shared_pool: None,
        })
    }

    /// 注入跨客户端共享池；只有 canonical origin 与传输策略都一致才使用。
    #[must_use]
    pub(crate) fn with_shared_pool(mut self, pool: SharedTransportPool) -> Self {
        self.shared_pool = Some(pool);
        self
    }

    /// 当前可用的池：共享池匹配时用它，否则用实例自己的空池。
    fn active_pool(&self) -> Arc<Mutex<Option<(PooledStream, Instant)>>> {
        self.shared_pool
            .as_ref()
            .filter(|pool| {
                pool.matches(
                    &self.canonical_origin(),
                    self.policy,
                    trust_roots_hash(self.extra_roots.iter().map(AsRef::as_ref)),
                )
            })
            .map_or_else(|| Arc::clone(&self.pool), |pool| Arc::clone(&pool.pool))
    }

    /// 与 `RelayOrigin::as_str()` 同形的 canonical 字符串（默认端口省略、IPv6 加括号）。
    fn canonical_origin(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == self.scheme.default_port() {
            format!("{}://{host}", self.scheme.as_str())
        } else {
            format!("{}://{host}:{}", self.scheme.as_str(), self.port)
        }
    }

    /// 设置连接超时（每个候选地址的上限；默认 [`DEFAULT_CONNECT_TIMEOUT`]）。
    ///
    /// 0 会被夹到 1ms（`connect_timeout` 对 0 会 panic，这里不允许把配置错误变成崩溃）。
    #[must_use]
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout.max(MIN_TIMEOUT);
        self
    }

    /// 设置单次读写超时（默认 [`DEFAULT_IO_TIMEOUT`]，与第一版一致）。
    #[must_use]
    pub fn with_io_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout.max(MIN_TIMEOUT);
        self
    }

    /// 设置整次 `send` 的总 deadline（含重定向各跳、连接与所有读写）。
    ///
    /// 默认 `None`（只受连接/读写超时约束）。0 会被夹到 1ms。
    #[must_use]
    pub fn with_request_deadline(mut self, deadline: Duration) -> Self {
        self.request_deadline = Some(deadline.max(MIN_TIMEOUT));
        self
    }

    /// 当前配置的超时（诊断/测试用）。
    #[must_use]
    pub fn timeouts(&self) -> TransportTimeouts {
        TransportTimeouts {
            connect: self.connect_timeout,
            io: self.timeout,
            request_deadline: self.request_deadline,
        }
    }

    /// 注入额外信任根（DER 编码的 CA 证书）。系统根证书仍然生效。
    ///
    /// 用于私有 CA / 自签部署；证书非法时立即返回 [`SyncError::Tls`]。
    pub fn with_extra_roots(
        mut self,
        roots: impl IntoIterator<Item = impl AsRef<[u8]>>,
    ) -> Result<Self, SyncError> {
        let mut probe = RootCertStore::empty();
        for root in roots {
            let der = CertificateDer::from(root.as_ref().to_vec());
            probe
                .add(der.clone())
                .map_err(|err| SyncError::Tls(format!("注入的信任根不是合法 CA 证书：{err}")))?;
            self.extra_roots.push(der);
        }
        // 信任集合变了，丢弃旧配置（下一次请求重建）。
        self.tls_config = None;
        Ok(self)
    }

    /// 当前策略（诊断/测试用）。
    #[must_use]
    pub fn policy(&self) -> TransportPolicy {
        self.policy
    }

    /// 建立 TCP 连接：解析出全部地址后逐个 `connect_timeout`，任一成功即可。
    ///
    /// 失败一律映射成 [`SyncError::Transport`]（不 panic、不把底层地址/原因拼进消息：
    /// relay 地址不是秘密，但错误文本要能被上层稳定分类）。
    fn connect(&self, deadline: Option<Instant>) -> Result<TcpStream, SyncError> {
        let started = Instant::now();
        let mut timeout = self.connect_timeout;
        if let Some(at) = deadline {
            let remaining = at.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                trace::error("http", "连接 relay 超时：请求总 deadline 已耗尽");
                return Err(SyncError::Transport(
                    "连接 relay 超时（请求总 deadline 已耗尽）",
                ));
            }
            timeout = timeout.min(remaining);
        }
        // `connect_timeout` 对 0 会 panic，统一夹到 1ms。
        let timeout = timeout.max(MIN_TIMEOUT);
        let addrs = match (self.host.as_str(), self.port).to_socket_addrs() {
            Ok(addrs) => addrs,
            Err(error) => {
                trace::error("http", format!("解析 relay 地址失败：{error}"));
                return Err(SyncError::Transport("解析 relay 地址失败"));
            }
        };
        let mut timed_out = false;
        let mut attempted = 0usize;
        for addr in addrs {
            attempted += 1;
            let attempt_started = Instant::now();
            match TcpStream::connect_timeout(&addr, timeout) {
                Ok(stream) => {
                    trace::info(
                        "http",
                        format!(
                            "TCP 连接 {addr} 成功（{:.1}ms）",
                            attempt_started.elapsed().as_secs_f64() * 1000.0
                        ),
                    );
                    return Ok(stream);
                }
                Err(err) => {
                    timed_out |= matches!(err.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock);
                    trace::warn(
                        "http",
                        format!(
                            "TCP 连接 {addr} 失败（{:.1}ms）：{err}",
                            attempt_started.elapsed().as_secs_f64() * 1000.0
                        ),
                    );
                }
            }
        }
        if attempted == 0 {
            trace::error("http", "relay 地址解析结果为空");
            return Err(SyncError::Transport("relay 地址解析结果为空"));
        }
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        if timed_out {
            trace::error(
                "http",
                format!("连接 relay 超时（{elapsed:.1}ms，试过 {attempted} 个地址）"),
            );
            Err(SyncError::Transport("连接 relay 超时"))
        } else {
            trace::error(
                "http",
                format!("连接 relay 失败（{elapsed:.1}ms，试过 {attempted} 个地址）"),
            );
            Err(SyncError::Transport("连接 relay 失败"))
        }
    }

    /// 单独完成一次 HTTP 交换（不处理重定向）。
    ///
    /// `deadline` 是整次 `send` 的预算截止点：socket 读写超时取 `min(读写超时, 剩余预算)`，
    /// 预算耗尽时直接返回 [`SyncError::Transport`]，不再碰 socket。
    fn exchange(
        &mut self,
        request: &HttpRequest,
        deadline: Option<Instant>,
    ) -> Result<RawResponse, SyncError> {
        let started = Instant::now();
        let io_timeout = match deadline {
            None => self.timeout,
            Some(at) => {
                let remaining = at.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    trace::error("http", "请求超时：总 deadline 已耗尽");
                    return Err(SyncError::Transport("请求超时（总 deadline 已耗尽）"));
                }
                remaining.min(self.timeout).max(MIN_TIMEOUT)
            }
        };
        trace::info(
            "http",
            format!(
                "{} {} → {}://{}:{}（io_timeout={:.0}ms）",
                request.method,
                trace::redact_path(&request.path),
                self.scheme.as_str(),
                self.host,
                self.port,
                io_timeout.as_secs_f64() * 1000.0
            ),
        );
        let host_header = self.host_header();
        // GET/HEAD 可安全重试；POST/PUT 的失败重放语义由上层 request_id 去重，传输层
        // 绝不替写请求做隐式重试（否则一次连接抖动会变成重复提交）。
        let idempotent = matches!(request.method, "GET" | "HEAD");

        // 先取出 guard 再进入分支：`if let` 的临时 guard 会活到整个块结束，
        // 块内再 `lock()` 存储会自锁。
        let pool = self.active_pool();
        let pooled = pool
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some((mut pooled, idle_since)) = pooled {
            if idle_since.elapsed() >= KEEP_ALIVE_IDLE_TIMEOUT {
                trace::info("http", "keep-alive 空闲超过 25s，丢弃并新建连接");
            } else if pooled.set_timeouts(io_timeout).is_ok() {
                trace::info("http", "复用 keep-alive 连接");
                match round_trip(&mut pooled, request, &host_header) {
                    Ok((parsed, keep)) => {
                        if keep {
                            *pool.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
                                Some((pooled, Instant::now()));
                        }
                        trace_http_response(started, &parsed);
                        return Ok(parsed);
                    }
                    Err(error) if idempotent => {
                        // 空闲连接被对端/中间设备关掉是正常竞态：GET/HEAD 可重建一次。
                        trace::warn(
                            "http",
                            format!("keep-alive 复用失败，重建连接重试一次：{error}"),
                        );
                    }
                    Err(error) => {
                        // 写请求已经可能部分发出，重试会重复提交；原样返回错误。
                        trace::warn(
                            "http",
                            format!("keep-alive 复用失败（写请求不重试）：{error}"),
                        );
                        return Err(error);
                    }
                }
            }
        }

        let mut connection = self.open_connection(deadline, io_timeout)?;
        let (parsed, keep) = round_trip(&mut connection, request, &host_header)?;
        if keep {
            *pool.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
                Some((connection, Instant::now()));
        }
        trace_http_response(started, &parsed);
        Ok(parsed)
    }

    /// 新建一条连接并完成 TLS 握手（明文则直接返回）。
    ///
    /// 对**可重试**的连接/握手失败（`Transport` / `TlsHandshake`，例如入口排队导致的
    /// 握手超时）重试一次新连接；`Tls`（本地证书校验失败）绝不重试。
    fn open_connection(
        &mut self,
        deadline: Option<Instant>,
        io_timeout: Duration,
    ) -> Result<PooledStream, SyncError> {
        match self.open_connection_once(deadline, io_timeout) {
            Ok(stream) => Ok(stream),
            Err(SyncError::Transport(message)) => {
                trace::warn("http", format!("连接失败，重试一次：{message}"));
                self.open_connection_once(deadline, io_timeout)
            }
            Err(SyncError::TlsHandshake(message)) => {
                trace::warn("http", format!("TLS 握手失败，重试一次：{message}"));
                self.open_connection_once(deadline, io_timeout)
            }
            Err(error) => Err(error),
        }
    }

    fn open_connection_once(
        &mut self,
        deadline: Option<Instant>,
        io_timeout: Duration,
    ) -> Result<PooledStream, SyncError> {
        let stream = self.connect(deadline)?;
        if let Err(error) = stream.set_read_timeout(Some(io_timeout)) {
            trace::error("http", format!("设置读超时失败：{error}"));
            return Err(SyncError::Transport("设置读超时失败"));
        }
        if let Err(error) = stream.set_write_timeout(Some(io_timeout)) {
            trace::error("http", format!("设置写超时失败：{error}"));
            return Err(SyncError::Transport("设置写超时失败"));
        }
        match self.scheme {
            Scheme::Http => Ok(PooledStream::Plain(stream)),
            Scheme::Https => {
                let config = self.tls_config()?;
                let server_name = ServerName::try_from(self.host.clone()).map_err(|_| {
                    SyncError::TransportPolicy(format!("主机名不能用于 TLS 校验：{:?}", self.host))
                })?;
                let connection = ClientConnection::new(config, server_name)
                    .map_err(|err| SyncError::Tls(format!("构建 TLS 连接失败：{err}")))?;
                let mut tls = StreamOwned::new(connection, stream);
                // 先单独完成握手：证书链/主机名/有效期错误在这里变成 Tls，不混进后续 IO。
                let handshake_started = Instant::now();
                if let Err(err) = tls.conn.complete_io(&mut tls.sock) {
                    let mapped = map_tls_io(err);
                    trace::error(
                        "http",
                        format!(
                            "TLS 握手失败（{:.1}ms）：{mapped}",
                            handshake_started.elapsed().as_secs_f64() * 1000.0
                        ),
                    );
                    return Err(mapped);
                }
                TLS_HANDSHAKES.fetch_add(1, Ordering::Relaxed);
                trace::info(
                    "http",
                    format!(
                        "TLS 握手完成（{:.1}ms）",
                        handshake_started.elapsed().as_secs_f64() * 1000.0
                    ),
                );
                Ok(PooledStream::Tls(Box::new(tls)))
            }
        }
    }

    /// 延迟装配 TLS 客户端配置（系统根 + 注入根）。
    fn tls_config(&mut self) -> Result<Arc<ClientConfig>, SyncError> {
        if let Some(config) = &self.tls_config {
            return Ok(Arc::clone(config));
        }
        let mut roots = RootCertStore::empty();
        let native = rustls_native_certs::load_native_certs();
        let (native_added, _) = roots.add_parsable_certificates(native.certs);
        for der in &self.extra_roots {
            roots
                .add(der.clone())
                .map_err(|err| SyncError::Tls(format!("注入的信任根不是合法 CA 证书：{err}")))?;
        }
        if roots.is_empty() {
            return Err(SyncError::Tls(format!(
                "没有可用的信任根（系统证书存储可用 {} 张，注入 {} 张）；无法校验 relay 证书",
                native_added,
                self.extra_roots.len()
            )));
        }
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|err| SyncError::Tls(format!("rustls 协议版本配置失败：{err}")))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let config = Arc::new(config);
        self.tls_config = Some(Arc::clone(&config));
        Ok(config)
    }

    /// `Host` 头：IPv6 加方括号；默认端口（80/443）省略端口（RFC 7230 §5.4）。
    fn host_header(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == self.scheme.default_port() {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }

    /// 解析 3xx 的 `Location`，只接受同 origin 目标，返回下一跳的 path(+query)。
    fn same_origin_target(&self, current_path: &str, location: &str) -> Result<String, SyncError> {
        let location = location.trim();
        if location.is_empty() {
            return Err(SyncError::TransportPolicy(
                "重定向 Location 为空".to_owned(),
            ));
        }
        let mut path = if location.contains("://") {
            let parsed = parse_url(location)?;
            if parsed.scheme == Scheme::Http && self.scheme == Scheme::Https {
                return Err(SyncError::TransportPolicy(format!(
                    "拒绝 https→http 降级重定向：{location}"
                )));
            }
            if parsed.scheme != self.scheme || parsed.host != self.host || parsed.port != self.port
            {
                return Err(SyncError::TransportPolicy(format!(
                    "拒绝跨 origin 重定向：{}://{}:{} → {}://{}:{}",
                    self.scheme.as_str(),
                    self.host,
                    self.port,
                    parsed.scheme.as_str(),
                    parsed.host,
                    parsed.port
                )));
            }
            parsed.path
        } else if location.starts_with("//") {
            return Err(SyncError::TransportPolicy(
                "拒绝协议相对重定向（//host/path）：无法保证同 origin".to_owned(),
            ));
        } else if location.starts_with('/') {
            location.to_owned()
        } else if let Some(query) = location.strip_prefix('?') {
            let base = current_path.split('#').next().unwrap_or(current_path);
            let base_path = base.split('?').next().unwrap_or(base);
            format!("{base_path}?{query}")
        } else {
            // 相对路径：拼到当前 path 的目录下（只用于转发，不做路径规范化）。
            let base = current_path.split('#').next().unwrap_or(current_path);
            let base = base.split('?').next().unwrap_or(base);
            match base.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/{location}"),
                None => format!("/{location}"),
            }
        };
        if let Some((before_fragment, _)) = path.split_once('#') {
            path = before_fragment.to_owned();
        }
        if !path.starts_with('/') {
            return Err(SyncError::TransportPolicy(format!(
                "重定向目标不是绝对路径：{location:?}"
            )));
        }
        if path.chars().any(|c| c.is_control() || c == ' ') {
            return Err(SyncError::TransportPolicy(
                "重定向目标含控制字符/空格，拒绝拼进请求行".to_owned(),
            ));
        }
        Ok(path)
    }
}

impl HttpTransport for StdTcpTransport {
    fn send(&mut self, request: &HttpRequest) -> Result<HttpResponse, SyncError> {
        // 总预算在**整次 send** 上计时（含重定向各跳），不是每跳重置。
        let deadline = self.request_deadline.map(|total| Instant::now() + total);
        let mut current = request.clone();
        let mut hops = 0usize;
        loop {
            let raw = self.exchange(&current, deadline)?;
            if !matches!(raw.status, 301..=303 | 307 | 308) {
                return Ok(HttpResponse {
                    status: raw.status,
                    body: raw.body,
                });
            }
            let location = raw.location.ok_or_else(|| {
                SyncError::TransportPolicy(format!("HTTP {} 重定向缺少 Location", raw.status))
            })?;
            let next_path = self.same_origin_target(&current.path, &location)?;
            hops += 1;
            if hops > MAX_REDIRECTS {
                return Err(SyncError::TransportPolicy(format!(
                    "重定向超过 {MAX_REDIRECTS} 跳，拒绝继续跟随"
                )));
            }
            rewrite_for_redirect(&mut current, raw.status);
            current.path = next_path;
        }
    }
}

/// 一条未经业务解析的响应（保留 `Location` 供重定向策略判断）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct RawResponse {
    status: u16,
    location: Option<String>,
    body: Vec<u8>,
}

fn write_request<W: Write>(
    stream: &mut W,
    request: &HttpRequest,
    host_header: &str,
    keep_alive: bool,
) -> std::io::Result<()> {
    let connection = if keep_alive { "keep-alive" } else { "close" };
    let mut head = format!(
        "{} {} HTTP/1.1\r\nHost: {host_header}\r\nConnection: {connection}\r\nContent-Length: {}\r\n",
        request.method,
        request.path,
        request.body.len()
    );
    for (name, value) in &request.headers {
        // 防御 header 注入：名字/值里不允许 CR/LF（调用方在本 crate 内，仍显式拒绝）。
        if name.contains(['\r', '\n']) || value.contains(['\r', '\n']) {
            return Err(std::io::Error::new(
                ErrorKind::InvalidInput,
                "header 含 CR/LF",
            ));
        }
        head.push_str(name);
        head.push_str(": ");
        head.push_str(value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(&request.body)?;
    stream.flush()
}

/// 把 rustls 的 IO 错误拆成三类（分类决定上层是退避重试还是安全暂停）：
///
/// - **本地证书校验失败**（`InvalidCertificate`/`InvalidCertRevocationList`）→
///   [`SyncError::Tls`]：我们收到了对端证书、且它没通过信任规则，重试不会变合法；
/// - **对端 alert / 握手协议错误** → [`SyncError::TlsHandshake`]：握手没有建立，没有
///   任何对端身份被接受或信任（`received fatal alert: UnrecognisedName` 属于此类，常见于
///   入口按 SNI 拒绝/链路干扰/隧道抖动），**必须可重试**，不能当成安全暂停；
/// - **纯网络/IO 失败** → [`SyncError::Transport`]（可重试）。
fn map_tls_io(error: std::io::Error) -> SyncError {
    if let Some(cause) = rustls_cause(&error) {
        return classify_rustls_error(cause);
    }
    match error.kind() {
        ErrorKind::UnexpectedEof => SyncError::Transport("relay 连接被对端关闭（响应不完整）"),
        ErrorKind::WouldBlock | ErrorKind::TimedOut => SyncError::Transport("relay TLS 读写超时"),
        _ => SyncError::Transport("relay TLS 读写失败"),
    }
}

/// rustls 错误 → 上层分类（语义见 [`map_tls_io`]）。
fn classify_rustls_error(error: &rustls::Error) -> SyncError {
    match error {
        // 只有"收到的证书没通过本地信任规则"才是确定性拒绝（安全暂停）。
        rustls::Error::InvalidCertificate(_) | rustls::Error::InvalidCertRevocationList(_) => {
            SyncError::Tls(error.to_string())
        }
        // 对端 alert（例如 `received fatal alert: UnrecognisedName`）与握手协议错误：
        // 握手没有建立，信任事实没有任何变化；按传输失败退避重试。
        _ => SyncError::TlsHandshake(error.to_string()),
    }
}

/// 从 `io::Error` 的 cause 链里找 `rustls::Error`（握手失败时 rustls 用它包装证书错误）。
fn rustls_cause(error: &std::io::Error) -> Option<&rustls::Error> {
    let inner = error.get_ref()?;
    if let Some(cause) = inner.downcast_ref::<rustls::Error>() {
        return Some(cause);
    }
    let mut source = inner.source();
    while let Some(current) = source {
        if let Some(cause) = current.downcast_ref::<rustls::Error>() {
            return Some(cause);
        }
        source = current.source();
    }
    None
}

fn trace_http_response(started: Instant, parsed: &RawResponse) {
    trace::info(
        "http",
        format!(
            "HTTP {} body={}B（总 {:.1}ms）",
            parsed.status,
            parsed.body.len(),
            started.elapsed().as_secs_f64() * 1000.0
        ),
    );
}

fn map_stream_error(
    stream: &PooledStream,
    error: std::io::Error,
    context: &'static str,
) -> SyncError {
    if stream.is_tls() {
        map_tls_io(error)
    } else {
        trace::error("http", format!("{context}：{error}"));
        SyncError::Transport(context)
    }
}

/// 写请求并读完整响应；返回 `(响应, 是否可复用连接)`。
fn round_trip(
    stream: &mut PooledStream,
    request: &HttpRequest,
    host_header: &str,
) -> Result<(RawResponse, bool), SyncError> {
    // 所有方法都协商 keep-alive；是否真正复用由响应头决定，写请求复用失败不重试。
    let keep_alive = true;
    if let Err(error) = write_request(stream, request, host_header, keep_alive) {
        let mapped = map_stream_error(stream, error, "写请求失败");
        trace::error("http", format!("写请求失败：{mapped}"));
        return Err(mapped);
    }
    read_framed_response(stream, request.method == "HEAD")
}

/// 按 HTTP/1.1 分帧读响应：Content-Length / chunked / 无长度（读到 EOF，连接不可复用）。
/// 单次 HTTP 响应体硬上限（含 chunked 累计）。
///
/// 合法响应最大是单个对象分片（`MAX_ASSET_ENVELOPE`/`MAX_PART_CIPHERTEXT`，远小于
/// 此值）或一页 `/log`；32 MiB 给未来留余量，同时保证恶意 `Content-Length`/
/// chunk 声明不会在分配时 OOM。
const MAX_RESPONSE_BODY: usize = 32 * 1024 * 1024;
/// 空闲连接复用上限：低于常见反向代理 60–75s 的 idle timeout，避免每次空闲后
/// 先打一次"复用失败"再重连。
const KEEP_ALIVE_IDLE_TIMEOUT: Duration = Duration::from_secs(25);
/// 允许的 `1xx` 中间响应数量上限（防无限 Early Hints）。
const MAX_INFORMATIONAL_RESPONSES: usize = 8;
/// chunked trailer 行数/字节上限（防无限 trailer 挂死）。
const MAX_TRAILER_LINES: usize = 64;
const MAX_TRAILER_BYTES: usize = 8 * 1024;

struct ParsedHead {
    version: String,
    status: u16,
    content_length: Option<usize>,
    chunked: bool,
    close: bool,
    location: Option<String>,
}

fn parse_response_head(head: &[u8]) -> Result<ParsedHead, SyncError> {
    let text = std::str::from_utf8(head).map_err(|_| SyncError::Transport("响应头不是 ASCII"))?;
    let mut lines = text.split("\r\n");
    let status_line = lines.next().ok_or(SyncError::Transport("缺少状态行"))?;
    let mut parts = status_line.split_whitespace();
    let version = parts.next().ok_or(SyncError::Transport("状态行非法"))?;
    if !version.starts_with("HTTP/") {
        return Err(SyncError::Transport("状态行协议版本非法"));
    }
    let status = parts
        .next()
        .ok_or(SyncError::Transport("状态行非法"))?
        .parse::<u16>()
        .map_err(|_| SyncError::Transport("状态码非法"))?;
    if !(100..=999).contains(&status) {
        return Err(SyncError::Transport("状态码越界"));
    }
    let mut content_lengths: Vec<usize> = Vec::new();
    let mut transfer_codings: Vec<String> = Vec::new();
    let mut close = false;
    let mut location = None;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(SyncError::Transport("响应头缺少冒号"));
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        match name.as_str() {
            "content-length" => {
                let length = value
                    .parse::<usize>()
                    .map_err(|_| SyncError::Transport("Content-Length 非法"))?;
                content_lengths.push(length);
            }
            "transfer-encoding" => {
                for token in value.split(',') {
                    let token = token.trim().to_ascii_lowercase();
                    if !token.is_empty() {
                        transfer_codings.push(token);
                    }
                }
            }
            "connection" => {
                close |= value
                    .split(',')
                    .any(|token| token.trim().eq_ignore_ascii_case("close"));
            }
            "location" => location = Some(value.to_owned()),
            _ => {}
        }
    }
    let content_length = match content_lengths.as_slice() {
        [] => None,
        [length] => Some(*length),
        [first, rest @ ..] if rest.iter().all(|other| other == first) => Some(*first),
        _ => return Err(SyncError::Transport("Content-Length 冲突")),
    };
    let chunked = if transfer_codings.is_empty() {
        false
    } else if transfer_codings.len() == 1 && transfer_codings[0] == "chunked" {
        true
    } else {
        return Err(SyncError::Transport("不支持的 Transfer-Encoding"));
    };
    if chunked && content_length.is_some() {
        return Err(SyncError::Transport(
            "响应同时含 Content-Length 与 chunked（拒绝以消除请求走私歧义）",
        ));
    }
    Ok(ParsedHead {
        version: version.to_owned(),
        status,
        content_length,
        chunked,
        close,
        location,
    })
}

/// 按 HTTP/1.1 分帧读响应：Content-Length / chunked / 无长度（读到 EOF，连接不可复用）。
fn read_framed_response(
    stream: &mut PooledStream,
    head_request: bool,
) -> Result<(RawResponse, bool), SyncError> {
    let mut informational = 0usize;
    let parsed = loop {
        let head = read_response_head(stream)?;
        let parsed = parse_response_head(&head)?;
        if parsed.status == 101 {
            return Err(SyncError::Transport("不支持 101 协议升级"));
        }
        if parsed.status < 200 {
            informational += 1;
            if informational > MAX_INFORMATIONAL_RESPONSES {
                return Err(SyncError::Transport("1xx 中间响应过多"));
            }
            // 1xx 没有 body：丢弃并继续读最终响应头，绝不把连接放回池中。
            continue;
        }
        break parsed;
    };

    let no_body = head_request || matches!(parsed.status, 204 | 304);
    let (body, framed) = if no_body {
        (Vec::new(), true)
    } else if parsed.chunked {
        (read_chunked_body(stream)?, true)
    } else if let Some(length) = parsed.content_length {
        if length > MAX_RESPONSE_BODY {
            return Err(SyncError::Transport("响应体超过 32MiB 上限"));
        }
        let mut body = vec![0u8; length];
        stream
            .read_exact(&mut body)
            .map_err(|error| map_stream_error(stream, error, "读响应失败/被截断"))?;
        (body, true)
    } else {
        // 无长度：服务端必须关闭连接；用 `take` 防止无限增长。
        let mut body = Vec::new();
        let result = {
            let mut limited = (&mut *stream).take((MAX_RESPONSE_BODY + 1) as u64);
            limited.read_to_end(&mut body)
        };
        result.map_err(|error| map_stream_error(stream, error, "读响应失败/被截断"))?;
        if body.len() > MAX_RESPONSE_BODY {
            return Err(SyncError::Transport("响应体超过 32MiB 上限"));
        }
        (body, false)
    };
    // HTTP/1.0 默认不保持；只有明确 `Connection: keep-alive` 才复用，这里保守不复用。
    let keep = framed && parsed.version != "HTTP/1.0" && !parsed.close;
    Ok((
        RawResponse {
            status: parsed.status,
            location: parsed.location,
            body,
        },
        keep,
    ))
}

fn read_response_head(stream: &mut PooledStream) -> Result<Vec<u8>, SyncError> {
    const MAX_HEAD: usize = 64 * 1024;
    let mut head = Vec::new();
    loop {
        let mut byte = [0u8; 1];
        let read = stream
            .read(&mut byte)
            .map_err(|error| map_stream_error(stream, error, "读响应头失败"))?;
        if read == 0 {
            return Err(SyncError::Transport("relay 在响应头完成前关闭连接"));
        }
        head.push(byte[0]);
        if head.ends_with(b"\r\n\r\n") {
            return Ok(head);
        }
        if head.len() > MAX_HEAD {
            return Err(SyncError::Transport("响应头超过 64KiB 上限"));
        }
    }
}

fn read_chunked_body(stream: &mut PooledStream) -> Result<Vec<u8>, SyncError> {
    let mut body = Vec::new();
    loop {
        let line = read_ascii_line(stream)?;
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| SyncError::Transport("chunked 分片长度非法"))?;
        if size == 0 {
            let mut trailer_lines = 0usize;
            let mut trailer_bytes = 0usize;
            loop {
                let trailer = read_ascii_line(stream)?;
                trailer_lines += 1;
                trailer_bytes = trailer_bytes.saturating_add(trailer.len());
                if trailer_lines > MAX_TRAILER_LINES || trailer_bytes > MAX_TRAILER_BYTES {
                    return Err(SyncError::Transport("chunked trailer 超过上限"));
                }
                if trailer.is_empty() {
                    break;
                }
            }
            return Ok(body);
        }
        if size > MAX_RESPONSE_BODY || body.len().saturating_add(size) > MAX_RESPONSE_BODY {
            return Err(SyncError::Transport("chunked 响应体超过 32MiB 上限"));
        }
        let mut chunk = vec![0u8; size];
        stream
            .read_exact(&mut chunk)
            .map_err(|error| map_stream_error(stream, error, "读 chunked 分片失败"))?;
        body.extend_from_slice(&chunk);
        let mut crlf = [0u8; 2];
        stream
            .read_exact(&mut crlf)
            .map_err(|error| map_stream_error(stream, error, "读 chunked 分片失败"))?;
        if &crlf != b"\r\n" {
            return Err(SyncError::Transport("chunked 分片缺少 CRLF"));
        }
    }
}

fn read_ascii_line(stream: &mut PooledStream) -> Result<String, SyncError> {
    const MAX_LINE: usize = 8 * 1024;
    let mut line = Vec::new();
    loop {
        let mut byte = [0u8; 1];
        let read = stream
            .read(&mut byte)
            .map_err(|error| map_stream_error(stream, error, "读 chunked 行失败"))?;
        if read == 0 {
            return Err(SyncError::Transport("chunked 响应提前结束"));
        }
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
        if line.len() > MAX_LINE {
            return Err(SyncError::Transport("chunked 行超过 8KiB 上限"));
        }
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8(line).map_err(|_| SyncError::Transport("chunked 行不是 ASCII"))
}

#[cfg(test)]
fn parse_raw_response(raw: &[u8]) -> Result<RawResponse, SyncError> {
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or(SyncError::Transport("响应头不完整"))?;
    let head =
        std::str::from_utf8(&raw[..split]).map_err(|_| SyncError::Transport("响应头不是 ASCII"))?;
    let mut lines = head.split("\r\n");
    let status_line = lines.next().ok_or(SyncError::Transport("缺少状态行"))?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .ok_or(SyncError::Transport("状态行非法"))?
        .parse::<u16>()
        .map_err(|_| SyncError::Transport("状态码非法"))?;
    let mut chunked = false;
    let mut content_length: Option<usize> = None;
    let mut location = None;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            if name == "content-length" {
                content_length = value.parse().ok();
            } else if name == "transfer-encoding" && value.eq_ignore_ascii_case("chunked") {
                chunked = true;
            } else if name == "location" {
                location = Some(value.to_owned());
            }
        }
    }
    if chunked {
        return Err(SyncError::Transport("不支持 chunked 响应"));
    }
    let body = &raw[split + 4..];
    let body = match content_length {
        Some(length) => body
            .get(..length)
            .ok_or(SyncError::Transport("响应体被截断"))?
            .to_vec(),
        None => body.to_vec(),
    };
    Ok(RawResponse {
        status,
        location,
        body,
    })
}

/// 3xx 之后的方法/请求体改写：303 一律 GET；301/302 遵循浏览器惯例把 POST 降为 GET；
/// 307/308 保留方法与原始 body（重放同一份 CBOR 请求）。
fn rewrite_for_redirect(request: &mut HttpRequest, status: u16) {
    let downgrade_to_get =
        status == 303 || ((status == 301 || status == 302) && request.method == "POST");
    if downgrade_to_get {
        request.method = "GET";
        request.body.clear();
        request.headers.retain(|(name, _)| {
            !matches!(
                name.as_str(),
                "content-type" | "content-length" | "transfer-encoding"
            )
        });
    }
}

/// 解析 URL（`scheme://[host]:port[/path][?query][#fragment]`）。
fn parse_url(url: &str) -> Result<ParsedUrl, SyncError> {
    let url = url.trim();
    let (scheme_text, rest) = url.split_once("://").ok_or_else(|| {
        SyncError::TransportPolicy(format!(
            "URL 缺少 scheme（需要 http:// 或 https://）：{url:?}"
        ))
    })?;
    let scheme = match scheme_text.to_ascii_lowercase().as_str() {
        "https" => Scheme::Https,
        "http" => Scheme::Http,
        other => {
            return Err(SyncError::TransportPolicy(format!(
                "不支持的 URL scheme {other:?}（只支持 http/https）"
            )))
        }
    };
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..cut];
    let mut path = rest[cut..].to_owned();
    if path.is_empty() {
        path.push('/');
    } else if path.starts_with('?') || path.starts_with('#') {
        path.insert(0, '/');
    }
    let (host, port) = parse_authority(authority, scheme)?;
    Ok(ParsedUrl {
        scheme,
        host,
        port,
        path,
    })
}

fn parse_authority(authority: &str, scheme: Scheme) -> Result<(String, u16), SyncError> {
    if authority.is_empty() {
        return Err(SyncError::TransportPolicy("URL 缺少主机名".to_owned()));
    }
    if authority.contains('@') {
        return Err(SyncError::TransportPolicy(
            "URL 不允许携带 userinfo（user:pass@host）；凭据必须走认证协议".to_owned(),
        ));
    }
    let (host, port_text) = if let Some(after_bracket) = authority.strip_prefix('[') {
        let (host, rest) = after_bracket.split_once(']').ok_or_else(|| {
            SyncError::TransportPolicy(format!("IPv6 地址缺少右括号 ]：{authority:?}"))
        })?;
        match rest {
            "" => (host, None),
            _ => {
                let port = rest.strip_prefix(':').ok_or_else(|| {
                    SyncError::TransportPolicy(format!("IPv6 地址格式非法：{authority:?}"))
                })?;
                (host, Some(port))
            }
        }
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if host.contains(':') {
            return Err(SyncError::TransportPolicy(format!(
                "裸 IPv6 地址必须写成 [::1]：{authority:?}"
            )));
        }
        if port.is_empty() {
            return Err(SyncError::TransportPolicy(format!(
                "端口为空：{authority:?}"
            )));
        }
        (host, Some(port))
    } else {
        (authority, None)
    };
    if host.is_empty() {
        return Err(SyncError::TransportPolicy("URL 缺少主机名".to_owned()));
    }
    if host.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(SyncError::TransportPolicy(format!(
            "主机名含空白/控制字符：{host:?}"
        )));
    }
    let port = match port_text {
        Some(text) => text
            .parse::<u16>()
            .map_err(|_| SyncError::TransportPolicy(format!("端口不是合法 u16：{text:?}")))?,
        None => scheme.default_port(),
    };
    if port == 0 {
        return Err(SyncError::TransportPolicy("端口不能为 0".to_owned()));
    }
    Ok((host.to_ascii_lowercase(), port))
}

/// 明文目标是否 loopback（`localhost` 或 loopback IP 字面量）。
fn is_loopback_host(host: &str) -> bool {
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<std::net::IpAddr>()
        .map(|ip| ip.is_loopback())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transport(base_url: &str) -> StdTcpTransport {
        StdTcpTransport::new_with_policy(base_url, TransportPolicy::production())
            .expect("transport")
    }

    fn ping() -> HttpRequest {
        HttpRequest {
            method: "GET",
            path: "/v1/ping".to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// 起一个**只 accept、只读不写**的本地 listener：客户端只能等到自己的超时。
    ///
    /// 确定性：对端一个字节都不写，所以"多久返回"完全由客户端超时配置决定
    /// （不依赖网络抖动、不 sleep；线程在客户端关闭后自然结束）。
    fn silent_peer() -> (std::net::SocketAddr, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1:0");
        let addr = listener.local_addr().expect("local_addr");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            // 读到客户端关闭为止，**一个字节都不回**：连接保持打开，客户端只能等超时。
            let mut buffer = [0_u8; 256];
            while let Ok(read) = stream.read(&mut buffer) {
                if read == 0 {
                    break;
                }
            }
        });
        (addr, handle)
    }

    #[test]
    fn peer_tls_alerts_are_retryable_handshake_failures_not_certificate_pauses() {
        use rustls::AlertDescription;

        // 现场：入口按 SNI 拒绝 → 客户端收到 `received fatal alert: UnrecognisedName`。
        // 握手没有建立、没有对端身份被信任：必须可重试，不能进安全暂停。
        let alert = classify_rustls_error(&rustls::Error::AlertReceived(
            AlertDescription::UnrecognisedName,
        ));
        assert!(
            matches!(
                &alert,
                SyncError::TlsHandshake(message) if message.contains("UnrecognisedName")
            ),
            "对端 alert 必须是握手失败：{alert:?}"
        );
        assert!(alert.is_retryable(), "对端 alert 必须可重试：{alert:?}");

        let no_cert = classify_rustls_error(&rustls::Error::NoCertificatesPresented);
        assert!(matches!(no_cert, SyncError::TlsHandshake(_)), "{no_cert:?}");
        assert!(no_cert.is_retryable(), "{no_cert:?}");

        // 对照：本地证书校验失败仍是确定性拒绝（不可重试）。
        let expired = classify_rustls_error(&rustls::Error::InvalidCertificate(
            rustls::CertificateError::Expired,
        ));
        assert!(matches!(expired, SyncError::Tls(_)), "{expired:?}");
        assert!(
            !expired.is_retryable(),
            "证书校验失败不能变成可重试：{expired:?}"
        );
    }

    #[test]
    fn request_deadline_cuts_off_a_silent_peer() {
        let (addr, handle) = silent_peer();
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("loopback 明文开发策略")
        .with_request_deadline(Duration::from_millis(200));

        let started = Instant::now();
        let error = transport.send(&ping()).expect_err("对端不回包必须超时");
        let elapsed = started.elapsed();

        assert!(
            matches!(error, SyncError::Transport(_)),
            "超时错误必须映射成既有 Transport（不 panic、不混成 Tls）：{error:?}"
        );
        assert!(
            elapsed >= Duration::from_millis(100),
            "必须在 read 上真的等到超时，不能立刻返回：{elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(10),
            "总 deadline 必须生效（默认读写超时是 30s，不能真等满）：{elapsed:?}"
        );
        // 失败必须留下可粘贴的诊断轨迹（不是为了断言而断言：现场"relay 传输失败"
        // 只有一句静态文案，用户无从判断卡在哪一步）。
        assert_eq!(
            trace::last_error().map(|event| event.scope),
            Some("http"),
            "传输失败必须记录 http 错误轨迹"
        );
        handle.join().expect("silent peer 线程应正常退出");
    }

    #[test]
    fn explicit_budget_is_applied_and_none_keeps_history() {
        // ADR 0012 S1：预算由调用方传入，`new_local_dev_with` 只是逐项应用。
        let with_budget = StdTcpTransport::new_local_dev_with(
            "http://127.0.0.1:18080",
            Some(AUTOSYNC_TRANSPORT_TIMEOUTS),
        )
        .expect("loopback dev");
        assert_eq!(with_budget.timeouts(), AUTOSYNC_TRANSPORT_TIMEOUTS);
        assert_eq!(with_budget.timeouts().connect, Duration::from_secs(5));
        assert_eq!(with_budget.timeouts().io, Duration::from_secs(10));
        assert_eq!(
            with_budget.timeouts().request_deadline,
            Some(Duration::from_secs(30))
        );

        // 历史默认：`None` 与不带预算构造逐项一致（手动/CLI 现状不变）。
        let historical =
            StdTcpTransport::new_local_dev_with("http://127.0.0.1:18080", None).expect("loopback");
        assert_eq!(historical.timeouts(), DEFAULT_TRANSPORT_TIMEOUTS);
        assert_eq!(
            historical.timeouts(),
            StdTcpTransport::new_local_dev("http://127.0.0.1:18080")
                .expect("loopback")
                .timeouts()
        );
    }

    #[test]
    fn injected_request_budget_cuts_off_a_silent_peer() {
        // 复用 silent peer 模式：不引入真实网络/抖动，超时由预算决定。
        let (addr, handle) = silent_peer();
        let mut transport = StdTcpTransport::new_local_dev_with(
            &format!("http://{addr}"),
            Some(TransportTimeouts {
                connect: Duration::from_millis(200),
                io: Duration::from_secs(5),
                request_deadline: Some(Duration::from_millis(200)),
            }),
        )
        .expect("loopback 明文开发策略");

        let started = Instant::now();
        let error = transport.send(&ping()).expect_err("对端不回包必须超时");
        let elapsed = started.elapsed();
        assert!(matches!(error, SyncError::Transport(_)), "{error:?}");
        assert!(
            elapsed >= Duration::from_millis(100),
            "必须在 read 上真的等到超时：{elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(3),
            "注入的 200ms 总预算必须生效（读写默认 5s，不能真等满）：{elapsed:?}"
        );
        handle.join().expect("silent peer 线程应正常退出");
    }

    #[test]
    fn timeout_config_is_applied_and_zero_is_clamped() {
        let transport = StdTcpTransport::new_local_dev("http://127.0.0.1:18080")
            .expect("loopback dev")
            .with_connect_timeout(Duration::from_millis(150))
            .with_io_timeout(Duration::from_millis(250))
            .with_request_deadline(Duration::from_millis(350));
        assert_eq!(
            transport.timeouts(),
            TransportTimeouts {
                connect: Duration::from_millis(150),
                io: Duration::from_millis(250),
                request_deadline: Some(Duration::from_millis(350)),
            }
        );
        // 默认值保持既有语义（连接/读写各 30s，无总 deadline）。
        let defaults =
            StdTcpTransport::new_local_dev("http://127.0.0.1:18080").expect("loopback dev");
        assert_eq!(defaults.timeouts().connect, Duration::from_secs(30));
        assert_eq!(defaults.timeouts().io, Duration::from_secs(30));
        assert_eq!(defaults.timeouts().request_deadline, None);

        // 0 一律夹到 1ms：配置错误不能变成 panic（`connect_timeout(0)` 会 panic）。
        let clamped = StdTcpTransport::new_local_dev("http://127.0.0.1:18080")
            .expect("loopback dev")
            .with_connect_timeout(Duration::ZERO)
            .with_io_timeout(Duration::ZERO)
            .with_request_deadline(Duration::ZERO);
        assert_eq!(clamped.timeouts().connect, Duration::from_millis(1));
        assert_eq!(clamped.timeouts().io, Duration::from_millis(1));
        assert_eq!(
            clamped.timeouts().request_deadline,
            Some(Duration::from_millis(1))
        );
    }

    #[test]
    #[ignore = "需要真正不可达的地址才会等满连接超时；容器/CI 里常立刻返回网络不可达（避免 flaky），本地手工跑"]
    fn connect_timeout_to_unreachable_address_is_a_transport_error() {
        // 192.0.2.0/24 是 RFC 5737 的 TEST-NET-1（保留、不可路由）；明文非 loopback 会被
        // 策略拒绝，所以这里用 https（构造只做 URL 校验，不发起连接）。
        let mut transport = StdTcpTransport::new("https://192.0.2.1:443")
            .expect("https 构造只做 URL 校验")
            .with_connect_timeout(Duration::from_millis(200))
            .with_request_deadline(Duration::from_millis(500));
        let started = Instant::now();
        let error = transport.send(&ping()).expect_err("不可达地址必须失败");
        assert!(
            matches!(error, SyncError::Transport(_)),
            "连接超时必须映射成 Transport：{error:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "连接超时必须受 200ms 配置与 500ms 总 deadline 约束：{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn plaintext_is_rejected_by_default_but_allowed_for_explicit_localhost_dev() {
        // 生产策略：loopback 明文也拒绝（默认必须 https）。
        assert!(matches!(
            StdTcpTransport::new_with_policy(
                "http://127.0.0.1:8080",
                TransportPolicy::production()
            ),
            Err(SyncError::TransportPolicy(_))
        ));
        // 显式开发策略：loopback 明文可以构造。
        let dev = StdTcpTransport::new_with_policy(
            "http://127.0.0.1:8080",
            TransportPolicy::localhost_development(),
        )
        .expect("loopback dev");
        assert_eq!(dev.host, "127.0.0.1");
        assert_eq!(dev.port, 8080);
        assert_eq!(dev.scheme, Scheme::Http);
        assert!(dev.policy().allow_plaintext_localhost);
        assert!(StdTcpTransport::new_local_dev("http://localhost:18080").is_ok());
        assert!(StdTcpTransport::new_local_dev("http://[::1]:18080").is_ok());
        // 非 loopback 明文即使显式开启也拒绝。
        assert!(matches!(
            StdTcpTransport::new_local_dev("http://relay.example:8080"),
            Err(SyncError::TransportPolicy(_))
        ));
        assert!(matches!(
            StdTcpTransport::new_local_dev("http://192.168.1.10:8080"),
            Err(SyncError::TransportPolicy(_))
        ));
        // 0.0.0.0 不是 loopback。
        assert!(StdTcpTransport::new_local_dev("http://0.0.0.0:8080").is_err());
    }

    #[test]
    fn https_defaults_and_url_validation() {
        let tls = transport("https://Relay.Example");
        assert_eq!(tls.host, "relay.example");
        assert_eq!(tls.port, 443);
        assert_eq!(tls.scheme, Scheme::Https);
        let tls = transport("https://relay.example:8443");
        assert_eq!(tls.port, 8443);
        assert_eq!(tls.host_header(), "relay.example:8443");
        assert_eq!(
            transport("https://relay.example").host_header(),
            "relay.example"
        );
        assert_eq!(transport("https://[::1]:8443").host_header(), "[::1]:8443");

        for bad in [
            "relay.example",
            "ftp://relay.example",
            "https://relay.example/api",
            "https://relay.example:notaport",
            "https://:8443",
            "https://user:pass@relay.example",
            "https://relay.example:0",
            "https://::1:8443",
        ] {
            assert!(
                StdTcpTransport::new(bad).is_err(),
                "非法 URL 必须拒绝：{bad}"
            );
        }
    }

    #[test]
    fn env_switch_enables_only_loopback_plaintext() {
        std::env::set_var(ALLOW_PLAINTEXT_HTTP_ENV, "1");
        let transport =
            StdTcpTransport::new("http://127.0.0.1:8080").expect("env 开关只放行 loopback 明文");
        assert!(transport.policy().allow_plaintext_localhost);
        assert!(
            StdTcpTransport::new("http://relay.example:8080").is_err(),
            "env 开关不能放行非 loopback 明文"
        );
        std::env::remove_var(ALLOW_PLAINTEXT_HTTP_ENV);
        assert!(!TransportPolicy::from_env().allow_plaintext_localhost);
        assert!(StdTcpTransport::new("http://127.0.0.1:8080").is_err());
    }

    #[test]
    fn redirects_must_stay_on_the_same_origin() {
        let tls = transport("https://relay.example:8443");
        // 同 origin：绝对 URL / 绝对路径 / 相对路径 / 仅 query 都可以跟随。
        assert_eq!(
            tls.same_origin_target("/v1/x", "https://relay.example:8443/v2?q=1")
                .expect("同 origin 绝对 URL"),
            "/v2?q=1"
        );
        assert_eq!(
            tls.same_origin_target("/v1/x", "/v2").expect("绝对路径"),
            "/v2"
        );
        assert_eq!(
            tls.same_origin_target("/v1/x", "sibling")
                .expect("相对路径"),
            "/v1/sibling"
        );
        assert_eq!(
            tls.same_origin_target("/v1/x?a=1", "?b=2")
                .expect("仅 query"),
            "/v1/x?b=2"
        );
        assert_eq!(
            tls.same_origin_target("/v1/x#frag", "/v2#frag")
                .expect("fragment 丢弃"),
            "/v2"
        );
        // 跨 origin / 降级 / 协议相对：一律拒绝。
        for bad in [
            "https://evil.example/v2",
            "https://127.0.0.1:8443/v2",
            "https://relay.example:9443/v2",
            "http://relay.example:8443/v2",
            "//evil.example/v2",
            "/v2 with space",
            "",
        ] {
            assert!(
                matches!(
                    tls.same_origin_target("/v1/x", bad),
                    Err(SyncError::TransportPolicy(_))
                ),
                "必须拒绝的重定向：{bad}"
            );
        }
    }

    #[test]
    fn redirect_method_rewrite_keeps_signed_body_only_for_307_308() {
        let mut post = HttpRequest {
            method: "POST",
            path: "/v1/x".to_owned(),
            headers: vec![("content-type".to_owned(), "application/cbor".to_owned())],
            body: vec![1, 2, 3],
        };
        rewrite_for_redirect(&mut post, 307);
        assert_eq!(post.method, "POST");
        assert_eq!(post.body, vec![1, 2, 3]);
        rewrite_for_redirect(&mut post, 303);
        assert_eq!(post.method, "GET");
        assert!(post.body.is_empty());
        assert!(post.headers.is_empty());

        let mut put = HttpRequest {
            method: "PUT",
            path: "/v1/x".to_owned(),
            headers: Vec::new(),
            body: vec![9],
        };
        rewrite_for_redirect(&mut put, 301);
        assert_eq!(put.method, "PUT", "301 不降级非 POST 方法");
        assert_eq!(put.body, vec![9]);
    }

    #[test]
    fn parses_response_with_content_length_and_location() {
        let raw = b"HTTP/1.1 201 Created\r\nContent-Length: 3\r\n\r\nabc";
        let response = parse_raw_response(raw).expect("parse");
        assert_eq!(response.status, 201);
        assert_eq!(response.body, b"abc");
        assert_eq!(response.location, None);

        let raw = b"HTTP/1.1 302 Found\r\nLocation: /v2\r\nContent-Length: 0\r\n\r\n";
        let response = parse_raw_response(raw).expect("parse");
        assert_eq!(response.status, 302);
        assert_eq!(response.location.as_deref(), Some("/v2"));

        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc";
        assert!(parse_raw_response(raw).is_err(), "截断必须报错");
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n";
        assert!(parse_raw_response(raw).is_err(), "chunked 不支持");
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nabcdef";
        assert_eq!(parse_raw_response(raw).expect("按长度截断").body, b"abcde");
    }

    // ---------------------------------------------------------------- keep-alive

    fn read_request(stream: &mut std::net::TcpStream) {
        let mut head = Vec::new();
        loop {
            let mut byte = [0u8; 1];
            let read = stream.read(&mut byte).expect("读请求头");
            assert_ne!(read, 0, "客户端提前关闭");
            head.push(byte[0]);
            if head.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let text = String::from_utf8(head).expect("请求头 ASCII");
        let length = text
            .lines()
            .find_map(|line| {
                line.split_once(':')
                    .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                    .and_then(|(_, value)| value.trim().parse::<usize>().ok())
            })
            .unwrap_or(0);
        let mut body = vec![0u8; length];
        if length > 0 {
            stream.read_exact(&mut body).expect("读请求体");
        }
    }

    fn write_response(stream: &mut std::net::TcpStream, body: &[u8], keep_alive: bool) {
        let connection = if keep_alive { "keep-alive" } else { "close" };
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: {connection}\r\n\r\n",
            body.len()
        )
        .expect("写响应头");
        stream.write_all(body).expect("写响应体");
        stream.flush().expect("flush");
    }

    fn get(path: &str) -> HttpRequest {
        HttpRequest {
            method: "GET",
            path: path.to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    #[test]
    fn get_requests_reuse_one_keep_alive_connection() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            accepts_server.fetch_add(1, Ordering::SeqCst);
            for index in 0..2 {
                read_request(&mut stream);
                write_response(&mut stream, format!("resp{index}").as_bytes(), true);
            }
            // 等客户端关闭，避免服务端先 drop 造成竞态。
            let mut buffer = [0u8; 16];
            let _ = stream.read(&mut buffer);
        });
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("transport");
        let first = transport.send(&get("/a")).expect("第一次 GET");
        let second = transport.send(&get("/b")).expect("第二次 GET");
        assert_eq!(first.body, b"resp0");
        assert_eq!(second.body, b"resp1");
        assert_eq!(
            accepts.load(Ordering::SeqCst),
            1,
            "两次 GET 必须复用同一条 TCP 连接"
        );
        drop(transport);
        server.join().expect("server");
    }

    #[test]
    fn post_requests_reuse_one_keep_alive_connection() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            accepts_server.fetch_add(1, Ordering::SeqCst);
            for index in 0..2 {
                read_request(&mut stream);
                write_response(&mut stream, format!("resp{index}").as_bytes(), true);
            }
            let mut buffer = [0u8; 16];
            let _ = stream.read(&mut buffer);
        });
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("transport");
        let post = |path: &str| HttpRequest {
            method: "POST",
            path: path.to_owned(),
            headers: vec![("content-type".to_owned(), "application/cbor".to_owned())],
            body: vec![1, 2, 3],
        };
        assert_eq!(
            transport.send(&post("/a")).expect("第一次 POST").body,
            b"resp0"
        );
        assert_eq!(
            transport.send(&post("/b")).expect("第二次 POST").body,
            b"resp1"
        );
        assert_eq!(
            accepts.load(Ordering::SeqCst),
            1,
            "两次 POST 必须复用同一条 TCP 连接"
        );
        drop(transport);
        server.join().expect("server");
    }

    #[test]
    fn write_reuse_failure_is_not_retried() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            accepts_server.fetch_add(1, Ordering::SeqCst);
            read_request(&mut stream);
            // 先成功响应并声明 keep-alive，然后立刻关闭：客户端池里的连接已失效。
            write_response(&mut stream, b"first", true);
            drop(stream);
            // 等客户端完成第二次 send 后再检查：若它错误重放，会在这里收到第二条连接。
            let _ = done_rx.recv_timeout(std::time::Duration::from_secs(1));
            listener.set_nonblocking(true).expect("nonblocking");
            if let Ok((mut replay, _)) = listener.accept() {
                accepts_server.fetch_add(1, Ordering::SeqCst);
                read_request(&mut replay);
                write_response(&mut replay, b"replayed", true);
            }
        });
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("transport");
        let post = |path: &str| HttpRequest {
            method: "POST",
            path: path.to_owned(),
            headers: Vec::new(),
            body: vec![1, 2, 3],
        };
        assert_eq!(
            transport.send(&post("/a")).expect("第一次 POST").body,
            b"first"
        );
        let error = transport
            .send(&post("/b"))
            .expect_err("失效池连接上的写请求必须失败");
        assert!(matches!(error, SyncError::Transport(_)), "{error:?}");
        let _ = done_tx.send(());
        drop(transport);
        server.join().expect("server");
        assert_eq!(
            accepts.load(Ordering::SeqCst),
            1,
            "写请求失败后不得自动重连重放"
        );
    }

    #[test]
    fn trust_roots_hash_is_order_and_content_sensitive() {
        let a = trust_roots_hash([b"root-a".as_slice()]);
        let b = trust_roots_hash([b"root-b".as_slice()]);
        let ab = trust_roots_hash([b"root-a".as_slice(), b"root-b".as_slice()]);
        let ba = trust_roots_hash([b"root-b".as_slice(), b"root-a".as_slice()]);
        assert_ne!(a, b);
        assert_ne!(ab, ba, "顺序不同也必须视为不同根集，避免复用错连接");
        assert_eq!(
            trust_roots_hash(std::iter::empty()),
            trust_roots_hash(std::iter::empty())
        );
    }

    #[test]
    fn shared_pool_reuses_one_connection_across_transports() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            accepts_server.fetch_add(1, Ordering::SeqCst);
            for _ in 0..2 {
                read_request(&mut stream);
                write_response(&mut stream, b"shared", true);
            }
            let mut buffer = [0u8; 16];
            let _ = stream.read(&mut buffer);
        });
        let pool = SharedTransportPool::new(
            format!("http://{addr}"),
            TransportPolicy::localhost_development(),
            trust_roots_hash(std::iter::empty()),
        );
        let mut first = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("first")
        .with_shared_pool(pool.clone());
        let mut second = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("second")
        .with_shared_pool(pool);
        assert_eq!(first.send(&get("/a")).expect("first GET").body, b"shared");
        assert_eq!(second.send(&get("/b")).expect("second GET").body, b"shared");
        assert_eq!(
            accepts.load(Ordering::SeqCst),
            1,
            "不同 transport 必须共享同一条 keep-alive 连接"
        );
        drop((first, second));
        server.join().expect("server");
    }

    #[test]
    fn shared_pool_ignores_other_origin_and_clone_stays_independent() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let server = std::thread::spawn(move || {
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().expect("accept");
                accepts_server.fetch_add(1, Ordering::SeqCst);
                read_request(&mut stream);
                write_response(&mut stream, b"x", false);
            }
        });
        let wrong_origin = SharedTransportPool::new(
            "http://127.0.0.1:1".to_owned(),
            TransportPolicy::localhost_development(),
            trust_roots_hash(std::iter::empty()),
        );
        let mut first = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("first")
        .with_shared_pool(wrong_origin.clone());
        let mut clone = first.clone();
        assert_eq!(first.send(&get("/a")).expect("first").body, b"x");
        // origin 不匹配：共享池不能复用，必须新建连接。
        assert_eq!(first.send(&get("/b")).expect("second").body, b"x");
        // prefetch fork 的 clone 必须独立空池，即使 origin 相同也不能复用主路径连接。
        assert_eq!(clone.send(&get("/c")).expect("clone").body, b"x");
        assert_eq!(accepts.load(Ordering::SeqCst), 3);
        server.join().expect("server");
    }

    #[test]
    fn keep_alive_reconnects_when_server_closes_the_connection() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let server = std::thread::spawn(move || {
            for index in 0..2 {
                let (mut stream, _) = listener.accept().expect("accept");
                accepts_server.fetch_add(1, Ordering::SeqCst);
                read_request(&mut stream);
                write_response(&mut stream, format!("resp{index}").as_bytes(), false);
                // `Connection: close`：服务端发完即关。
            }
        });
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("transport");
        assert_eq!(
            transport.send(&get("/a")).expect("第一次 GET").body,
            b"resp0"
        );
        assert_eq!(
            transport.send(&get("/b")).expect("第二次 GET").body,
            b"resp1"
        );
        assert_eq!(
            accepts.load(Ordering::SeqCst),
            2,
            "Connection: close 后必须重建连接"
        );
        server.join().expect("server");
    }

    #[test]
    fn oversized_or_invalid_content_length_is_rejected_without_allocation() {
        for (label, header) in [
            ("oversized", "Content-Length: 999999999\r\n"),
            ("invalid", "Content-Length: abc\r\n"),
            ("conflict", "Content-Length: 1\r\nContent-Length: 2\r\n"),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            let addr = listener.local_addr().expect("addr");
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().expect("accept");
                read_request(&mut stream);
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\n{header}Connection: keep-alive\r\n\r\n"
                );
                let _ = stream.flush();
            });
            let mut transport = StdTcpTransport::new_with_policy(
                &format!("http://{addr}"),
                TransportPolicy::localhost_development(),
            )
            .expect("transport");
            let error = transport.send(&get("/a")).expect_err(label);
            assert!(
                matches!(error, SyncError::Transport(_)),
                "{label}: {error:?}"
            );
            let _ = server.join();
        }
    }

    #[test]
    fn informational_response_is_skipped_before_the_final_response() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            accepts_server.fetch_add(1, Ordering::SeqCst);
            read_request(&mut stream);
            stream
                .write_all(
                    b"HTTP/1.1 103 Early Hints\r\n\r\n\
                      HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\
                      Connection: keep-alive\r\n\r\nok",
                )
                .expect("1xx + 200");
            read_request(&mut stream);
            write_response(&mut stream, b"ok2", true);
            let mut buffer = [0u8; 16];
            let _ = stream.read(&mut buffer);
        });
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("transport");
        assert_eq!(
            transport.send(&get("/a")).expect("1xx 后最终响应").body,
            b"ok"
        );
        assert_eq!(transport.send(&get("/b")).expect("复用连接").body, b"ok2");
        assert_eq!(accepts.load(Ordering::SeqCst), 1);
        drop(transport);
        server.join().expect("server");
    }

    #[test]
    fn oversized_chunk_is_rejected() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            read_request(&mut stream);
            // 33,554,433 > 32 MiB：必须在分配前拒绝。
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\
                 Connection: keep-alive\r\n\r\n2000001\r\n"
            );
            let _ = stream.flush();
        });
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("transport");
        let error = transport.send(&get("/a")).expect_err("超大 chunk");
        assert!(matches!(error, SyncError::Transport(_)), "{error:?}");
        let _ = server.join();
    }

    #[test]
    fn chunked_response_is_decoded_and_connection_reused() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let accepts = Arc::new(AtomicUsize::new(0));
        let accepts_server = Arc::clone(&accepts);
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            accepts_server.fetch_add(1, Ordering::SeqCst);
            read_request(&mut stream);
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\
                      Connection: keep-alive\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
                )
                .expect("chunked 响应");
            read_request(&mut stream);
            write_response(&mut stream, b"world", true);
            let mut buffer = [0u8; 16];
            let _ = stream.read(&mut buffer);
        });
        let mut transport = StdTcpTransport::new_with_policy(
            &format!("http://{addr}"),
            TransportPolicy::localhost_development(),
        )
        .expect("transport");
        assert_eq!(
            transport.send(&get("/a")).expect("chunked GET").body,
            b"hello"
        );
        assert_eq!(
            transport.send(&get("/b")).expect("第二次 GET").body,
            b"world"
        );
        assert_eq!(accepts.load(Ordering::SeqCst), 1, "chunked 后仍复用连接");
        drop(transport);
        server.join().expect("server");
    }
}
