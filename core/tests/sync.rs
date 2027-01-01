//! Two or three full nodes in one process, talking over this machine's network
//! with separate data directories and ports.

use std::{
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::Arc,
    time::{Duration, Instant},
};

use schoolsync_core::{
    ConnPath, Device, DiscoveryMode, ErrorCode, Event, NewEvent, NewTask, Node, NodeOptions,
    PairingEnd, When, code_of, identity::Fingerprint, pairing::PairingCode, tls,
};
use tempfile::TempDir;

fn task(title: &str) -> NewTask<'_> {
    NewTask {
        title,
        ..NewTask::default()
    }
}

fn free_port() -> u16 {
    UdpSocket::bind("[::]:0")
        .or_else(|_| UdpSocket::bind("0.0.0.0:0"))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// A node that was just shut down can hold its port a moment longer, so a
/// restart on the same port may have to wait.
async fn start_node(device: &Arc<Device>, options: NodeOptions) -> Node {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match Node::start(device.clone(), options.clone()).await {
            Ok(node) => return node,
            Err(e) if Instant::now() > deadline => panic!("cannot start a node: {e:#}"),
            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
}

struct TestDevice {
    dir: TempDir,
    device: Arc<Device>,
}

impl TestDevice {
    fn new(name: &str, mode: DiscoveryMode) -> Self {
        let dir = TempDir::new().unwrap();
        let device = Arc::new(Device::open(dir.path(), name).unwrap());
        let port = free_port();
        device
            .update_settings(|s| {
                s.port = port;
                s.discovery = mode;
            })
            .unwrap();
        Self { dir, device }
    }

    async fn start(&self, mdns: bool) -> Node {
        self.start_with_delay(mdns, Duration::from_secs(1)).await
    }

    async fn start_with_delay(&self, mdns: bool, fallback_delay: Duration) -> Node {
        start_node(
            &self.device,
            NodeOptions {
                mdns,
                tailscale_cli: None,
                include_loopback: true,
                fallback_delay,
                ..NodeOptions::default()
            },
        )
        .await
    }

    fn titles(&self) -> Vec<String> {
        let mut t: Vec<String> = self.device.tasks().into_iter().map(|t| t.title).collect();
        t.sort();
        t
    }

    fn loopback(&self) -> String {
        format!("127.0.0.1:{}", self.device.settings().port)
    }
}

async fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn online(node: &Node) -> bool {
    node.peers().iter().any(|p| p.online)
}

async fn pair(a: &Node, b: &Node) {
    let code = a.pairing_code().unwrap();
    b.pair(&code).await.unwrap();
    // A stores B before B hears that pairing succeeded.
    assert_eq!(a.device().peers().len(), 1);
    assert_eq!(b.device().peers().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn lan_discovery_pairs_and_syncs_live() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    a.device.add_task(task("made before pairing on a")).unwrap();
    b.device.add_task(task("made before pairing on b")).unwrap();
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    let mut events = b.device.subscribe();

    pair(&node_a, &node_b).await;
    wait_until("initial sync", || {
        a.titles().len() == 2 && b.titles().len() == 2
    })
    .await;
    assert_eq!(a.titles(), b.titles());

    // Changes made while connected are pushed.
    let task = a
        .device
        .add_task(NewTask {
            color: None,
            preset: None,
            description: None,
            title: "added live",
            due: Some(When::parse("2027-03-01", Some("Europe/Berlin")).unwrap()),
            rrule: None,
        })
        .unwrap();
    wait_until("live add", || b.titles().len() == 3).await;
    b.device.set_task_done(&task.id, true).unwrap();
    wait_until("live toggle", || {
        a.device.tasks().iter().any(|t| t.id == task.id && t.done)
    })
    .await;
    a.device.delete_task(&task.id).unwrap();
    wait_until("live delete", || b.titles().len() == 2).await;
    a.device
        .add_event(NewEvent {
            color: None,
            preset: None,
            description: None,
            title: "exam",
            start: When::parse("2027-02-01T08:00", Some("Europe/Berlin")).unwrap(),
            end: None,
            rrule: None,
        })
        .unwrap();
    wait_until("live event", || b.device.events() == a.device.events()).await;

    wait_until("synced status", || {
        node_b.peers()[0].synced && node_b.peers()[0].last_sync.is_some()
    })
    .await;
    assert_eq!(node_b.peers()[0].path, Some(ConnPath::Lan));

    // An event can follow the state it tells of a moment later.
    let mut seen = Vec::new();
    wait_until("the events", || {
        seen.extend(drain(&mut events));
        let had = |wanted: fn(&Event) -> bool| seen.iter().any(wanted);
        had(|e| matches!(e, Event::PeerFound { .. }))
            && had(|e| matches!(e, Event::Connected { .. }))
            && had(|e| matches!(e, Event::SyncStarted { .. }))
            && had(|e| matches!(e, Event::SyncFinished { .. }))
    })
    .await;

    node_a.shutdown().await;
    wait_until("offline status", || !online(&node_b)).await;
    node_b.shutdown().await;
}

/// mDNS is disabled to simulate a network that blocks it.
#[tokio::test(flavor = "multi_thread")]
async fn known_address_works_without_mdns() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = a.start(false).await;
    let node_b = b.start(false).await;
    pair(&node_a, &node_b).await;
    b.device
        .add_manual_address(a.device.id(), &a.loopback())
        .unwrap();
    a.device.add_task(task("over a known address")).unwrap();

    // LAN-only mode must not dial known addresses.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!online(&node_a) && !online(&node_b));

    b.device.set_discovery_mode(DiscoveryMode::Known).unwrap();
    node_b.refresh();
    wait_until("sync via manual address", || b.titles().len() == 1).await;
    let peer = &node_b.peers()[0];
    assert_eq!(peer.path, Some(ConnPath::Manual));
    assert_eq!(peer.addr.as_deref(), Some(a.loopback().as_str()));

    node_a.shutdown().await;
    node_b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn auto_mode_falls_back_after_delay() {
    let a = TestDevice::new("alpha", DiscoveryMode::Auto);
    let b = TestDevice::new("beta", DiscoveryMode::Auto);
    let node_a = a.start(false).await;
    let node_b = b.start(false).await;
    pair(&node_a, &node_b).await;

    b.device
        .add_manual_address(a.device.id(), &a.loopback())
        .unwrap();
    wait_until("fallback connection", || online(&node_a) && online(&node_b)).await;
    assert_eq!(node_b.peers()[0].path, Some(ConnPath::Manual));

    node_a.shutdown().await;
    node_b.shutdown().await;
}

/// The fallback delay is for startup. A dropped connection must not wait for it.
#[tokio::test(flavor = "multi_thread")]
async fn auto_mode_redials_known_addresses_at_once_after_a_drop() {
    let delay = Duration::from_secs(120);
    let a = TestDevice::new("alpha", DiscoveryMode::Auto);
    let b = TestDevice::new("beta", DiscoveryMode::Known);
    let node_a = a.start_with_delay(false, delay).await;
    let node_b = b.start_with_delay(false, delay).await;
    pair(&node_a, &node_b).await;
    b.device
        .add_manual_address(a.device.id(), &a.loopback())
        .unwrap();
    wait_until("first connection", || online(&node_b)).await;
    b.device.set_discovery_mode(DiscoveryMode::Auto).unwrap();

    node_a.shutdown().await;
    wait_until("drop noticed", || !online(&node_b)).await;
    let node_a = a.start_with_delay(false, delay).await;
    wait_until("reconnect without the delay", || online(&node_b)).await;

    node_a.shutdown().await;
    node_b.shutdown().await;
}

/// What a peer says about itself is resent when it changes. A name change
/// stands in for an address change, which a test cannot cause.
#[tokio::test(flavor = "multi_thread")]
async fn changes_reach_a_connected_peer() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    pair(&node_a, &node_b).await;
    wait_until("connection", || online(&node_a) && online(&node_b)).await;

    a.device
        .update_settings(|s| s.name = "renamed".into())
        .unwrap();
    wait_until("new name", || node_b.peers()[0].name == "renamed").await;
    assert!(online(&node_b));

    node_a.shutdown().await;
    node_b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newer_peer_is_not_synced() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    a.device.add_task(task("from the future")).unwrap();
    let node_a = Node::start(
        a.device.clone(),
        NodeOptions {
            tailscale_cli: None,
            include_loopback: true,
            schema_version: schoolsync_core::doc::SCHEMA_VERSION + 1,
            ..NodeOptions::default()
        },
    )
    .await
    .unwrap();
    let node_b = b.start(true).await;
    let mut events = b.device.subscribe();
    pair(&node_a, &node_b).await;

    wait_until("warning", || {
        node_b.peers().iter().any(|p| p.online && p.newer_format)
    })
    .await;
    wait_until("the error", || {
        drain(&mut events)
            .iter()
            .any(|e| matches!(e, Event::Error { message, .. } if message.contains("data format")))
    })
    .await;
    // Time for data to arrive, if it wrongly did.
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        b.titles().is_empty(),
        "must not take data from a newer peer"
    );

    node_a.shutdown().await;
    node_b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_device_is_rejected() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    pair(&node_a, &node_b).await;
    wait_until("connection", || online(&node_a) && online(&node_b)).await;

    let mut events = a.device.subscribe();
    a.device.revoke_peer(b.device.id()).unwrap();
    let listed = a.device.revoked_devices();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, b.device.id());
    assert_eq!(listed[0].revoked_by.as_deref(), Some(a.device.id()));
    assert!(listed[0].name.is_some() && !listed[0].this_device);
    let announced = std::iter::from_fn(|| events.try_recv().ok()).any(|e| {
        matches!(e, Event::Revoked { peer_id, this_device: false, .. } if peer_id == b.device.id())
    });
    assert!(announced);
    a.device.add_task(task("after revocation")).unwrap();

    assert!(a.device.peers().is_empty());
    wait_until("disconnect", || !online(&node_b)).await;
    let a_addr: SocketAddr = a.loopback().parse().unwrap();
    let error = raw_connect(&b.device, &a.device, a_addr).await.unwrap_err();
    assert!(
        matches!(&error, quinn::ConnectionError::ConnectionClosed(_)),
        "expected a TLS alert, got {error:?}"
    );
    // A new pairing code does not let it back in.
    let code = node_a.pairing_code().unwrap();
    assert!(node_b.pair(&code).await.is_err());
    assert!(a.device.peers().is_empty());
    wait_until("the revoked one is told", || b.device.this_device_revoked()).await;
    assert_eq!(
        b.device.revoked_devices()[0].revoked_by.as_deref(),
        Some(a.device.id())
    );
    assert!(b.titles().is_empty(), "nothing may reach a revoked device");

    // Still refused after a restart.
    node_a.shutdown().await;
    let reopened = Device::open(a.dir.path(), "unused").unwrap();
    assert!(reopened.is_revoked(b.device.identity.fingerprint));
    node_b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_was_away_is_told_of_its_revocation_later() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    pair(&node_a, &node_b).await;
    wait_until("connection", || online(&node_a) && online(&node_b)).await;
    node_b.shutdown().await;

    a.device.revoke_peer(b.device.id()).unwrap();
    a.device.add_task(task("after revocation")).unwrap();
    // It survives a restart of the one that has to tell.
    node_a.shutdown().await;
    let node_a = a.start(true).await;

    let mut events = b.device.subscribe();
    let node_b = b.start(true).await;
    // The device counts as revoked a moment before it announces it, so wait for
    // the announcement itself.
    wait_until("told", || {
        std::iter::from_fn(|| events.try_recv().ok()).any(|e| {
            matches!(
                e,
                Event::Revoked {
                    this_device: true,
                    ..
                }
            )
        })
    })
    .await;
    assert!(b.device.this_device_revoked());
    assert!(b.titles().is_empty(), "nothing but the notice");
    let waiting = a.dir.path().join("to-tell.json");
    wait_until("crossed off", || {
        std::fs::read_to_string(&waiting).is_ok_and(|t| t.trim() == "[]")
    })
    .await;
    node_a.shutdown().await;
    node_b.shutdown().await;
}

/// A revokes T. C is never connected to A and only hears of it through B.
#[tokio::test(flavor = "multi_thread")]
async fn revocation_travels_through_a_third_device() {
    let [a, b, c, t] =
        ["alpha", "beta", "gamma", "target"].map(|name| TestDevice::new(name, DiscoveryMode::Lan));
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    let node_c = c.start(true).await;
    let node_t = t.start(true).await;
    for (shows, joins) in [
        (&node_a, &node_b),
        (&node_b, &node_c),
        (&node_a, &node_t),
        (&node_c, &node_t),
    ] {
        joins.pair(&shows.pairing_code().unwrap()).await.unwrap();
    }
    wait_until("C connected to T", || {
        node_c
            .peers()
            .iter()
            .any(|p| p.id == t.device.id() && p.online)
    })
    .await;
    assert!(
        c.device.peer(a.device.id()).is_none(),
        "A and C are not paired"
    );

    a.device.revoke_peer(t.device.id()).unwrap();

    wait_until("C drops T", || c.device.peer(t.device.id()).is_none()).await;
    // B passes the entry on, possibly before it has acted on it itself.
    wait_until("B has revoked T", || {
        b.device.is_revoked(t.device.identity.fingerprint)
    })
    .await;
    // B hears of it with enough to show, and lists it as a revoked peer.
    let listed = b.device.revoked_devices();
    assert_eq!(listed[0].id, t.device.id());
    assert_eq!(listed[0].revoked_by.as_deref(), Some(a.device.id()));
    let c_addr: SocketAddr = c.loopback().parse().unwrap();
    assert!(raw_connect(&t.device, &c.device, c_addr).await.is_err());
    // The others are unaffected.
    assert!(c.device.peer(b.device.id()).is_some());

    for node in [node_a, node_b, node_c, node_t] {
        node.shutdown().await;
    }
}

/// A and C are not paired, so everything between them goes through B.
#[tokio::test(flavor = "multi_thread")]
async fn changes_pass_through_a_middle_device() {
    let [a, b, c] =
        ["alpha", "beta", "gamma"].map(|name| TestDevice::new(name, DiscoveryMode::Lan));
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    let node_c = c.start(true).await;
    node_b.pair(&node_a.pairing_code().unwrap()).await.unwrap();
    node_c.pair(&node_b.pairing_code().unwrap()).await.unwrap();
    assert!(a.device.peer(c.device.id()).is_none());
    assert!(c.device.peer(a.device.id()).is_none());

    // Live, in both directions.
    let from_a = a.device.add_task(task("from a")).unwrap();
    wait_until("a to c", || c.titles() == ["from a"]).await;
    c.device.set_task_done(&from_a.id, true).unwrap();
    wait_until("c to a", || a.device.tasks()[0].done).await;
    c.device.delete_task(&from_a.id).unwrap();
    wait_until("delete reaches a", || a.titles().is_empty()).await;

    // Store and forward: A and C are never running at the same time.
    node_c.shutdown().await;
    a.device.add_task(task("while c was away")).unwrap();
    wait_until("b has it", || b.titles() == ["while c was away"]).await;
    node_a.shutdown().await;
    let node_c = c.start(true).await;
    wait_until("c gets it from b", || c.titles() == ["while c was away"]).await;

    // Neither end ever learned about the other.
    assert_eq!(a.device.peers().len(), 1);
    assert_eq!(c.device.peers().len(), 1);
    node_b.shutdown().await;
    node_c.shutdown().await;
}

/// Nothing is left to dial except what a stand-in `tailscale status` reports.
/// Its node has an unrelated name, as a phone would.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn tailscale_status_alone_finds_a_peer() {
    let a = TestDevice::new("Android device", DiscoveryMode::Known);
    let b = TestDevice::new("beta", DiscoveryMode::Known);
    let node_a = a.start(false).await;
    let node_b = b.start(false).await;
    pair(&node_a, &node_b).await;
    node_b.shutdown().await;

    b.device.clear_addresses(a.device.id()).unwrap();
    assert!(b.device.peers()[0].addresses.is_empty());
    assert!(b.device.peers()[0].manual_addresses.is_empty());
    a.device
        .add_task(task("found by tailscale status"))
        .unwrap();

    let script = b.dir.path().join("fake-tailscale.sh");
    std::fs::write(
        &script,
        r#"echo '{"Peer":{"k":{"HostName":"phone","TailscaleIPs":["127.0.0.1"],"Online":true}}}'"#,
    )
    .unwrap();
    let command = vec!["sh".to_string(), script.display().to_string()];
    let node_b = start_node(
        &b.device,
        NodeOptions {
            mdns: false,
            tailscale_cli: Some(command),
            include_loopback: true,
            ..NodeOptions::default()
        },
    )
    .await;

    assert_eq!(
        node_b.probe_tailscale(a.device.id()).await.unwrap(),
        a.loopback()
    );
    wait_until("sync", || b.titles() == ["found by tailscale status"]).await;
    assert_eq!(node_b.peers()[0].path, Some(ConnPath::Tailnet));

    node_a.shutdown().await;
    node_b.shutdown().await;
}

/// Both sides edit while apart, restart from disk, and reconnect.
#[tokio::test(flavor = "multi_thread")]
async fn offline_edits_merge_on_reconnect() {
    let a = TestDevice::new("alpha", DiscoveryMode::Known);
    let b = TestDevice::new("beta", DiscoveryMode::Known);
    let node_a = a.start(false).await;
    let node_b = b.start(false).await;
    pair(&node_a, &node_b).await;
    b.device
        .add_manual_address(a.device.id(), &a.loopback())
        .unwrap();
    let shared = a.device.add_task(task("shared")).unwrap();
    let doomed = a.device.add_task(task("doomed")).unwrap();
    wait_until("first sync", || b.titles().len() == 2).await;
    node_a.shutdown().await;
    node_b.shutdown().await;

    a.device.set_task_done(&shared.id, true).unwrap();
    a.device.add_task(task("offline on a")).unwrap();
    b.device
        .update_task(
            &shared.id,
            &schoolsync_core::Change {
                title: Some("shared, renamed"),
                ..Default::default()
            },
        )
        .unwrap();
    b.device.delete_task(&doomed.id).unwrap();
    b.device.add_task(task("offline on b")).unwrap();

    // Reopen from disk, as after an app restart.
    let reopen = |d: &TestDevice| TestDevice {
        device: Arc::new(Device::open(d.dir.path(), "unused").unwrap()),
        dir: TempDir::new().unwrap(),
    };
    let (a2, b2) = (reopen(&a), reopen(&b));
    let node_a = a2.start(false).await;
    let node_b = b2.start(false).await;
    wait_until("merge", || {
        a2.titles().len() == 3 && a2.device.tasks() == b2.device.tasks()
    })
    .await;
    assert_eq!(
        a2.titles(),
        ["offline on a", "offline on b", "shared, renamed"]
    );
    let merged = a2.device.tasks();
    assert!(merged.iter().find(|t| t.id == shared.id).unwrap().done);

    node_a.shutdown().await;
    node_b.shutdown().await;
}

/// A second process writing to the same data directory (like `add-task` while
/// the daemon runs) gets picked up and synced.
#[tokio::test(flavor = "multi_thread")]
async fn external_writes_are_synced() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    pair(&node_a, &node_b).await;
    wait_until("connection", || online(&node_a) && online(&node_b)).await;

    let other_process = Device::open(a.dir.path(), "unused").unwrap();
    other_process
        .add_task(task("from another process"))
        .unwrap();

    wait_until("sync", || b.titles() == ["from another process"]).await;
    node_a.shutdown().await;
    node_b.shutdown().await;
}

/// Dial `target` with `from`'s certificate, expecting `expect` on the other
/// end, and report whether the server lets the connection live.
async fn raw_connect(
    from: &Device,
    expect: &Device,
    target: SocketAddr,
) -> Result<(), quinn::ConnectionError> {
    let endpoint = quinn::Endpoint::client((Ipv4Addr::UNSPECIFIED, 0).into()).unwrap();
    let config =
        tls::client_config(&from.identity, expect.identity.fingerprint, tls::ALPN_SYNC).unwrap();
    let conn = endpoint
        .connect_with(config, target, "schoolsync.local")
        .unwrap()
        .await?;
    // The client finishes its handshake before the server has judged the
    // client certificate, so wait to be thrown out.
    match tokio::time::timeout(Duration::from_secs(5), conn.closed()).await {
        Ok(error) => Err(error),
        Err(_) => Ok(()),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn tls_rejects_unpaired_and_impostor() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let stranger = TestDevice::new("stranger", DiscoveryMode::Lan);
    let node_a = a.start(false).await;
    let node_b = b.start(false).await;
    pair(&node_a, &node_b).await;
    let a_addr: SocketAddr = a.loopback().parse().unwrap();

    // The paired device is accepted.
    raw_connect(&b.device, &a.device, a_addr).await.unwrap();

    // An unpaired certificate fails the TLS handshake.
    let error = raw_connect(&stranger.device, &a.device, a_addr)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, quinn::ConnectionError::ConnectionClosed(_)),
        "expected a TLS alert, got {error:?}"
    );

    // And a client refuses a server that is not who it expects.
    let error = raw_connect(&b.device, &stranger.device, a_addr)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, quinn::ConnectionError::TransportError(_)),
        "expected a certificate error, got {error:?}"
    );

    // Unpairing takes effect immediately.
    a.device.remove_peer(b.device.id()).unwrap();
    assert!(raw_connect(&b.device, &a.device, a_addr).await.is_err());

    node_a.shutdown().await;
    node_b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn pairing_code_works_only_once() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let c = TestDevice::new("gamma", DiscoveryMode::Lan);
    let node_a = a.start(false).await;
    let node_b = b.start(false).await;
    let node_c = c.start(false).await;

    let code = node_a.pairing_code().unwrap();
    node_b.pair(&code).await.unwrap();
    assert!(node_c.pair(&code).await.is_err());
    assert!(c.device.peers().is_empty());
    assert_eq!(a.device.peers().len(), 1);

    node_a.shutdown().await;
    node_b.shutdown().await;
    node_c.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_secret_over_network_is_rejected_and_limited() {
    use schoolsync_core::pairing::PairingCode;

    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = a.start(false).await;
    let node_b = b.start(false).await;

    let code = PairingCode::decode(&node_a.pairing_code().unwrap()).unwrap();
    let mut wrong = code.clone();
    wrong.secret[0] ^= 1;
    for _ in 0..5 {
        assert!(node_b.pair(&wrong.encode()).await.is_err());
        // Give A a moment to record the failure.
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(a.device.peers().is_empty());
    // After five bad guesses even the right code is dead.
    wait_until("the window closes", || !a.device.pairing_window_open()).await;
    assert!(node_b.pair(&code.encode()).await.is_err());

    node_a.shutdown().await;
    node_b.shutdown().await;
}

fn drain(events: &mut tokio::sync::broadcast::Receiver<Event>) -> Vec<Event> {
    std::iter::from_fn(|| events.try_recv().ok()).collect()
}

fn endings(events: &[Event]) -> Vec<PairingEnd> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::PairingEnded { reason } => Some(*reason),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pairing_code_announces_how_it_ended() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = Node::start(
        a.device.clone(),
        NodeOptions {
            mdns: false,
            tailscale_cli: None,
            include_loopback: true,
            pairing_ttl: Duration::from_secs(5),
            ..NodeOptions::default()
        },
    )
    .await
    .unwrap();
    let node_b = b.start(false).await;
    let mut events = a.device.subscribe();
    let mut seen = Vec::new();
    let mut wait_for = async |wanted: PairingEnd| {
        wait_until("the end of pairing", || {
            seen.extend(drain(&mut events));
            endings(&seen).contains(&wanted)
        })
        .await;
        assert_eq!(endings(&seen), [wanted]);
        seen.clear();
    };

    node_a.pairing_code().unwrap();
    wait_for(PairingEnd::Expired).await;
    node_a.pairing_code().unwrap();
    a.device.cancel_pairing().unwrap();
    wait_for(PairingEnd::Cancelled).await;
    pair(&node_a, &node_b).await;
    wait_for(PairingEnd::Used).await;

    node_a.shutdown().await;
    node_b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn renames_settings_and_disconnects_are_announced() {
    let a = TestDevice::new("alpha", DiscoveryMode::Lan);
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_a = a.start(true).await;
    let node_b = b.start(true).await;
    pair(&node_a, &node_b).await;
    wait_until("connection", || online(&node_a) && online(&node_b)).await;
    let mut on_a = a.device.subscribe();
    let mut on_b = b.device.subscribe();

    a.device.set_name("renamed").unwrap();
    a.device.set_discovery_mode(DiscoveryMode::Known).unwrap();
    let own = drain(&mut on_a);
    assert!(
        own.iter()
            .any(|e| matches!(e, Event::NameChanged { name } if name == "renamed"))
    );
    assert!(own.iter().any(|e| matches!(
        e,
        Event::DiscoveryChanged {
            mode: DiscoveryMode::Known
        }
    )));

    let mut seen = Vec::new();
    wait_until("the rename", || {
        seen.extend(drain(&mut on_b));
        seen.iter().any(|e| {
            matches!(e, Event::PeerRenamed { name, old_name, .. }
                if name == "renamed" && old_name == "alpha")
        })
    })
    .await;

    node_a.shutdown().await;
    let mut seen = Vec::new();
    wait_until("disconnect, then peers changed", || {
        seen.extend(drain(&mut on_b));
        let at = seen
            .iter()
            .position(|e| matches!(e, Event::Disconnected { .. }));
        at.is_some_and(|at| seen[at..].iter().any(|e| matches!(e, Event::PeersChanged)))
    })
    .await;
    node_b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pairing_attempt_can_be_cancelled() {
    let b = TestDevice::new("beta", DiscoveryMode::Lan);
    let node_b = Arc::new(b.start(false).await);
    // A code for something that never answers.
    let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
    let code = PairingCode {
        fingerprint: Fingerprint([9; 32]),
        secret: [1; 16],
        port: silent.local_addr().unwrap().port(),
        addresses: vec![Ipv4Addr::LOCALHOST.into()],
    }
    .encode();

    let started = Instant::now();
    let attempt = tokio::spawn({
        let node = node_b.clone();
        async move { node.pair(&code).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    node_b.cancel_pair();

    let error = attempt.await.unwrap().unwrap_err();
    assert_eq!(code_of(&error), ErrorCode::PairingCancelled);
    // Well before the attempt would give up by itself.
    assert!(started.elapsed() < Duration::from_millis(4500));
    assert!(b.device.peers().is_empty());
}
