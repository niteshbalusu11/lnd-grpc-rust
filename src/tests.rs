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

/// Performs the minimal HTTP/2 server handshake over a blocking stream
/// (reads client preface and initial SETTINGS frame, replies with an empty
/// SETTINGS frame and a SETTINGS ACK), then does not write anything further.
fn complete_h2_handshake_sync(
    stream: &mut (impl std::io::Read + std::io::Write),
) -> std::io::Result<()> {
    let mut preface = [0u8; 24];
    stream.read_exact(&mut preface)?;
    assert_eq!(&preface, H2_CLIENT_PREFACE);

    let mut frame_hdr = [0u8; 9];
    stream.read_exact(&mut frame_hdr)?;
    let len =
        ((frame_hdr[0] as usize) << 16) | ((frame_hdr[1] as usize) << 8) | frame_hdr[2] as usize;
    assert_eq!(frame_hdr[3], 0x04, "expected client SETTINGS frame");
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload)?;

    stream.write_all(&H2_EMPTY_SETTINGS)?;
    stream.write_all(&H2_SETTINGS_ACK)?;
    stream.flush()?;
    Ok(())
}

/// Spawns a local clear-text TCP server that completes the HTTP/2 handshake
/// and then goes completely quiet (no PING ACKs, no response, no close) until
/// the returned shutdown sender is dropped.
async fn spawn_stalled_cleartext_h2_server(
) -> (std::net::SocketAddr, tokio::sync::oneshot::Sender<()>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel::<()>();

    tokio::spawn(async move {
        let mut held = Vec::new();
        loop {
            tokio::select! {
                _ = &mut shutdown_rx => break,
                accepted = listener.accept() => {
                    let Ok((mut stream, _)) = accepted else { break };
                    let mut preface = [0u8; 24];
                    if stream.read_exact(&mut preface).await.is_err() {
                        continue;
                    }
                    assert_eq!(&preface, H2_CLIENT_PREFACE);

                    let mut frame_hdr = [0u8; 9];
                    if stream.read_exact(&mut frame_hdr).await.is_err() {
                        continue;
                    }
                    let len = ((frame_hdr[0] as usize) << 16)
                        | ((frame_hdr[1] as usize) << 8)
                        | frame_hdr[2] as usize;
                    assert_eq!(frame_hdr[3], 0x04, "expected client SETTINGS frame");
                    let mut payload = vec![0u8; len];
                    if stream.read_exact(&mut payload).await.is_err() {
                        continue;
                    }

                    if stream.write_all(&H2_EMPTY_SETTINGS).await.is_err()
                        || stream.write_all(&H2_SETTINGS_ACK).await.is_err()
                        || stream.flush().await.is_err()
                    {
                        continue;
                    }

                    // Keep the TCP connection open without responding to PINGs.
                    held.push(stream);
                }
            }
        }
        drop(held);
    });

    (addr, shutdown_tx)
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
/// completes TLS (ALPN `h2`) and the HTTP/2 handshake on each, and then holds
/// them open silently until `shutdown_tx` is dropped.
fn spawn_stalled_tls_h2_server(
    expected_conns: usize,
) -> (std::net::SocketAddr, String, std::sync::mpsc::Sender<()>) {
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

    std::thread::spawn(move || {
        let mut held = Vec::with_capacity(expected_conns);
        for _ in 0..expected_conns {
            let Ok((tcp, _)) = listener.accept() else {
                break;
            };
            let Ok(mut tls) = acceptor.accept(tcp) else {
                continue;
            };
            if complete_h2_handshake_sync(&mut tls).is_ok() {
                held.push(tls);
            }
        }
        let _ = shutdown_rx.recv();
        drop(held);
    });

    (addr, cert_hex, shutdown_tx)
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

#[tokio::test]
async fn test_http2_keepalive_cleartext_fails_stalled_connection() {
    let (addr, _shutdown) = spawn_stalled_cleartext_h2_server().await;
    let uri = format!("http://{addr}").parse::<Uri>().unwrap();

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

    // Without keepalive (default), the same pending RPC stays open past interval + timeout.
    let default_channel = MyChannel::new(None, uri).await.unwrap();
    let mut default_client = build_lnd_client(default_channel, "deadbeef".to_string());
    let pending = tokio::time::timeout(
        Duration::from_millis(500),
        default_client
            .lightning()
            .get_info(lnrpc::GetInfoRequest {}),
    )
    .await;
    assert!(
        pending.is_err(),
        "default client without keepalive should still be pending after 500ms, got: {pending:?}"
    );
}

#[tokio::test]
async fn test_http2_keepalive_tls_fails_stalled_connection() {
    let (addr, cert_hex, _shutdown) = spawn_stalled_tls_h2_server(3);
    let socket = addr.to_string();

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

    // 3. Default connect (no keepalive) stays pending past interval + timeout.
    let mut default_client = connect(cert_hex, "deadbeef".to_string(), socket)
        .await
        .unwrap();
    let pending = tokio::time::timeout(
        Duration::from_millis(500),
        default_client
            .lightning()
            .get_info(lnrpc::GetInfoRequest {}),
    )
    .await;
    assert!(
        pending.is_err(),
        "default TLS client without keepalive should still be pending after 500ms, got: {pending:?}"
    );
}
