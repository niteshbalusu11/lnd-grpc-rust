use super::*;

fn assert_clone<T: Clone>() {}
fn assert_send<T: Send>() {}
fn assert_sync<T: Sync>() {}

#[test]
fn test_lnd_client_is_clone() {
    assert_clone::<LndClient>();
}

#[test]
fn test_lnd_node_clients_is_clone() {
    assert_clone::<LndNodeClients>();
}

#[test]
fn test_my_channel_is_clone() {
    assert_clone::<MyChannel>();
}

#[test]
fn test_macaroon_interceptor_is_clone() {
    assert_clone::<MacaroonInterceptor>();
}

#[test]
fn test_my_channel_is_send() {
    assert_send::<MyChannel>();
}

#[test]
fn test_my_channel_is_sync() {
    assert_sync::<MyChannel>();
}

#[test]
fn test_macaroon_interceptor_clone() {
    let interceptor = MacaroonInterceptor {
        macaroon: "0201036c6e640224030a10".to_string(),
    };
    let cloned = interceptor.clone();
    assert_eq!(interceptor.macaroon, cloned.macaroon);
}

#[test]
fn test_lnd_node_config_new() {
    let config = LndNodeConfig::new("alice", "cert", "macaroon", "localhost:10009");

    assert_eq!(config.alias, "alice");
    assert_eq!(config.cert, "cert");
    assert_eq!(config.macaroon, "macaroon");
    assert_eq!(config.socket, "localhost:10009");
}

#[tokio::test]
async fn test_my_channel_new_cleartext() {
    let uri = "http://localhost:10009".parse::<Uri>().unwrap();
    let channel = MyChannel::new(None, uri.clone()).await;
    assert!(channel.is_ok());
    let channel = channel.unwrap();
    assert_eq!(channel.uri, uri);
}

#[tokio::test]
async fn test_my_channel_clone_preserves_uri() {
    let uri = "http://localhost:10009".parse::<Uri>().unwrap();
    let channel = MyChannel::new(None, uri).await.unwrap();
    let cloned = channel.clone();
    assert_eq!(channel.uri, cloned.uri);
}

#[tokio::test]
async fn test_connect_returns_err_with_invalid_cert_hex() {
    let result = connect(
        "not-hex".to_string(),
        "deadbeef".to_string(),
        "localhost:10009".to_string(),
    )
    .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn test_my_channel_new_with_invalid_cert() {
    let uri = "https://localhost:10009".parse::<Uri>().unwrap();
    let invalid_cert = vec![0, 1, 2, 3];
    let channel = MyChannel::new(Some(invalid_cert), uri).await;
    assert!(channel.is_err());
}

#[tokio::test]
async fn test_connect_nodes_empty() {
    let clients = connect_nodes(Vec::new()).await.unwrap();

    assert!(clients.is_empty());
    assert_eq!(clients.len(), 0);
}

#[tokio::test]
async fn test_connect_nodes_rejects_empty_alias() {
    let result = connect_nodes(vec![LndNodeConfig::new(
        "",
        "cert",
        "macaroon",
        "localhost:10009",
    )])
    .await;

    assert!(matches!(result, Err(LndConnectError::EmptyAlias)));
}

#[tokio::test]
async fn test_connect_nodes_rejects_duplicate_alias() {
    let result = connect_nodes(vec![
        LndNodeConfig::new("alice", "cert", "macaroon", "localhost:10009"),
        LndNodeConfig::new("alice", "cert", "macaroon", "localhost:10010"),
    ])
    .await;

    assert!(matches!(result, Err(LndConnectError::DuplicateAlias(alias)) if alias == "alice"));
}

#[tokio::test]
async fn test_connect_nodes_error_includes_alias() {
    let result = connect_nodes(vec![LndNodeConfig::new(
        "alice",
        "not-hex",
        "deadbeef",
        "localhost:10009",
    )])
    .await;

    match result {
        Err(LndConnectError::NodeConnect { alias, .. }) => assert_eq!(alias, "alice"),
        _ => panic!("expected node connection error"),
    }
}

#[tokio::test]
async fn test_lnd_node_clients_accessors() {
    let uri = "http://localhost:10009".parse::<Uri>().unwrap();
    let channel = MyChannel::new(None, uri).await.unwrap();
    let alice = build_lnd_client(channel.clone(), "deadbeef".to_string());
    let bob = build_lnd_client(channel, "0201036c6e640224030a10".to_string());
    let mut nodes = std::collections::HashMap::new();

    nodes.insert("alice".to_string(), alice);
    nodes.insert("bob".to_string(), bob);

    let mut clients = LndNodeClients { nodes };

    assert_eq!(clients.len(), 2);
    assert!(!clients.is_empty());
    assert!(clients.contains("alice"));
    assert!(clients.get("alice").is_some());
    assert!(clients.get_mut("alice").is_some());
    assert!(clients.get_cloned("alice").is_some());
    assert!(clients.get("carol").is_none());

    let mut aliases = clients.aliases().collect::<Vec<_>>();
    aliases.sort_unstable();
    assert_eq!(aliases, vec!["alice", "bob"]);

    let mut iter_aliases = clients.iter().map(|(alias, _)| alias).collect::<Vec<_>>();
    iter_aliases.sort_unstable();
    assert_eq!(iter_aliases, vec!["alice", "bob"]);

    for (_, client) in clients.iter_mut() {
        let _ = client.lightning();
    }

    let inner = clients.into_inner();
    assert_eq!(inner.len(), 2);
}

#[test]
fn test_interceptor_call() {
    let mut interceptor = MacaroonInterceptor {
        macaroon: "deadbeef".to_string(),
    };
    let request = tonic::Request::new(());
    let result = tonic::service::Interceptor::call(&mut interceptor, request);
    assert!(result.is_ok());
    let request = result.unwrap();
    let macaroon_header = request.metadata().get("macaroon");
    assert!(macaroon_header.is_some());
    assert_eq!(macaroon_header.unwrap().to_str().unwrap(), "deadbeef");
}

const H2_CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
const H2_EMPTY_SETTINGS: [u8; 9] = [0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00];
const H2_SETTINGS_ACK: [u8; 9] = [0x00, 0x00, 0x00, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00];

/// What a stalled test server does with a request before it goes quiet.
#[derive(Clone, Copy)]
enum StallAfter {
    /// Reads the request headers and never answers.
    Request,
    /// Reads the request headers, answers with gRPC response headers, then
    /// sends nothing more: a stream that opened and went quiet.
    ResponseHeaders,
}

/// A HEADERS frame (END_HEADERS) for `stream_id` carrying `:status: 200` and
/// `content-type: application/grpc`, HPACK-encoded by hand.
fn h2_grpc_response_headers(stream_id: [u8; 4]) -> Vec<u8> {
    let mut block = vec![0x88]; // indexed field 8: `:status: 200`
    block.extend_from_slice(&[0x0f, 0x10]); // literal, name index 31: `content-type`
    block.push(b"application/grpc".len() as u8);
    block.extend_from_slice(b"application/grpc");

    let mut frame = vec![0x00, 0x00, block.len() as u8, 0x01, 0x04];
    frame.extend_from_slice(&stream_id);
    frame.extend_from_slice(&block);
    frame
}

fn h2_frame_len(frame_hdr: &[u8; 9]) -> usize {
    ((frame_hdr[0] as usize) << 16) | ((frame_hdr[1] as usize) << 8) | frame_hdr[2] as usize
}

/// Serves one connection of a stalled clear-text server: the HTTP/2
/// handshake, then frames are read until the request's HEADERS frame, the
/// response headers are written if asked for, and `seen` is signalled. Nothing
/// is written after that (no PING answers, no close). The client's frames are
/// read from the first one until the client closes the connection, `ping_seen`
/// is signalled for each PING among them, and `pings` holds their number.
async fn serve_stalled_cleartext(
    stream: &mut tokio::net::TcpStream,
    stall_after: StallAfter,
    seen: &tokio::sync::mpsc::UnboundedSender<()>,
    ping_seen: &tokio::sync::mpsc::UnboundedSender<()>,
    pings: &mut usize,
) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let mut preface = [0u8; 24];
    stream.read_exact(&mut preface).await?;
    assert_eq!(&preface, H2_CLIENT_PREFACE);

    let mut frame_hdr = [0u8; 9];
    stream.read_exact(&mut frame_hdr).await?;
    assert_eq!(frame_hdr[3], 0x04, "expected client SETTINGS frame");
    let mut payload = vec![0u8; h2_frame_len(&frame_hdr)];
    stream.read_exact(&mut payload).await?;

    stream.write_all(&H2_EMPTY_SETTINGS).await?;
    stream.write_all(&H2_SETTINGS_ACK).await?;
    stream.flush().await?;

    // A PING frame that is not an acknowledgement.
    let is_ping = |frame_hdr: &[u8; 9]| frame_hdr[3] == 0x06 && frame_hdr[4] & 0x01 == 0;

    loop {
        stream.read_exact(&mut frame_hdr).await?;
        let mut payload = vec![0u8; h2_frame_len(&frame_hdr)];
        stream.read_exact(&mut payload).await?;
        if is_ping(&frame_hdr) {
            *pings += 1;
            let _ = ping_seen.send(());
        }
        if frame_hdr[3] == 0x01 {
            break;
        }
    }
    if let StallAfter::ResponseHeaders = stall_after {
        let stream_id = [frame_hdr[5], frame_hdr[6], frame_hdr[7], frame_hdr[8]];
        stream
            .write_all(&h2_grpc_response_headers(stream_id))
            .await?;
        stream.flush().await?;
    }
    let _ = seen.send(());

    loop {
        stream.read_exact(&mut frame_hdr).await?;
        let mut payload = vec![0u8; h2_frame_len(&frame_hdr)];
        stream.read_exact(&mut payload).await?;
        if is_ping(&frame_hdr) {
            *pings += 1;
            let _ = ping_seen.send(());
        }
    }
}

/// The blocking twin of [`serve_stalled_cleartext`] for the TLS server, which
/// always stalls after the request.
fn serve_stalled_sync(
    stream: &mut (impl std::io::Read + std::io::Write),
    seen: &tokio::sync::mpsc::UnboundedSender<()>,
) -> std::io::Result<()> {
    let mut preface = [0u8; 24];
    stream.read_exact(&mut preface)?;
    assert_eq!(&preface, H2_CLIENT_PREFACE);

    let mut frame_hdr = [0u8; 9];
    stream.read_exact(&mut frame_hdr)?;
    assert_eq!(frame_hdr[3], 0x04, "expected client SETTINGS frame");
    let mut payload = vec![0u8; h2_frame_len(&frame_hdr)];
    stream.read_exact(&mut payload)?;

    stream.write_all(&H2_EMPTY_SETTINGS)?;
    stream.write_all(&H2_SETTINGS_ACK)?;
    stream.flush()?;

    loop {
        stream.read_exact(&mut frame_hdr)?;
        let mut payload = vec![0u8; h2_frame_len(&frame_hdr)];
        stream.read_exact(&mut payload)?;
        if frame_hdr[3] == 0x01 {
            break;
        }
    }
    let _ = seen.send(());
    Ok(())
}

/// A stalled test server: its address, a receiver that gets one message each
/// time a request's headers have arrived on a live HTTP/2 connection, a
/// receiver that gets one message for each PING a client sends and one that
/// gets, when a client closes its connection, the number of PINGs that
/// connection carried (both clear-text server only), and a guard that keeps
/// the server (and its open connections) alive until dropped.
struct StalledServer<G> {
    addr: std::net::SocketAddr,
    request_seen: tokio::sync::mpsc::UnboundedReceiver<()>,
    ping_seen: tokio::sync::mpsc::UnboundedReceiver<()>,
    closed: tokio::sync::mpsc::UnboundedReceiver<usize>,
    _shutdown: G,
}

impl<G> StalledServer<G> {
    /// Waits until the server has a request in hand, so that a later "still
    /// pending" check is about a call the server really received, not about
    /// a connection that was never made.
    async fn wait_for_request(&mut self) {
        tokio::time::timeout(Duration::from_secs(10), self.request_seen.recv())
            .await
            .expect("the server should receive the request")
            .expect("the server task ended");
    }

    /// Waits until the server has received a keepalive PING from a client.
    async fn wait_for_ping(&mut self) {
        tokio::time::timeout(Duration::from_secs(10), self.ping_seen.recv())
            .await
            .expect("the server should receive a PING")
            .expect("the server task ended");
    }

    /// Waits until a client has closed a connection and returns the number of PINGs
    /// the server read on it, from its first frame to its end.
    async fn wait_for_closed_connection(&mut self) -> usize {
        tokio::time::timeout(Duration::from_secs(10), self.closed.recv())
            .await
            .expect("the client should close its connection")
            .expect("the server task ended")
    }

    /// Whether a PING has arrived that no `wait_for_ping` has taken yet.
    fn has_unseen_ping(&mut self) -> bool {
        self.ping_seen.try_recv().is_ok()
    }
}

/// Spawns a local clear-text TCP server that completes the HTTP/2 handshake,
/// takes each connection as far as `stall_after` says, and then goes
/// completely quiet (no PING ACKs, no further frames, no close). Each
/// connection is served by its own task, which holds it open until the client
/// closes it or the test's runtime ends; dropping the returned server stops
/// it accepting.
async fn spawn_stalled_cleartext_h2_server(
    stall_after: StallAfter,
) -> StalledServer<tokio::sync::oneshot::Sender<()>> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let (seen_tx, seen_rx) = tokio::sync::mpsc::unbounded_channel();
    let (ping_tx, ping_rx) = tokio::sync::mpsc::unbounded_channel();
    let (closed_tx, closed_rx) = tokio::sync::mpsc::unbounded_channel();

    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut shutdown_rx => break,
                accepted = listener.accept() => {
                    let Ok((mut stream, _)) = accepted else { break };
                    let seen_tx = seen_tx.clone();
                    let ping_tx = ping_tx.clone();
                    let closed_tx = closed_tx.clone();
                    tokio::spawn(async move {
                        // Ends when the client closes the connection; until then the
                        // connection stays open and unanswered.
                        let mut pings = 0;
                        let _ = serve_stalled_cleartext(
                            &mut stream,
                            stall_after,
                            &seen_tx,
                            &ping_tx,
                            &mut pings,
                        )
                        .await;
                        let _ = closed_tx.send(pings);
                    });
                }
            }
        }
    });

    StalledServer {
        addr,
        request_seen: seen_rx,
        ping_seen: ping_rx,
        closed: closed_rx,
        _shutdown: shutdown_tx,
    }
}

/// Generates an ephemeral self-signed X.509 certificate and private key in
/// memory for local TLS tests.
fn generate_test_cert() -> (openssl::pkey::PKey<openssl::pkey::Private>, X509, String) {
    use openssl::{
        asn1::Asn1Time,
        bn::BigNum,
        ec::{EcGroup, EcKey},
        hash::MessageDigest,
        nid::Nid,
        pkey::PKey,
        x509::{X509Builder, X509NameBuilder},
    };

    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    let ec_key = EcKey::generate(&group).unwrap();
    let pkey = PKey::from_ec_key(ec_key).unwrap();

    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("CN", "localhost").unwrap();
    let name = name.build();

    let mut builder = X509Builder::new().unwrap();
    builder.set_version(2).unwrap();
    let serial = BigNum::from_u32(1).unwrap().to_asn1_integer().unwrap();
    builder.set_serial_number(&serial).unwrap();
    builder.set_subject_name(&name).unwrap();
    builder.set_issuer_name(&name).unwrap();
    builder.set_pubkey(&pkey).unwrap();
    builder
        .set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    builder
        .set_not_after(&Asn1Time::days_from_now(1).unwrap())
        .unwrap();
    builder.sign(&pkey, MessageDigest::sha256()).unwrap();

    let cert = builder.build();
    let cert_hex = hex::encode(cert.to_pem().unwrap());
    (pkey, cert, cert_hex)
}

/// Spawns a local TLS+HTTP/2 server that accepts `expected_conns` connections,
/// completes TLS (ALPN `h2`) and the HTTP/2 handshake on each, reads the
/// request headers, and then holds them open silently until the returned
/// server is dropped. Also returns the server certificate as hex PEM.
fn spawn_stalled_tls_h2_server(
    expected_conns: usize,
) -> (StalledServer<std::sync::mpsc::Sender<()>>, String) {
    use openssl::ssl::{AlpnError, SslAcceptor};

    let (pkey, cert, cert_hex) = generate_test_cert();
    let mut acceptor = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls()).unwrap();
    acceptor.set_private_key(&pkey).unwrap();
    acceptor.set_certificate(&cert).unwrap();
    acceptor.set_alpn_select_callback(|_, client| {
        openssl::ssl::select_next_proto(ALPN_H2_WIRE, client).ok_or(AlpnError::NOACK)
    });
    let acceptor = std::sync::Arc::new(acceptor.build());

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (shutdown_tx, shutdown_rx) = std::sync::mpsc::channel::<()>();
    let (seen_tx, seen_rx) = tokio::sync::mpsc::unbounded_channel();
    // The TLS server does not report PINGs or closed connections: the senders are
    // dropped at once.
    let (_, ping_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_, closed_rx) = tokio::sync::mpsc::unbounded_channel();

    std::thread::spawn(move || {
        let mut held = Vec::with_capacity(expected_conns);
        for _ in 0..expected_conns {
            let Ok((tcp, _)) = listener.accept() else {
                break;
            };
            let Ok(mut tls) = acceptor.accept(tcp) else {
                continue;
            };
            if serve_stalled_sync(&mut tls, &seen_tx).is_ok() {
                held.push(tls);
            }
        }
        let _ = shutdown_rx.recv();
        drop(held);
    });

    (
        StalledServer {
            addr,
            request_seen: seen_rx,
            ping_seen: ping_rx,
            closed: closed_rx,
            _shutdown: shutdown_tx,
        },
        cert_hex,
    )
}

fn error_chain_contains(err: &(dyn Error + 'static), needle: &str) -> bool {
    let mut current: Option<&(dyn Error + 'static)> = Some(err);
    while let Some(e) = current {
        if e.to_string().contains(needle) {
            return true;
        }
        current = e.source();
    }
    false
}

#[test]
fn test_lnd_node_config_struct_literal_backwards_compat() {
    let config = LndNodeConfig {
        alias: "alice".to_string(),
        cert: "cert".to_string(),
        macaroon: "macaroon".to_string(),
        socket: "localhost:10009".to_string(),
    };
    assert_eq!(config.alias, "alice");
}

/// Asserts that `call` is still unanswered `wait` after the server received it.
async fn assert_still_pending<G, T: std::fmt::Debug>(
    server: &mut StalledServer<G>,
    call: impl std::future::Future<Output = T>,
    wait: Duration,
) {
    tokio::pin!(call);
    tokio::select! {
        done = &mut call => panic!("the call ended before the server had it: {done:?}"),
        _ = server.wait_for_request() => {}
    }
    let pending = tokio::time::timeout(wait, &mut call).await;
    assert!(
        pending.is_err(),
        "a client without keepalive should still be waiting after {wait:?}, got: {pending:?}"
    );
}

#[tokio::test]
async fn test_http2_keepalive_cleartext_fails_stalled_connection() {
    let mut server = spawn_stalled_cleartext_h2_server(StallAfter::Request).await;
    let uri = format!("http://{}", server.addr).parse::<Uri>().unwrap();

    let interval = Duration::from_millis(100);
    let timeout = Duration::from_millis(100);

    // With keepalive enabled, a pending RPC fails once ping interval + timeout elapses.
    let options = ConnectOptions::new()
        .http2_keep_alive_interval(interval)
        .http2_keep_alive_timeout(timeout);
    let channel = MyChannel::new_with_options(None, uri.clone(), options)
        .await
        .unwrap();
    let mut client = build_lnd_client(channel, "deadbeef".to_string());

    let start = std::time::Instant::now();
    let res = tokio::time::timeout(
        Duration::from_secs(5),
        client.lightning().get_info(lnrpc::GetInfoRequest {}),
    )
    .await
    .expect("keepalive should fail the stalled RPC well before 5s");
    let elapsed = start.elapsed();

    let status = res.expect_err("stalled RPC should fail with keepalive enabled");
    assert!(
        elapsed >= interval,
        "failed too early ({elapsed:?}); expected at least keepalive interval ({interval:?}): {status}"
    );
    assert!(
        error_chain_contains(&status, "keep-alive timed out"),
        "expected keep-alive timeout in error chain, got: {status:?}"
    );
    server.wait_for_request().await;

    // Without keepalive (default), the same RPC, once the server has it, stays open past
    // interval + timeout.
    let default_channel = MyChannel::new(None, uri).await.unwrap();
    let mut default_client = build_lnd_client(default_channel, "deadbeef".to_string());
    assert_still_pending(
        &mut server,
        default_client
            .lightning()
            .get_info(lnrpc::GetInfoRequest {}),
        Duration::from_millis(500),
    )
    .await;
}

/// The case a long-lived stream is in (`HtlcInterceptor`, `SubscribeInvoices`): the
/// response headers have arrived, the stream is open, and then the peer goes quiet.
#[tokio::test]
async fn test_http2_keepalive_fails_open_stream_that_goes_quiet() {
    let mut server = spawn_stalled_cleartext_h2_server(StallAfter::ResponseHeaders).await;
    let uri = format!("http://{}", server.addr).parse::<Uri>().unwrap();

    let options = ConnectOptions::new()
        .http2_keep_alive_interval(Duration::from_millis(100))
        .http2_keep_alive_timeout(Duration::from_millis(100));
    let channel = MyChannel::new_with_options(None, uri.clone(), options)
        .await
        .unwrap();
    let mut client = build_lnd_client(channel, "deadbeef".to_string());

    let mut stream = tokio::time::timeout(
        Duration::from_secs(5),
        client
            .lightning()
            .subscribe_invoices(lnrpc::InvoiceSubscription::default()),
    )
    .await
    .expect("the stream should open once the response headers arrive")
    .expect("the stream should open")
    .into_inner();
    server.wait_for_request().await;

    // The stream fails because the client's PING went unanswered: the server saw that
    // PING, and the status is the one a broken connection gives an open stream (`Unknown`,
    // not the "keep-alive timed out" a call still waiting for its headers gets).
    let next = tokio::time::timeout(Duration::from_secs(5), stream.message())
        .await
        .expect("keepalive should fail the quiet stream well before 5s");
    let status = next.expect_err("the quiet stream should fail");
    assert_eq!(
        status.code(),
        tonic::Code::Unknown,
        "unexpected status for a stream whose connection was closed: {status:?}"
    );
    // The client closed the connection after one unanswered PING: the count is the
    // server's, taken over the whole connection once it has read the connection's end.
    assert_eq!(
        server.wait_for_closed_connection().await,
        1,
        "one unanswered PING should end the connection"
    );
    server.wait_for_ping().await;

    // Without keepalive the same open stream is still waiting past interval + timeout.
    let default_channel = MyChannel::new(None, uri).await.unwrap();
    let mut default_client = build_lnd_client(default_channel, "deadbeef".to_string());
    let mut default_stream = tokio::time::timeout(
        Duration::from_secs(5),
        default_client
            .lightning()
            .subscribe_invoices(lnrpc::InvoiceSubscription::default()),
    )
    .await
    .expect("the stream should open once the response headers arrive")
    .expect("the stream should open")
    .into_inner();
    server.wait_for_request().await;
    let pending = tokio::time::timeout(Duration::from_millis(500), default_stream.message()).await;
    assert!(
        pending.is_err(),
        "a stream without keepalive should still be waiting after 500ms, got: {pending:?}"
    );
    assert!(
        !server.has_unseen_ping(),
        "a client without keepalive should send no PING"
    );
}

/// Durations hyper cannot work with are refused when the channel is created (hyper
/// panics on overflow for very large ones), and the largest accepted ones work: hyper adds
/// the interval to a time when a call starts, and the timeout when it has sent a PING.
#[tokio::test]
async fn test_http2_keepalive_durations_are_checked() {
    let uri = "http://127.0.0.1:1".parse::<Uri>().unwrap();
    let ok = Duration::from_secs(20);
    let too_long = ConnectOptions::MAX_HTTP2_KEEP_ALIVE_DURATION + Duration::from_nanos(1);
    let refused = [
        ConnectOptions::new().http2_keep_alive_interval(Duration::ZERO),
        ConnectOptions::new().http2_keep_alive_interval(Duration::MAX),
        ConnectOptions::new().http2_keep_alive_interval(too_long),
        ConnectOptions::new()
            .http2_keep_alive_interval(ok)
            .http2_keep_alive_timeout(Duration::ZERO),
        ConnectOptions::new()
            .http2_keep_alive_interval(ok)
            .http2_keep_alive_timeout(Duration::MAX),
        ConnectOptions::new()
            .http2_keep_alive_interval(ok)
            .http2_keep_alive_timeout(too_long),
    ];
    for options in refused {
        let err = MyChannel::new_with_options(None, uri.clone(), options.clone())
            .await
            .err()
            .unwrap_or_else(|| panic!("{options:?} should be refused"));
        let io = err
            .downcast_ref::<std::io::Error>()
            .unwrap_or_else(|| panic!("expected an io::Error for {options:?}, got {err:?}"));
        assert_eq!(io.kind(), std::io::ErrorKind::InvalidInput);
    }

    // The largest accepted interval: a call goes out and waits, without a panic where
    // hyper adds the interval.
    let mut server = spawn_stalled_cleartext_h2_server(StallAfter::Request).await;
    let uri = format!("http://{}", server.addr).parse::<Uri>().unwrap();
    let options = ConnectOptions::new()
        .http2_keep_alive_interval(ConnectOptions::MAX_HTTP2_KEEP_ALIVE_DURATION)
        .http2_keep_alive_timeout(ConnectOptions::MAX_HTTP2_KEEP_ALIVE_DURATION);
    let channel = MyChannel::new_with_options(None, uri.clone(), options)
        .await
        .unwrap();
    let mut client = build_lnd_client(channel, "deadbeef".to_string());
    assert_still_pending(
        &mut server,
        client.lightning().get_info(lnrpc::GetInfoRequest {}),
        Duration::from_millis(200),
    )
    .await;

    // The largest accepted timeout, with a short interval so that the PING goes out: once
    // the server has the PING, hyper has added the timeout, and the call still waits.
    let options = ConnectOptions::new()
        .http2_keep_alive_interval(Duration::from_millis(50))
        .http2_keep_alive_timeout(ConnectOptions::MAX_HTTP2_KEEP_ALIVE_DURATION);
    let channel = MyChannel::new_with_options(None, uri, options)
        .await
        .unwrap();
    let mut client = build_lnd_client(channel, "deadbeef".to_string());
    let call = client.lightning().get_info(lnrpc::GetInfoRequest {});
    tokio::pin!(call);
    tokio::select! {
        done = &mut call => panic!("the call ended before the server had its PING: {done:?}"),
        _ = server.wait_for_ping() => {}
    }
    let pending = tokio::time::timeout(Duration::from_millis(200), &mut call).await;
    assert!(
        pending.is_err(),
        "the call should wait for the PING's answer, got: {pending:?}"
    );
}

#[tokio::test]
async fn test_http2_keepalive_tls_fails_stalled_connection() {
    let (mut server, cert_hex) = spawn_stalled_tls_h2_server(3);
    let socket = server.addr.to_string();

    let interval = Duration::from_millis(100);
    let timeout = Duration::from_millis(100);
    let options = ConnectOptions::new()
        .http2_keep_alive_interval(interval)
        .http2_keep_alive_timeout(timeout);

    // 1. connect_with_options fails the stalled RPC once keepalive times out.
    let mut client = connect_with_options(
        cert_hex.clone(),
        "deadbeef".to_string(),
        socket.clone(),
        options.clone(),
    )
    .await
    .unwrap();

    let start = std::time::Instant::now();
    let res = tokio::time::timeout(
        Duration::from_secs(5),
        client.lightning().get_info(lnrpc::GetInfoRequest {}),
    )
    .await
    .expect("TLS keepalive should fail the stalled RPC well before 5s");
    let elapsed = start.elapsed();

    let status = res.expect_err("stalled TLS RPC should fail with keepalive enabled");
    assert!(
        elapsed >= interval,
        "failed too early ({elapsed:?}); expected at least keepalive interval ({interval:?}): {status}"
    );
    assert!(
        error_chain_contains(&status, "keep-alive timed out"),
        "expected keep-alive timeout in TLS error chain, got: {status:?}"
    );
    server.wait_for_request().await;

    // 2. connect_nodes_with_options forwards the keepalive options to each node client.
    let mut nodes = connect_nodes_with_options(
        vec![LndNodeConfig::new(
            "alice",
            cert_hex.clone(),
            "deadbeef",
            socket.clone(),
        )],
        options,
    )
    .await
    .unwrap();
    let node_res = tokio::time::timeout(
        Duration::from_secs(5),
        nodes
            .get_mut("alice")
            .unwrap()
            .lightning()
            .get_info(lnrpc::GetInfoRequest {}),
    )
    .await
    .expect("connect_nodes_with_options keepalive should fail the stalled RPC well before 5s");
    let node_status = node_res.expect_err("stalled node RPC should fail with keepalive enabled");
    assert!(
        error_chain_contains(&node_status, "keep-alive timed out"),
        "expected keep-alive timeout in connect_nodes_with_options error chain, got: {node_status:?}"
    );
    server.wait_for_request().await;

    // 3. Default connect (no keepalive): once the server has the RPC, it stays pending past
    // interval + timeout.
    let mut default_client = connect(cert_hex, "deadbeef".to_string(), socket)
        .await
        .unwrap();
    assert_still_pending(
        &mut server,
        default_client
            .lightning()
            .get_info(lnrpc::GetInfoRequest {}),
        Duration::from_millis(500),
    )
    .await;
}
