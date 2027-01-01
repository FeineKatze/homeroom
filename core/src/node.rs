//! The networked node: one QUIC endpoint that accepts connections, dials
//! paired peers and runs a sync session on each connection.

use std::{
    collections::HashMap,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail};
use automerge::sync;
use serde::Serialize;
use tokio::{
    sync::{Notify, mpsc, watch},
    task::{JoinHandle, JoinSet},
    time::{Instant, sleep, timeout},
};

use crate::{
    Device, Event, PairingEnd, RevokedDevice,
    addr::{ConnPath, is_tailnet, local_ips},
    discovery::{
        Candidate, DiscoveryMode, KnownAddressLocator, MdnsLocator, PeerLocator, parse_host_port,
    },
    doc::SCHEMA_VERSION,
    error::{ErrorCode, code_of, coded, fail, recode},
    identity::{Fingerprint, device_id_of_cert},
    pairing::{self, PairingCode, RespondError},
    repeats::Repeats,
    revoke::Revocation,
    store::{StoredAddr, TrustedPeer},
    tls,
    untis::share::{Login, Reply},
    wire::{self},
    wire::{DeviceInfo, Message},
};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::discovery::TailscaleLocator;

const SERVER_NAME: &str = "homeroom.local";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How often a session checks whether our name or addresses changed.
const INFO_CHECK_INTERVAL: Duration = Duration::from_secs(5);
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the receiving user has to answer an offered login.
const UNTIS_ANSWER_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_PAIRING_FAILURES: u32 = 5;
const CLOSE_NORMAL: u32 = 0;
const CLOSE_DUPLICATE: u32 = 1;
const CLOSE_REMOVED: u32 = 2;

#[derive(Clone)]
pub struct NodeOptions {
    /// Advertise and browse with mDNS.
    pub mdns: bool,
    /// Command that runs the Tailscale CLI, to ask it for peer addresses.
    /// `None` turns this off; ignored on mobile.
    pub tailscale_cli: Option<Vec<String>>,
    /// Treat loopback as a usable network, to test two instances on one
    /// machine.
    pub include_loopback: bool,
    /// In auto mode, how long to rely on LAN discovery alone.
    pub fallback_delay: Duration,
    /// Only make outgoing connections, from a random port. For one-off
    /// pairing while another process may own the configured port.
    pub client_only: bool,
    /// The data format announced to peers. Only tests change it.
    pub schema_version: u32,
    /// How long a pairing code stays valid.
    pub pairing_ttl: Duration,
    /// Additional discovery methods.
    pub extra_locators: Vec<Arc<dyn PeerLocator>>,
}

impl Default for NodeOptions {
    fn default() -> Self {
        Self {
            mdns: true,
            tailscale_cli: Some(vec!["tailscale".into()]),
            include_loopback: false,
            fallback_delay: Duration::from_secs(5),
            client_only: false,
            schema_version: SCHEMA_VERSION,
            pairing_ttl: Duration::from_secs(5 * 60),
            extra_locators: Vec::new(),
        }
    }
}

/// A paired peer as a UI wants to show it.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Clone, Debug, Serialize)]
pub struct PeerStatus {
    pub id: String,
    pub name: String,
    pub online: bool,
    /// Set while online.
    pub path: Option<ConnPath>,
    /// Set while online.
    pub addr: Option<String>,
    /// Online and both sides have the same document.
    pub synced: bool,
    /// Online, but nothing is synced because it uses a newer data format.
    pub newer_format: bool,
    /// Unix milliseconds.
    pub last_sync: Option<u64>,
    pub addresses: Vec<StoredAddr>,
    pub manual_addresses: Vec<String>,
    /// Set for a revoked device: it is never connected to again.
    pub revoked: Option<RevokedDevice>,
}

struct Session {
    serial: u64,
    conn: quinn::Connection,
    path: ConnPath,
    remote: SocketAddr,
    initiated_by_us: bool,
    synced: bool,
    newer_format: bool,
}

struct DialState {
    /// When we last became disconnected.
    since: Instant,
    next_attempt: Instant,
    failures: u32,
    active: bool,
    /// We had a connection and it dropped, so auto mode no longer holds back
    /// known addresses.
    lost: bool,
}

impl DialState {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            since: now,
            next_attempt: now,
            failures: 0,
            active: false,
            lost: false,
        }
    }

    /// State right after a connection ended. Waits a moment before redialing:
    /// a peer that is shutting down may still be advertised.
    fn after_loss() -> Self {
        let mut state = Self::new();
        state.next_attempt += Duration::from_secs(1);
        state.lost = true;
        state
    }
}

struct Inner {
    device: Arc<Device>,
    endpoint: quinn::Endpoint,
    /// The port we tell peers to dial.
    port: u16,
    options: NodeOptions,
    locators: Vec<Arc<dyn PeerLocator>>,
    sessions: Mutex<HashMap<String, Session>>,
    dials: Mutex<HashMap<String, DialState>>,
    wake: Notify,
    /// Bumped to give up on pairing attempts under way.
    cancel_pair: watch::Sender<u64>,
    serial: AtomicU64,
    /// Rejected incoming connections already reported.
    rejected: Mutex<Repeats>,
}

pub struct Node {
    inner: Arc<Inner>,
    tasks: Vec<JoinHandle<()>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One dual-stack UDP socket, or IPv4 only if the system has no IPv6.
fn bind(port: u16) -> Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let dual = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))
        // Windows defaults to IPv6 only.
        .and_then(|s| s.set_only_v6(false).map(|()| s));
    let (socket, addr) = match dual {
        Ok(s) => (s, SocketAddr::from((Ipv6Addr::UNSPECIFIED, port))),
        Err(_) => (
            Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?,
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)),
        ),
    };
    socket
        .bind(&addr.into())
        .with_context(|| format!("cannot listen on UDP port {port} (already running?)"))?;
    Ok(socket.into())
}

impl Node {
    pub async fn start(device: Arc<Device>, options: NodeOptions) -> Result<Self> {
        let settings = device.settings();
        let allow: tls::AllowClient = {
            let device = device.clone();
            // Strangers get through TLS only while a pairing code is active,
            // and then only the pairing protocol will talk to them.
            Arc::new(move |fp| {
                !device.is_revoked(fp)
                    && (device.peer_by_fingerprint(fp).is_some() || device.pairing_window_open())
            })
        };
        let server = if options.client_only {
            None
        } else {
            Some(tls::server_config(&device.identity, allow)?)
        };
        let socket = bind(if options.client_only {
            0
        } else {
            settings.port
        })?;
        let endpoint = quinn::Endpoint::new(
            quinn::EndpointConfig::default(),
            server,
            socket,
            Arc::new(quinn::TokioRuntime),
        )?;
        let port = if options.client_only {
            settings.port
        } else {
            endpoint.local_addr()?.port()
        };

        let (found_tx, found_rx) = mpsc::unbounded_channel();
        let mut locators: Vec<Arc<dyn PeerLocator>> = Vec::new();
        if !options.client_only {
            if options.mdns {
                let mdns = MdnsLocator::start(
                    device.id(),
                    &device.identity.fingerprint.to_hex(),
                    port,
                    options.include_loopback,
                    move |fp, addrs| {
                        let _ = found_tx.send((fp.to_string(), addrs.to_vec()));
                    },
                );
                match mdns {
                    Ok(m) => locators.push(Arc::new(m)),
                    // Known addresses still work without it.
                    Err(e) => device.emit(Event::Error {
                        code: ErrorCode::NetworkUnavailable,
                        message: format!("LAN discovery unavailable: {e:#}"),
                    }),
                }
            }
            locators.push(Arc::new(KnownAddressLocator));
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if let Some(command) = &options.tailscale_cli {
                locators.push(TailscaleLocator::start(command.clone()));
            }
            locators.extend(options.extra_locators.iter().cloned());
        }

        let inner = Arc::new(Inner {
            device,
            endpoint,
            port,
            options,
            locators,
            sessions: Default::default(),
            dials: Default::default(),
            wake: Notify::new(),
            cancel_pair: watch::channel(0).0,
            serial: AtomicU64::new(0),
            rejected: Default::default(),
        });

        let mut tasks = Vec::new();
        if !inner.options.client_only {
            inner.device.emit(Event::Listening { port });
            tasks.push(tokio::spawn(inner.clone().accept_loop()));
            tasks.push(tokio::spawn(inner.clone().dial_loop(found_rx)));
        }
        Ok(Self { inner, tasks })
    }

    pub fn device(&self) -> &Arc<Device> {
        &self.inner.device
    }

    pub fn port(&self) -> u16 {
        self.inner.port
    }

    /// Open a pairing window and return the code to show to the other device.
    /// The code works once and expires after [`NodeOptions::pairing_ttl`].
    pub fn pairing_code(&self) -> Result<String> {
        let ttl = self.inner.options.pairing_ttl;
        let secret = self.inner.device.start_pairing_window(ttl)?;
        Ok(PairingCode {
            fingerprint: self.inner.device.identity.fingerprint,
            secret,
            port: self.inner.port,
            addresses: local_ips(self.inner.options.include_loopback),
        }
        .encode())
    }

    /// Give up on [`Node::pair`] calls that are still under way. Too late once
    /// the other device has been told enough to complete the pairing; the call
    /// then finishes as usual.
    pub fn cancel_pair(&self) {
        self.inner.cancel_pair.send_modify(|n| *n += 1);
    }

    /// Pair with the device that showed `code`.
    /// Offer this device's WebUntis login to a connected device. Returns once
    /// its user accepted and it logged in; that can take a while.
    pub async fn send_untis(&self, peer_id: &str) -> Result<()> {
        self.inner.send_untis(peer_id).await
    }

    pub async fn pair(&self, code: &str) -> Result<PeerStatus> {
        self.inner.clone().pair(code).await
    }

    pub fn peers(&self) -> Vec<PeerStatus> {
        let peers = self.inner.device.peers();
        let sessions = lock(&self.inner.sessions);
        peers
            .into_iter()
            .map(|p| {
                let s = sessions.get(&p.id);
                PeerStatus {
                    online: s.is_some(),
                    path: s.map(|s| s.path),
                    addr: s.map(|s| s.remote.to_string()),
                    synced: s.is_some_and(|s| s.synced),
                    newer_format: s.is_some_and(|s| s.newer_format),
                    id: p.id,
                    name: p.name,
                    last_sync: p.last_sync,
                    addresses: p.addresses,
                    manual_addresses: p.manual_addresses,
                    revoked: None,
                }
            })
            .chain(
                self.inner
                    .device
                    .revoked_devices()
                    .into_iter()
                    .filter(|r| !r.this_device)
                    .map(|r| PeerStatus {
                        id: r.id.clone(),
                        name: r.name.clone().unwrap_or_else(|| r.id.clone()),
                        online: false,
                        path: None,
                        addr: None,
                        synced: false,
                        newer_format: false,
                        last_sync: None,
                        addresses: Vec::new(),
                        manual_addresses: Vec::new(),
                        revoked: Some(r),
                    }),
            )
            .collect()
    }

    /// Check that a paired peer can be reached using only what
    /// `tailscale status` says, ignoring every stored address. Nothing is
    /// changed or synced.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub async fn probe_tailscale(&self, peer_id: &str) -> Result<String> {
        let command = self
            .inner
            .options
            .tailscale_cli
            .as_deref()
            .ok_or_else(|| anyhow!("Tailscale discovery is turned off"))?;
        let mut peer = self
            .inner
            .device
            .peer(peer_id)
            .ok_or_else(|| anyhow!("no paired peer with id {peer_id}"))?;
        peer.addresses.clear();
        peer.manual_addresses.clear();
        let candidates = TailscaleLocator::query_now(command).await?.locate(&peer);
        if candidates.is_empty() {
            bail!("tailscale status lists no online node to try");
        }
        let fingerprint = Fingerprint::from_hex(&peer.fingerprint)?;
        let (conn, _, remote) = self
            .inner
            .connect(candidates, fingerprint, tls::ALPN_SYNC)
            .await
            .context("no node found by tailscale status is that peer")?;
        // A rejection of our certificate arrives just after the handshake.
        let rejected = timeout(Duration::from_secs(1), conn.closed()).await;
        conn.close(CLOSE_NORMAL.into(), b"probe");
        if let Ok(reason) = rejected {
            bail!("{remote} refused the connection: {reason}");
        }
        Ok(remote.to_string())
    }

    /// Retry unreachable peers now, e.g. after the app returns to the
    /// foreground or the user added an address.
    pub fn refresh(&self) {
        for d in lock(&self.inner.dials).values_mut() {
            d.next_attempt = Instant::now();
            d.failures = 0;
        }
        self.inner.wake.notify_one();
    }

    pub async fn shutdown(mut self) {
        for t in self.tasks.drain(..) {
            t.abort();
        }
        self.inner
            .endpoint
            .close(CLOSE_NORMAL.into(), b"shutting down");
        for l in &self.inner.locators {
            l.shutdown();
        }
        let _ = timeout(Duration::from_secs(1), self.inner.endpoint.wait_idle()).await;
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        // Already done if `shutdown` was called.
        if !self.tasks.is_empty() {
            for t in &self.tasks {
                t.abort();
            }
            self.inner
                .endpoint
                .close(CLOSE_NORMAL.into(), b"shutting down");
            for l in &self.inner.locators {
                l.shutdown();
            }
        }
    }
}

impl Inner {
    fn my_info(&self) -> DeviceInfo {
        DeviceInfo {
            name: self.device.settings().name,
            port: self.port,
            addresses: local_ips(self.options.include_loopback),
            schema_version: self.options.schema_version,
        }
    }

    fn error(&self, code: ErrorCode, message: String) {
        self.device.emit(Event::Error { code, message });
    }

    // --- incoming ---------------------------------------------------------

    async fn accept_loop(self: Arc<Self>) {
        while let Some(incoming) = self.endpoint.accept().await {
            let this = self.clone();
            tokio::spawn(async move {
                let remote = canonical(incoming.remote_address());
                if let Err(e) = this.clone().handle_incoming(incoming, remote).await {
                    // A revoked device keeps trying: say so once, not every
                    // few seconds. The port differs on each attempt.
                    let key = format!("{} {e:#}", remote.ip());
                    let message = format!("incoming connection from {remote}: {e:#}");
                    if lock(&this.rejected).first(&key, std::time::Instant::now()) {
                        this.error(ErrorCode::ConnectionRejected, message);
                    } else {
                        tracing::debug!("{message}");
                    }
                }
            });
        }
    }

    async fn handle_incoming(
        self: Arc<Self>,
        incoming: quinn::Incoming,
        remote: SocketAddr,
    ) -> Result<()> {
        let conn = match timeout(CONNECT_TIMEOUT, incoming)
            .await
            .context("TLS handshake timed out")?
        {
            Ok(conn) => conn,
            // A dialer racing several addresses gives up on all but one.
            Err(e) if abandoned(&e) => {
                tracing::debug!("{remote} abandoned a connection attempt");
                return Ok(());
            }
            Err(e) => return Err(e).context("rejected"),
        };
        let cert = tls::peer_certificate(&conn)?;
        let fingerprint = Fingerprint::of_cert(&cert);
        match tls::alpn_of(&conn).as_deref() {
            Some(tls::ALPN_PAIR) => {
                self.handle_pairing(conn, device_id_of_cert(&cert)?, fingerprint)
                    .await
            }
            Some(tls::ALPN_SYNC) => {
                let Some(peer) = self.device.peer_by_fingerprint(fingerprint) else {
                    conn.close(CLOSE_REMOVED.into(), b"not paired");
                    bail!("device is not paired");
                };
                // A dialer racing several addresses drops all but one
                // connection without opening a stream. That is not an error.
                let Ok(Ok((send, mut recv))) = timeout(HELLO_TIMEOUT, conn.accept_bi()).await
                else {
                    return Ok(());
                };
                let hello = read_hello(&mut recv).await?;
                let path = incoming_path(remote, &peer);
                self.run_session(conn, send, recv, peer.id, hello, path, remote, false)
                    .await
            }
            Some(tls::ALPN_UNTIS) => {
                // A stranger can get through TLS while a pairing code is shown.
                let Some(peer) = self.device.peer_by_fingerprint(fingerprint) else {
                    conn.close(CLOSE_REMOVED.into(), b"not paired");
                    bail!("device is not paired");
                };
                self.handle_untis(conn, peer).await
            }
            Some(tls::ALPN_REVOKED) => {
                if self.device.peer_by_fingerprint(fingerprint).is_none() {
                    conn.close(CLOSE_REMOVED.into(), b"not paired");
                    bail!("device is not paired");
                }
                self.handle_notice(conn).await
            }
            _ => bail!("unknown protocol"),
        }
    }

    async fn handle_pairing(
        &self,
        conn: quinn::Connection,
        peer_id: String,
        peer_fingerprint: Fingerprint,
    ) -> Result<()> {
        let Some(pending) = self.device.store.pending_pairing()? else {
            conn.close(CLOSE_NORMAL.into(), b"not pairing");
            bail!("pairing attempt, but no pairing code is active");
        };
        let (mut send, mut recv) = timeout(HELLO_TIMEOUT, conn.accept_bi())
            .await
            .context("pairing timed out")??;

        let accept = |info: &DeviceInfo| -> Result<()> {
            {
                // Consume the code, so it can only ever be used once.
                let _lock = self.device.store.lock()?;
                match self.device.store.pending_pairing()? {
                    Some(p) if p.secret == pending.secret => {
                        self.device.store.set_pending_pairing(None)?
                    }
                    _ => bail!("pairing code was already used"),
                }
            }
            self.device.emit(Event::PairingEnded {
                reason: PairingEnd::Used,
            });
            self.device
                .trust_peer(new_peer(peer_id.clone(), peer_fingerprint, info))
        };
        let result = timeout(
            HELLO_TIMEOUT,
            pairing::respond(
                &mut send,
                &mut recv,
                &pending.secret,
                self.device.identity.fingerprint,
                peer_fingerprint,
                self.my_info(),
                accept,
            ),
        )
        .await
        .context("pairing timed out")?;

        match result {
            Ok(info) => {
                self.wake.notify_one();
                // Wait for the joiner to close, so we know it got our last
                // message. Only then announce it: a caller may exit on `Paired`.
                let _ = send.finish();
                let _ = timeout(Duration::from_secs(5), conn.closed()).await;
                self.device.emit(Event::Paired {
                    peer_id,
                    name: info.name,
                });
                Ok(())
            }
            Err(RespondError::WrongSecret) => {
                let _lock = self.device.store.lock()?;
                if let Some(mut p) = self.device.store.pending_pairing()? {
                    p.failures += 1;
                    let keep = (p.failures < MAX_PAIRING_FAILURES).then_some(&p);
                    self.device.store.set_pending_pairing(keep)?;
                    if keep.is_none() {
                        self.device.emit(Event::PairingEnded {
                            reason: PairingEnd::TooManyAttempts,
                        });
                    }
                }
                bail!("pairing failed: wrong secret")
            }
            Err(e) => Err(e.into()),
        }
    }

    // --- outgoing ---------------------------------------------------------

    async fn pair(self: Arc<Self>, code: &str) -> Result<PeerStatus> {
        let code = PairingCode::decode(code).map_err(recode(ErrorCode::InvalidPairingCode))?;
        if code.fingerprint == self.device.identity.fingerprint {
            return Err(fail(
                ErrorCode::OwnPairingCode,
                "that is this device's own pairing code",
            ));
        }
        if self.device.is_revoked(code.fingerprint) {
            return Err(fail(ErrorCode::PeerRevoked, "that device has been revoked"));
        }
        let candidates = code
            .addresses
            .iter()
            .map(|ip| Candidate {
                host: ip.to_string(),
                port: code.port,
                path: if is_tailnet(*ip) {
                    ConnPath::Tailnet
                } else {
                    ConnPath::Lan
                },
            })
            .collect();
        let committed = AtomicBool::new(false);
        let mut cancel = self.cancel_pair.subscribe();
        let gave_up = cancel.clone();
        let attempt = async {
            let (conn, _, remote) = self
                .connect(candidates, code.fingerprint, tls::ALPN_PAIR)
                .await
                .context(coded(
                    ErrorCode::PeerUnreachable,
                    "could not reach the other device",
                ))?;
            let cert = tls::peer_certificate(&conn)?;
            let peer_id = device_id_of_cert(&cert)?;
            let (mut send, mut recv) = conn.open_bi().await?;
            let commit = || {
                if gave_up.has_changed()? {
                    return Err(cancelled());
                }
                committed.store(true, Ordering::Relaxed);
                Ok(())
            };
            let info = timeout(
                HELLO_TIMEOUT,
                pairing::join(
                    &mut send,
                    &mut recv,
                    &code.secret,
                    self.device.identity.fingerprint,
                    code.fingerprint,
                    self.my_info(),
                    commit,
                ),
            )
            .await
            .context(coded(ErrorCode::PairingTimeout, "pairing timed out"))?
            .map_err(|e| match code_of(&e) {
                ErrorCode::PairingCancelled => e,
                _ => recode(ErrorCode::PairingRejected)(e),
            })?;
            anyhow::Ok((conn, remote, peer_id, info))
        };
        let (conn, remote, peer_id, info) = tokio::select! {
            result = attempt => result?,
            // Dropping the attempt closes whatever it had opened.
            _ = async {
                let _ = cancel.changed().await;
                if committed.load(Ordering::Relaxed) {
                    std::future::pending::<()>().await;
                }
            } => return Err(cancelled()),
        };

        let peer = new_peer(peer_id.clone(), code.fingerprint, &info);
        self.device.trust_peer(peer.clone())?;
        conn.close(CLOSE_NORMAL.into(), b"paired");
        self.device.emit(Event::Paired {
            peer_id,
            name: info.name,
        });
        tracing::debug!("paired via {remote}");
        self.wake.notify_one();
        Ok(PeerStatus {
            id: peer.id,
            name: peer.name,
            online: false,
            path: None,
            addr: None,
            synced: false,
            newer_format: false,
            last_sync: None,
            addresses: peer.addresses,
            manual_addresses: peer.manual_addresses,
            revoked: None,
        })
    }

    /// Try all candidates in parallel, slightly staggered in the order given,
    /// and keep the first that completes a handshake with the pinned
    /// certificate.
    async fn connect(
        &self,
        candidates: Vec<Candidate>,
        fingerprint: Fingerprint,
        alpn: &[u8],
    ) -> Result<(quinn::Connection, ConnPath, SocketAddr)> {
        let config = tls::client_config(&self.device.identity, fingerprint, alpn)?;
        let mut attempts = JoinSet::new();
        for (i, candidate) in candidates.into_iter().enumerate() {
            let endpoint = self.endpoint.clone();
            let config = config.clone();
            attempts.spawn(async move {
                sleep(Duration::from_millis(150) * i as u32).await;
                let target = format!("{}:{}", candidate.host, candidate.port);
                let attempt = async {
                    let addr = tokio::net::lookup_host((candidate.host.as_str(), candidate.port))
                        .await?
                        .next()
                        .ok_or_else(|| anyhow!("name has no address"))?;
                    let conn = endpoint.connect_with(config, addr, SERVER_NAME)?.await?;
                    anyhow::Ok((conn, candidate.path, canonical(addr)))
                };
                match timeout(CONNECT_TIMEOUT, attempt).await {
                    Ok(Ok(ok)) => Ok(ok),
                    Ok(Err(e)) => Err(format!("{target}: {e:#}")),
                    Err(_) => Err(format!("{target}: timed out")),
                }
            });
        }
        let mut failures = Vec::new();
        while let Some(result) = attempts.join_next().await {
            match result? {
                // Dropping the set aborts the other attempts.
                Ok(ok) => return Ok(ok),
                Err(e) => failures.push(e),
            }
        }
        bail!("{}", failures.join("; "))
    }

    async fn dial_loop(
        self: Arc<Self>,
        mut found: mpsc::UnboundedReceiver<(String, Vec<SocketAddr>)>,
    ) {
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        let mut announced: HashMap<String, Vec<SocketAddr>> = HashMap::new();
        let mut mdns_open = true;
        let mut pairing_expiry: Option<u64> = None;
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                _ = self.wake.notified() => {}
                sighting = found.recv(), if mdns_open => match sighting {
                    Some((fp, addrs)) => self.on_sighting(&mut announced, fp, addrs),
                    None => mdns_open = false,
                },
            }
            if let Err(e) = self.device.reload_if_changed() {
                self.error(code_of(&e), format!("reloading tasks: {e:#}"));
            }
            self.device.announce_settings();
            // Used and cancelled are reported where they happen; running
            // out of time happens nowhere.
            let open = self.device.pairing_expiry();
            if open.is_none() && pairing_expiry.is_some_and(|at| crate::now_ms() >= at) {
                self.device.emit(Event::PairingEnded {
                    reason: PairingEnd::Expired,
                });
            }
            pairing_expiry = open;
            self.dial_missing_peers();
        }
    }

    fn on_sighting(
        &self,
        announced: &mut HashMap<String, Vec<SocketAddr>>,
        fingerprint: String,
        addrs: Vec<SocketAddr>,
    ) {
        let Some(peer) = self
            .device
            .peers()
            .into_iter()
            .find(|p| p.fingerprint == fingerprint)
        else {
            // Not paired with us, unless it is one still to be told.
            let waiting = self.device.to_tell();
            if let Some(revoked) = waiting.iter().find(|p| p.fingerprint == fingerprint)
                && let Some(d) = lock(&self.dials).get_mut(&format!("revoked {}", revoked.id))
                && !d.active
            {
                d.next_attempt = Instant::now();
            }
            return;
        };
        if announced.get(&fingerprint) != Some(&addrs) {
            let list: Vec<String> = addrs.iter().map(ToString::to_string).collect();
            self.device.emit(Event::PeerFound {
                peer_id: peer.id.clone(),
                name: peer.name,
                addr: list.join(", "),
                via: "mDNS".into(),
            });
            announced.insert(fingerprint, addrs);
        }
        if let Some(d) = lock(&self.dials).get_mut(&peer.id) {
            d.next_attempt = Instant::now();
        }
    }

    fn dial_missing_peers(self: &Arc<Self>) {
        let peers = self.device.peers();
        let mode = self.device.settings().discovery;

        // Drop connections to peers that were removed.
        for (id, s) in lock(&self.sessions).iter() {
            if !peers.iter().any(|p| &p.id == id) {
                s.conn.close(CLOSE_REMOVED.into(), b"unpaired");
            }
        }

        for peer in peers {
            if lock(&self.sessions).contains_key(&peer.id) {
                continue;
            }
            let candidates = {
                let mut dials = lock(&self.dials);
                let state = dials.entry(peer.id.clone()).or_insert_with(DialState::new);
                let now = Instant::now();
                if state.active || now < state.next_attempt {
                    continue;
                }
                let use_fallback = match mode {
                    DiscoveryMode::Lan => false,
                    DiscoveryMode::Known => true,
                    // LAN candidates come first in the list, so they still
                    // get a head start.
                    DiscoveryMode::Auto => {
                        state.lost || now - state.since >= self.options.fallback_delay
                    }
                };
                let candidates = self.candidates(&peer, use_fallback);
                if candidates.is_empty() {
                    continue;
                }
                state.active = true;
                candidates
            };
            let this = self.clone();
            tokio::spawn(async move { this.dial_peer(peer, candidates).await });
        }
        self.dial_revoked(mode);
    }

    async fn dial_peer(self: Arc<Self>, peer: TrustedPeer, candidates: Vec<Candidate>) {
        let id = peer.id.clone();
        let result = self.clone().try_dial(&peer, candidates).await;
        let mut dials = lock(&self.dials);
        let Some(state) = dials.get_mut(&id) else {
            return;
        };
        state.active = false;
        match result {
            Ok(()) => {
                // The session ran and ended, or the peer already had one.
                let lost = state.lost;
                *state = DialState::after_loss();
                state.lost = lost;
            }
            Err(e) => {
                state.failures += 1;
                // Retry often just after a drop: the other device is probably
                // switching networks.
                let recent = state.lost && state.since.elapsed() < Duration::from_secs(60);
                let limit = if recent { 2 } else { 10 };
                let backoff = (1u64 << state.failures.min(4)).min(limit);
                state.next_attempt = Instant::now() + Duration::from_secs(backoff);
                // Report the first failure of a streak only.
                if state.failures == 1 && !lock(&self.sessions).contains_key(&id) {
                    drop(dials);
                    self.error(
                        ErrorCode::PeerUnreachable,
                        format!("cannot reach {}: {e:#}", peer.name),
                    );
                }
            }
        }
    }

    /// Returns once the session is over.
    async fn try_dial(
        self: Arc<Self>,
        peer: &TrustedPeer,
        candidates: Vec<Candidate>,
    ) -> Result<()> {
        let fingerprint = Fingerprint::from_hex(&peer.fingerprint)?;
        let (conn, path, remote) = self
            .connect(candidates, fingerprint, tls::ALPN_SYNC)
            .await?;
        let (mut send, mut recv) = conn.open_bi().await?;
        Message::Hello(self.my_info()).write(&mut send).await?;
        let hello = match read_hello(&mut recv).await {
            Ok(h) => h,
            // The peer already has a connection with us.
            Err(_) if closed_with(&conn, CLOSE_DUPLICATE) => return Ok(()),
            Err(e) => {
                return Err(match conn.close_reason() {
                    Some(reason) => anyhow!("peer closed the connection: {reason}"),
                    None => e,
                });
            }
        };
        self.run_session(conn, send, recv, peer.id.clone(), hello, path, remote, true)
            .await
    }

    // --- revocation notices -----------------------------------------------

    async fn handle_notice(&self, conn: quinn::Connection) -> Result<()> {
        // A dialer racing several addresses drops all but one connection.
        let Ok(Ok((mut send, mut recv))) = timeout(HELLO_TIMEOUT, conn.accept_bi()).await else {
            return Ok(());
        };
        let notice: Revocation = timeout(HELLO_TIMEOUT, wire::read_notice(&mut recv))
            .await
            .context("no notice arrived")??;
        self.device.accept_revocation_notice(&notice)?;
        wire::write_notice(&mut send, &()).await?;
        let _ = send.finish();
        let _ = timeout(Duration::from_secs(5), conn.closed()).await;
        Ok(())
    }

    /// Hand a revoked device the entry that revokes it, and nothing else. We
    /// call it, so nothing is loosened for who may connect here.
    async fn tell_revoked(&self, peer: &TrustedPeer, candidates: Vec<Candidate>) -> Result<()> {
        let fingerprint = Fingerprint::from_hex(&peer.fingerprint)?;
        let notice = self
            .device
            .revocation_of(fingerprint)
            .ok_or_else(|| anyhow!("no revocation to show"))?;
        let (conn, ..) = self
            .connect(candidates, fingerprint, tls::ALPN_REVOKED)
            .await?;
        let (mut send, mut recv) = conn.open_bi().await?;
        wire::write_notice(&mut send, &notice).await?;
        timeout(HELLO_TIMEOUT, wire::read_notice::<()>(&mut recv))
            .await
            .context("no receipt")??;
        conn.close(CLOSE_NORMAL.into(), b"done");
        self.device.told(&peer.id)
    }

    fn dial_revoked(self: &Arc<Self>, mode: DiscoveryMode) {
        for peer in self.device.to_tell() {
            // Apart from the dialing of peers, which this one no longer is.
            let key = format!("revoked {}", peer.id);
            let candidates = {
                let mut dials = lock(&self.dials);
                let state = dials.entry(key.clone()).or_insert_with(DialState::new);
                if state.active || Instant::now() < state.next_attempt {
                    continue;
                }
                let candidates = self.candidates(&peer, mode != DiscoveryMode::Lan);
                if candidates.is_empty() {
                    continue;
                }
                state.active = true;
                candidates
            };
            let this = self.clone();
            tokio::spawn(async move {
                let result = this.tell_revoked(&peer, candidates).await;
                let mut dials = lock(&this.dials);
                match result {
                    Ok(()) => {
                        dials.remove(&key);
                    }
                    Err(e) => {
                        tracing::debug!("cannot tell {} yet: {e:#}", peer.name);
                        if let Some(state) = dials.get_mut(&key) {
                            state.active = false;
                            state.failures += 1;
                            let backoff = (1u64 << state.failures.min(6)).min(60);
                            state.next_attempt = Instant::now() + Duration::from_secs(backoff);
                        }
                    }
                }
            });
        }
    }

    /// Where `peer` might be, without repeats.
    fn candidates(&self, peer: &TrustedPeer, use_fallback: bool) -> Vec<Candidate> {
        let mut candidates: Vec<Candidate> = Vec::new();
        for locator in &self.locators {
            if locator.is_fallback() && !use_fallback {
                continue;
            }
            for c in locator.locate(peer) {
                if !candidates
                    .iter()
                    .any(|o| o.host == c.host && o.port == c.port)
                {
                    candidates.push(c);
                }
            }
        }
        candidates
    }

    // --- the WebUntis login -----------------------------------------------

    async fn handle_untis(&self, conn: quinn::Connection, peer: TrustedPeer) -> Result<()> {
        // A dialer racing several addresses drops all but one connection.
        let Ok(Ok((mut send, mut recv))) = timeout(HELLO_TIMEOUT, conn.accept_bi()).await else {
            return Ok(());
        };
        let login: Login = timeout(HELLO_TIMEOUT, wire::read_untis(&mut recv))
            .await
            .context("no login arrived")??;
        let offer = match self.device.untis_on() {
            true => Some(self.device.untis_put_offer(&peer.name, login)),
            false => None,
        };
        let reply = match offer {
            None => Reply::Declined,
            Some(None) => Reply::Busy,
            Some(Some((id, answer))) => {
                self.device.emit(Event::UntisOffered {
                    peer_id: peer.id,
                    name: peer.name,
                });
                tokio::select! {
                    answer = timeout(UNTIS_ANSWER_TIMEOUT, answer) => match answer {
                        Ok(Ok(reply)) => reply,
                        _ => {
                            self.device.untis_drop_offer(id);
                            return Ok(());
                        }
                    },
                    _ = conn.closed() => {
                        self.device.untis_drop_offer(id);
                        return Ok(());
                    }
                }
            }
        };
        wire::write_untis(&mut send, &reply).await?;
        let _ = send.finish();
        let _ = timeout(Duration::from_secs(5), conn.closed()).await;
        Ok(())
    }

    async fn send_untis(&self, peer_id: &str) -> Result<()> {
        let peer = self
            .device
            .peer(peer_id)
            .ok_or_else(|| fail(ErrorCode::UnknownPeer, "not a paired device"))?;
        let login = self.device.untis_login_to_send()?;
        let unreachable = || {
            fail(
                ErrorCode::PeerUnreachable,
                format!("{} is not connected", peer.name),
            )
        };
        let (path, remote) = lock(&self.sessions)
            .get(peer_id)
            .map(|s| (s.path, s.remote))
            .ok_or_else(unreachable)?;
        let fingerprint = Fingerprint::from_hex(&peer.fingerprint)?;
        let to = Candidate {
            host: remote.ip().to_string(),
            port: remote.port(),
            path,
        };
        let conn = match self.connect(vec![to], fingerprint, tls::ALPN_UNTIS).await {
            Ok((conn, ..)) => conn,
            // TLS alert 120, "no application protocol".
            Err(e) if format!("{e:#}").contains("error 120") => {
                return Err(fail(
                    ErrorCode::UntisPeerOutdated,
                    format!("{} needs an update", peer.name),
                ));
            }
            Err(e) => {
                tracing::debug!("cannot reach {}: {e:#}", peer.name);
                return Err(unreachable());
            }
        };
        let no_answer = || {
            fail(
                ErrorCode::UntisNoAnswer,
                format!("{} did not answer", peer.name),
            )
        };
        let (mut send, mut recv) = conn.open_bi().await?;
        wire::write_untis(&mut send, &login).await?;
        let reply: Reply = timeout(
            UNTIS_ANSWER_TIMEOUT + HELLO_TIMEOUT,
            wire::read_untis(&mut recv),
        )
        .await
        .map_err(|_| no_answer())?
        .map_err(|_| no_answer())?;
        conn.close(CLOSE_NORMAL.into(), b"done");
        match reply {
            Reply::Taken => Ok(()),
            Reply::Declined => Err(fail(
                ErrorCode::UntisDeclined,
                format!("{} declined", peer.name),
            )),
            Reply::Failed => Err(fail(
                ErrorCode::UntisPeerFailed,
                format!("{} could not log in", peer.name),
            )),
            Reply::Busy => Err(no_answer()),
        }
    }

    // --- session ----------------------------------------------------------

    /// Keep exactly one connection per peer. When both sides dialed at once,
    /// both keep the one started by the device with the smaller ID.
    fn register(&self, peer_id: &str, new: Session) -> bool {
        let mut sessions = lock(&self.sessions);
        if let Some(old) = sessions.get(peer_id) {
            let preferred_is_ours = self.device.id() < peer_id;
            let both_alive = old.conn.close_reason().is_none();
            if both_alive
                && old.initiated_by_us != new.initiated_by_us
                && new.initiated_by_us != preferred_is_ours
            {
                return false;
            }
            old.conn.close(CLOSE_DUPLICATE.into(), b"duplicate");
        }
        sessions.insert(peer_id.to_string(), new);
        true
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_session(
        self: Arc<Self>,
        conn: quinn::Connection,
        mut send: quinn::SendStream,
        recv: quinn::RecvStream,
        peer_id: String,
        hello: DeviceInfo,
        path: ConnPath,
        remote: SocketAddr,
        initiated_by_us: bool,
    ) -> Result<()> {
        let serial = self.serial.fetch_add(1, Ordering::Relaxed);
        let session = Session {
            serial,
            conn: conn.clone(),
            path,
            remote,
            initiated_by_us,
            synced: false,
            newer_format: hello.schema_version > self.options.schema_version,
        };
        let newer_format = session.newer_format;
        if !self.register(&peer_id, session) {
            conn.close(CLOSE_DUPLICATE.into(), b"duplicate");
            return Ok(());
        }

        let name = hello.name.clone();
        let result = async {
            if !initiated_by_us {
                Message::Hello(self.my_info()).write(&mut send).await?;
            }
            // Remember where the peer says it can be reached.
            self.announce_rename(&peer_id, &hello.name);
            self.device.update_peer(&peer_id, |p| {
                p.name = hello.name.clone();
                p.update_addresses(&hello.addresses, hello.port);
                p.last_path = Some(path);
                p.last_addr = Some(remote.to_string());
            })?;
            self.device.emit(Event::Connected {
                peer_id: peer_id.clone(),
                name: name.clone(),
                path,
                addr: remote.to_string(),
            });
            self.device.emit(Event::PeersChanged);
            if newer_format {
                self.error(
                    ErrorCode::NewerData,
                    format!(
                        "not syncing with {name}: it uses data format {}, this app \
                     understands {}. Update this app.",
                        hello.schema_version, self.options.schema_version
                    ),
                );
                // Stay connected, so the peer shows as online with the reason.
                return hold(recv).await;
            }
            self.sync(&conn, send, recv, &peer_id, &name, serial).await
        }
        .await;

        // A newer connection may have replaced this one.
        let was_current = {
            let mut sessions = lock(&self.sessions);
            let current = sessions.get(&peer_id).is_some_and(|s| s.serial == serial);
            if current {
                sessions.remove(&peer_id);
                lock(&self.dials).insert(peer_id.clone(), DialState::after_loss());
            }
            current
        };
        if was_current {
            let reason = match (conn.close_reason(), &result) {
                (Some(r), _) => r.to_string(),
                (None, Err(e)) => format!("{e:#}"),
                (None, Ok(())) => "closed".into(),
            };
            conn.close(CLOSE_NORMAL.into(), b"session ended");
            self.device.emit(Event::Disconnected {
                peer_id,
                name,
                reason,
            });
            self.device.emit(Event::PeersChanged);
        }
        Ok(())
    }

    /// Call before storing a name a peer reports.
    fn announce_rename(&self, peer_id: &str, name: &str) {
        if let Some(old) = self.device.peer(peer_id).filter(|p| p.name != name) {
            self.device.emit(Event::PeerRenamed {
                peer_id: peer_id.into(),
                name: name.into(),
                old_name: old.name,
            });
        }
    }

    /// Store what a connected peer says about itself.
    fn update_peer_info(&self, peer_id: &str, info: &DeviceInfo) -> Result<()> {
        let Some(old) = self.device.peer(peer_id) else {
            return Ok(());
        };
        let mut new = old.clone();
        new.name = info.name.clone();
        new.update_addresses(&info.addresses, info.port);
        self.announce_rename(peer_id, &new.name);
        if new.name != old.name || new.addresses != old.addresses {
            self.device.update_peer(peer_id, |p| {
                p.name = new.name;
                p.port = new.port;
                p.addresses = new.addresses;
            })?;
            self.device.emit(Event::PeersChanged);
        }
        Ok(())
    }

    /// Run Automerge's sync protocol until the connection ends. The same loop
    /// covers the initial catch-up and pushing later changes live.
    async fn sync(
        &self,
        conn: &quinn::Connection,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
        peer_id: &str,
        name: &str,
        serial: u64,
    ) -> Result<()> {
        // Reading is not cancel safe, so it gets its own task.
        let (tx, mut incoming) = mpsc::channel(16);
        let mut reader = JoinSet::new();
        reader.spawn(async move {
            loop {
                let message = Message::read(&mut recv).await;
                let failed = message.is_err();
                if tx.send(message).await.is_err() || failed {
                    break;
                }
            }
        });

        // Addresses change while connected, e.g. when Tailscale is switched
        // on, and the peer needs them for after this connection is gone. The
        // first tick is immediate.
        let mut info_check = tokio::time::interval(INFO_CHECK_INTERVAL);
        let mut sent_info = None;

        let mut state = sync::State::new();
        let mut changes = self.device.watch_changes();
        let mut synced = false;
        let started = || {
            self.device.emit(Event::SyncStarted {
                peer_id: peer_id.into(),
                name: name.into(),
            })
        };
        started();

        loop {
            changes.borrow_and_update();
            // Checked before anything is sent: a change that revokes or
            // unpairs this peer must not reach it.
            if self.device.peer(peer_id).is_none() {
                conn.close(CLOSE_REMOVED.into(), b"unpaired");
                return Ok(());
            }
            while let Some(m) = self
                .device
                .with_doc_for_sync(|d| Ok((false, d.generate_sync_message(&mut state))))?
            {
                Message::Sync(m).write(&mut send).await?;
            }

            let now_synced = self.device.with_doc_for_sync(|d| {
                let theirs = state.their_heads.clone().map(|mut h| {
                    h.sort();
                    h
                });
                Ok((false, theirs == Some(d.heads())))
            })?;
            if now_synced != synced {
                synced = now_synced;
                if let Some(s) = lock(&self.sessions).get_mut(peer_id)
                    && s.serial == serial
                {
                    s.synced = synced;
                }
                if synced {
                    self.device
                        .update_peer(peer_id, |p| p.last_sync = Some(crate::now_ms()))?;
                    self.device.emit(Event::SyncFinished {
                        peer_id: peer_id.into(),
                        name: name.into(),
                    });
                } else {
                    started();
                }
            }

            tokio::select! {
                message = incoming.recv() => match message {
                    Some(Ok(Message::Sync(bytes))) if self.device.peer(peer_id).is_some() => {
                        self.device.with_doc_for_sync(|d| {
                            Ok((d.receive_sync_message(&mut state, &bytes)?, ()))
                        })?;
                    }
                    // Ignore it; the top of the loop closes the connection.
                    Some(Ok(Message::Sync(_))) => {}
                    Some(Ok(Message::Hello(info))) => self.update_peer_info(peer_id, &info)?,
                    Some(Err(e)) => return Err(e),
                    None => return Ok(()),
                },
                changed = changes.changed() => changed?,
                _ = info_check.tick() => {
                    let info = self.my_info();
                    if sent_info.as_ref() != Some(&info) {
                        Message::Hello(info.clone()).write(&mut send).await?;
                        sent_info = Some(info);
                    }
                }
                _ = conn.closed() => return Ok(()),
            }
        }
    }
}

fn cancelled() -> anyhow::Error {
    fail(ErrorCode::PairingCancelled, "pairing was cancelled")
}

/// Read and discard until the connection ends.
async fn hold(mut recv: quinn::RecvStream) -> Result<()> {
    loop {
        Message::read(&mut recv).await?;
    }
}

async fn read_hello(recv: &mut quinn::RecvStream) -> Result<DeviceInfo> {
    match timeout(HELLO_TIMEOUT, Message::read(recv))
        .await
        .context("no hello from peer")??
    {
        Message::Hello(info) => Ok(info),
        Message::Sync(_) => bail!("peer skipped hello"),
    }
}

/// Did the other side drop the attempt on purpose, as opposed to a TLS or
/// network failure?
fn abandoned(error: &quinn::ConnectionError) -> bool {
    matches!(
        error,
        quinn::ConnectionError::ConnectionClosed(c)
            if c.error_code == quinn::TransportErrorCode::APPLICATION_ERROR
    )
}

fn closed_with(conn: &quinn::Connection, code: u32) -> bool {
    matches!(
        conn.close_reason(),
        Some(quinn::ConnectionError::ApplicationClosed(c)) if c.error_code == code.into()
    )
}

/// Show IPv4-mapped IPv6 addresses as IPv4.
fn canonical(addr: SocketAddr) -> SocketAddr {
    SocketAddr::new(addr.ip().to_canonical(), addr.port())
}

/// How an incoming connection reached us, judged by where it came from.
fn incoming_path(remote: SocketAddr, peer: &TrustedPeer) -> ConnPath {
    if is_tailnet(remote.ip()) {
        return ConnPath::Tailnet;
    }
    let manual = peer.manual_addresses.iter().any(|a| {
        parse_host_port(a, peer.port).is_ok_and(|(host, _)| host == remote.ip().to_string())
    });
    if manual {
        ConnPath::Manual
    } else {
        ConnPath::Lan
    }
}

fn new_peer(id: String, fingerprint: Fingerprint, info: &DeviceInfo) -> TrustedPeer {
    let mut peer = TrustedPeer {
        id,
        name: info.name.clone(),
        fingerprint: fingerprint.to_hex(),
        port: info.port,
        addresses: Vec::new(),
        manual_addresses: Vec::new(),
        last_sync: None,
        last_path: None,
        last_addr: None,
    };
    peer.update_addresses(&info.addresses, info.port);
    peer
}
