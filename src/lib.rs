use hyper::{Request, Response, Uri};
use hyper_openssl::client::legacy::HttpsConnector;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use openssl::{
    ssl::{SslConnector, SslMethod},
    x509::{store::X509StoreBuilder, verify::X509VerifyFlags, X509},
};
pub use prost;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
    task::Poll,
    time::Duration,
};
use tonic_openssl::ALPN_H2_WIRE;
use tower::Service;

#[cfg(test)]
mod tests;

pub mod autopilotrpc {
    tonic::include_proto!("autopilotrpc");
}

pub mod chainrpc {
    tonic::include_proto!("chainrpc");
}

pub mod devrpc {
    tonic::include_proto!("devrpc");
}

pub mod invoicesrpc {
    tonic::include_proto!("invoicesrpc");
}

pub mod lnrpc {
    tonic::include_proto!("lnrpc");
}

pub mod lnclipb {
    tonic::include_proto!("lnclipb");
}

pub mod neutrinorpc {
    tonic::include_proto!("neutrinorpc");
}

pub mod peersrpc {
    tonic::include_proto!("peersrpc");
}

pub mod routerrpc {
    tonic::include_proto!("routerrpc");
}

pub mod signrpc {
    tonic::include_proto!("signrpc");
}

pub mod verrpc {
    tonic::include_proto!("verrpc");
}

pub mod walletrpc {
    tonic::include_proto!("walletrpc");
}

pub mod watchtowerrpc {
    tonic::include_proto!("watchtowerrpc");
}

pub mod wtclientrpc {
    tonic::include_proto!("wtclientrpc");
}

/// [`tonic::Status`] is re-exported as `LndClientError` for convenience.
pub type LndClientError = tonic::Status;

pub type LndAutopilotClient = crate::autopilotrpc::autopilot_client::AutopilotClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndChainClient = crate::chainrpc::chain_notifier_client::ChainNotifierClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndDevClient = crate::devrpc::dev_client::DevClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndInvoicesClient = crate::invoicesrpc::invoices_client::InvoicesClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndLightningClient = crate::lnrpc::lightning_client::LightningClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndStateClient = crate::lnrpc::state_client::StateClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndWalletUnlockerClient = crate::lnrpc::wallet_unlocker_client::WalletUnlockerClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndNeutrinoClient = crate::neutrinorpc::neutrino_kit_client::NeutrinoKitClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndPeersClient = crate::peersrpc::peers_client::PeersClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndRouterClient = crate::routerrpc::router_client::RouterClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndSignerClient = crate::signrpc::signer_client::SignerClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndVersionerClient = crate::verrpc::versioner_client::VersionerClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndWalletClient = crate::walletrpc::wallet_kit_client::WalletKitClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndWatchtowerClient = crate::watchtowerrpc::watchtower_client::WatchtowerClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

pub type LndWtcClient = crate::wtclientrpc::watchtower_client_client::WatchtowerClientClient<
    tonic::codegen::InterceptedService<MyChannel, MacaroonInterceptor>,
>;

#[derive(Clone)]
pub struct LndClient {
    autopilot: LndAutopilotClient,
    chain: LndChainClient,
    dev: LndDevClient,
    invoices: LndInvoicesClient,
    lightning: LndLightningClient,
    state: LndStateClient,
    wallet_unlocker: LndWalletUnlockerClient,
    neutrino: LndNeutrinoClient,
    peers: LndPeersClient,
    router: LndRouterClient,
    signer: LndSignerClient,
    versioner: LndVersionerClient,
    wallet: LndWalletClient,
    watchtower: LndWatchtowerClient,
    wtc: LndWtcClient,
}

impl LndClient {
    pub fn autopilot(&mut self) -> &mut LndAutopilotClient {
        &mut self.autopilot
    }

    pub fn chain(&mut self) -> &mut LndChainClient {
        &mut self.chain
    }

    pub fn dev(&mut self) -> &mut LndDevClient {
        &mut self.dev
    }

    pub fn invoices(&mut self) -> &mut LndInvoicesClient {
        &mut self.invoices
    }

    pub fn lightning(&mut self) -> &mut LndLightningClient {
        &mut self.lightning
    }

    pub fn state(&mut self) -> &mut LndStateClient {
        &mut self.state
    }

    pub fn wallet_unlocker(&mut self) -> &mut LndWalletUnlockerClient {
        &mut self.wallet_unlocker
    }

    pub fn neutrino(&mut self) -> &mut LndNeutrinoClient {
        &mut self.neutrino
    }

    pub fn peers(&mut self) -> &mut LndPeersClient {
        &mut self.peers
    }

    pub fn router(&mut self) -> &mut LndRouterClient {
        &mut self.router
    }

    pub fn signer(&mut self) -> &mut LndSignerClient {
        &mut self.signer
    }

    pub fn versioner(&mut self) -> &mut LndVersionerClient {
        &mut self.versioner
    }

    pub fn wallet(&mut self) -> &mut LndWalletClient {
        &mut self.wallet
    }

    pub fn watchtower(&mut self) -> &mut LndWatchtowerClient {
        &mut self.watchtower
    }

    pub fn wtc(&mut self) -> &mut LndWtcClient {
        &mut self.wtc
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LndNodeConfig {
    pub alias: String,
    pub cert: String,
    pub macaroon: String,
    pub socket: String,
}

impl LndNodeConfig {
    pub fn new(
        alias: impl Into<String>,
        cert: impl Into<String>,
        macaroon: impl Into<String>,
        socket: impl Into<String>,
    ) -> Self {
        Self {
            alias: alias.into(),
            cert: cert.into(),
            macaroon: macaroon.into(),
            socket: socket.into(),
        }
    }
}

#[derive(Clone)]
pub struct LndNodeClients {
    nodes: HashMap<String, LndClient>,
}

impl LndNodeClients {
    pub fn get(&self, alias: &str) -> Option<&LndClient> {
        self.nodes.get(alias)
    }

    pub fn get_mut(&mut self, alias: &str) -> Option<&mut LndClient> {
        self.nodes.get_mut(alias)
    }

    pub fn get_cloned(&self, alias: &str) -> Option<LndClient> {
        self.nodes.get(alias).cloned()
    }

    pub fn contains(&self, alias: &str) -> bool {
        self.nodes.contains_key(alias)
    }

    pub fn aliases(&self) -> impl Iterator<Item = &str> {
        self.nodes.keys().map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &LndClient)> {
        self.nodes
            .iter()
            .map(|(alias, client)| (alias.as_str(), client))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut LndClient)> {
        self.nodes
            .iter_mut()
            .map(|(alias, client)| (alias.as_str(), client))
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn into_inner(self) -> HashMap<String, LndClient> {
        self.nodes
    }
}

#[derive(Debug)]
pub enum LndConnectError {
    EmptyAlias,
    DuplicateAlias(String),
    NodeConnect { alias: String, message: String },
}

impl fmt::Display for LndConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAlias => write!(f, "node alias cannot be empty"),
            Self::DuplicateAlias(alias) => write!(f, "duplicate node alias: {alias}"),
            Self::NodeConnect { alias, message } => {
                write!(f, "failed to connect to node '{alias}': {message}")
            }
        }
    }
}

impl Error for LndConnectError {}

/// Supplies requests with macaroon
#[derive(Clone)]
pub struct MacaroonInterceptor {
    macaroon: String,
}

impl tonic::service::Interceptor for MacaroonInterceptor {
    fn call(
        &mut self,
        mut request: tonic::Request<()>,
    ) -> Result<tonic::Request<()>, LndClientError> {
        request.metadata_mut().insert(
            "macaroon",
            tonic::metadata::MetadataValue::try_from(&self.macaroon)
                .expect("hex produced non-ascii"),
        );
        Ok(request)
    }
}

/// Configuration options for connecting to an LND node.
///
/// Construct with [`ConnectOptions::new`] or [`ConnectOptions::default`] and
/// configure via the builder methods. By default, HTTP/2 keepalive is disabled,
/// matching the behaviour of [`connect`] and [`connect_nodes`].
///
/// # HTTP/2 keepalive
///
/// With [`Self::http2_keep_alive_interval`] set, the client sends an HTTP/2
/// `PING` on a connection once its calls have had no activity on it for that
/// long (what counts is listed at [`Self::http2_keep_alive_interval`]), and
/// closes the connection when the answer does not arrive within
/// [`Self::http2_keep_alive_timeout`]. Calls and streams on that connection
/// then fail instead of waiting for ever on a peer that went quiet without
/// closing (a network fault, a paused host).
///
/// When a ping times out, the connection is closed and whatever is still in
/// flight on it fails:
///
/// - A request that was sent and is waiting for its response headers
///   normally fails with `Code::Unavailable`, with `keep-alive timed out` in
///   the error's source chain.
/// - A response whose body is not complete (an open stream, or a call that
///   has its headers but not yet its message) normally fails with
///   `Code::Unknown` ("error reading a body from connection", a broken pipe
///   underneath). This cannot be told apart from other losses of the
///   connection.
/// - A response that had already arrived completely can still be read.
///
/// Later calls use another connection: a new one, or one that another call
/// has opened meanwhile. Every connection the client opens has the same
/// settings.
///
/// # Requirements and limits
///
/// - Keepalive needs a Tokio runtime with the time driver enabled
///   (`#[tokio::main]`, `Builder::enable_time` or `enable_all`). On a runtime
///   without it, the first call on a client with keepalive **panics**.
/// - The interval and the timeout, when set, must be greater than zero and at
///   most [`Self::MAX_HTTP2_KEEP_ALIVE_DURATION`]. Both are checked when a
///   channel is created, the timeout also when no interval is set:
///   [`MyChannel::new_with_options`] and [`connect_with_options`] return an
///   error for any other value; for [`connect_nodes_with_options`] see there.
///
/// # LND server keepalive limits
///
/// LND's gRPC server (grpc-go) limits client pings with two options under
/// `[grpc]` in `lnd.conf`:
///
/// - `grpc.client-ping-min-wait` (default `5s`): the shortest time allowed
///   between two client pings while a call or stream is open.
/// - `grpc.client-allow-ping-without-stream` (default `false`): whether
///   client pings are allowed while no call or stream is open. When they are
///   not, pings on such a connection must be at least two hours apart.
///
/// LND goes by when pings **arrive**. A ping that arrives sooner than allowed
/// is counted as a strike. After the server has sent headers, data or
/// trailers on a stream it accepted (not when it rejects a request at the
/// HTTP/2 level before accepting the stream), the next ping is let through
/// without this check and clears the strikes. On the third strike the server closes the connection
/// with a `GOAWAY` frame carrying `ENHANCE_YOUR_CALM` (`too_many_pings`),
/// which fails every call and stream on it.
///
/// Against an LND node with default settings, use an interval well above `5s`
/// (for example `20s`, with a timeout of `10s`) and leave
/// [`Self::http2_keep_alive_while_idle`] at `false`.
#[derive(Clone, Debug, Default)]
pub struct ConnectOptions {
    http2_keep_alive_interval: Option<Duration>,
    http2_keep_alive_timeout: Option<Duration>,
    http2_keep_alive_while_idle: bool,
}

impl ConnectOptions {
    /// The largest keepalive interval and timeout accepted (one day).
    ///
    /// The HTTP/2 client adds these durations to the current time; a very
    /// large value (such as `Duration::MAX`) would overflow there and panic,
    /// so values above this limit are refused when the channel is created.
    pub const MAX_HTTP2_KEEP_ALIVE_DURATION: Duration = Duration::from_secs(24 * 60 * 60);

    /// Creates default connection options (HTTP/2 keepalive disabled).
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets how long a connection's calls may go without activity before an
    /// HTTP/2 `PING` is sent.
    ///
    /// Pass `None` to disable HTTP/2 keepalive (the default).
    ///
    /// The time is counted from the last activity hyper records for a call
    /// on the connection: its response headers arriving, the caller reading
    /// response data or reaching the end of a response, or the answer to the
    /// previous ping. Response data that has arrived but that the caller has
    /// not yet read does not count, and neither do other frames from the
    /// peer (window updates, the peer's own pings). A ping is not sent while
    /// the previous one is unanswered, so two pings are never **sent** closer
    /// together than the interval plus the time the answer takes; a server
    /// that goes by when pings arrive can still see them slightly closer or
    /// further apart, so leave a margin above its limit.
    ///
    /// Must be greater than zero and at most
    /// [`Self::MAX_HTTP2_KEEP_ALIVE_DURATION`].
    ///
    /// Against an LND node with default settings
    /// (`grpc.client-ping-min-wait=5s`), set this well above `5s` (for example
    /// `20s`). When pings arrive closer together than that limit, LND closes
    /// a connection whose streams are quiet after a few of them: see
    /// [LND server keepalive limits](Self#lnd-server-keepalive-limits).
    pub fn http2_keep_alive_interval(mut self, interval: impl Into<Option<Duration>>) -> Self {
        self.http2_keep_alive_interval = interval.into();
        self
    }

    /// Sets how long to wait for the answer to a keepalive `PING` before
    /// closing the HTTP/2 connection and failing the calls and streams on it.
    ///
    /// Has no effect on a connection unless
    /// [`Self::http2_keep_alive_interval`] is set. If unset, hyper's default
    /// timeout of `20s` is used.
    ///
    /// Must be greater than zero and at most
    /// [`Self::MAX_HTTP2_KEEP_ALIVE_DURATION`]; this is checked even when no
    /// interval is set.
    pub fn http2_keep_alive_timeout(mut self, timeout: Duration) -> Self {
        self.http2_keep_alive_timeout = Some(timeout);
        self
    }

    /// Sets whether HTTP/2 keepalive pings are sent even when no call or
    /// stream is open on the connection.
    ///
    /// Defaults to `false`. Does nothing unless
    /// [`Self::http2_keep_alive_interval`] is set.
    ///
    /// With `false`:
    ///
    /// - A connection that stops answering while no call is open is noticed,
    ///   as a rule, only by the next call that uses it. That call fails once
    ///   its ping goes unanswered and is not retried by this crate. (The
    ///   client's pool does not hand out a connection it last handed out
    ///   more than 90 seconds earlier; such a call opens a new connection
    ///   instead. A connection the peer closed properly is noticed without
    ///   a call.)
    /// - A call counts as open for as long as hyper still holds its request
    ///   or its response. For the response that is, as a rule, until it is
    ///   **dropped**; for a stream this is the `tonic::Streaming` value, and
    ///   reading it to the end is not enough. For a client-streaming or
    ///   bidirectional call it is also until the request stream has ended
    ///   (drop the sender) or the server has ended the call. A finished
    ///   stream that is still held can therefore keep the pings going, and
    ///   LND, which has no stream left for it, treats them as pings without
    ///   a stream. Drop responses, streams and request senders when they
    ///   are done.
    ///
    /// With `true`, pings also go out on a connection with no call open. A
    /// default LND node (`grpc.client-allow-ping-without-stream=false`)
    /// wants such pings to arrive at least two hours apart, and closes an
    /// idle connection whose pings arrive sooner with `ENHANCE_YOUR_CALM`
    /// (`too_many_pings`). Only set this for an LND node that has
    /// `grpc.client-allow-ping-without-stream=true`.
    pub fn http2_keep_alive_while_idle(mut self, enabled: bool) -> Self {
        self.http2_keep_alive_while_idle = enabled;
        self
    }

    /// Refuses durations that hyper cannot work with: zero (a zero interval
    /// pings without pause, a zero timeout fails a healthy connection at its
    /// first ping) and anything above the limit (overflow, see
    /// [`Self::MAX_HTTP2_KEEP_ALIVE_DURATION`]).
    fn validate(&self) -> Result<(), std::io::Error> {
        let check = |name: &str, value: Option<Duration>| match value {
            Some(d) if d.is_zero() || d > Self::MAX_HTTP2_KEEP_ALIVE_DURATION => {
                Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!(
                        "{name} must be greater than zero and at most {} seconds, got {d:?}",
                        Self::MAX_HTTP2_KEEP_ALIVE_DURATION.as_secs()
                    ),
                ))
            }
            _ => Ok(()),
        };
        check("http2_keep_alive_interval", self.http2_keep_alive_interval)?;
        check("http2_keep_alive_timeout", self.http2_keep_alive_timeout)
    }
}

async fn get_channel(
    cert: String,
    socket: String,
    options: ConnectOptions,
) -> Result<MyChannel, Box<dyn std::error::Error>> {
    let lnd_address = format!("https://{}", socket);
    let pem = hex::decode(cert)?;
    let uri = lnd_address.parse::<Uri>()?;
    let channel = MyChannel::new_with_options(Some(pem), uri, options).await?;
    Ok(channel)
}

fn build_lnd_client(channel: MyChannel, macaroon: String) -> LndClient {
    let interceptor = MacaroonInterceptor { macaroon };
    LndClient {
        autopilot: crate::autopilotrpc::autopilot_client::AutopilotClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        chain: crate::chainrpc::chain_notifier_client::ChainNotifierClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        dev: crate::devrpc::dev_client::DevClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        invoices: crate::invoicesrpc::invoices_client::InvoicesClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        lightning: crate::lnrpc::lightning_client::LightningClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        state: crate::lnrpc::state_client::StateClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        wallet_unlocker:
            crate::lnrpc::wallet_unlocker_client::WalletUnlockerClient::with_interceptor(
                channel.clone(),
                interceptor.clone(),
            ),
        neutrino: crate::neutrinorpc::neutrino_kit_client::NeutrinoKitClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        peers: crate::peersrpc::peers_client::PeersClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        router: crate::routerrpc::router_client::RouterClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        signer: crate::signrpc::signer_client::SignerClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        versioner: crate::verrpc::versioner_client::VersionerClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        wallet: crate::walletrpc::wallet_kit_client::WalletKitClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        watchtower: crate::watchtowerrpc::watchtower_client::WatchtowerClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
        wtc: crate::wtclientrpc::watchtower_client_client::WatchtowerClientClient::with_interceptor(
            channel.clone(),
            interceptor.clone(),
        ),
    }
}

pub async fn connect(
    cert: String,
    macaroon: String,
    socket: String,
) -> Result<LndClient, Box<dyn std::error::Error>> {
    connect_with_options(cert, macaroon, socket, ConnectOptions::default()).await
}

/// Connects to an LND node using the supplied [`ConnectOptions`].
///
/// See [`ConnectOptions`] for what HTTP/2 keepalive requires (a Tokio runtime
/// with the time driver enabled) and which durations are refused.
pub async fn connect_with_options(
    cert: String,
    macaroon: String,
    socket: String,
    options: ConnectOptions,
) -> Result<LndClient, Box<dyn std::error::Error>> {
    let channel = get_channel(cert, socket, options).await?;
    Ok(build_lnd_client(channel, macaroon))
}

pub async fn connect_nodes(
    nodes: impl IntoIterator<Item = LndNodeConfig>,
) -> Result<LndNodeClients, LndConnectError> {
    connect_nodes_with_options(nodes, ConnectOptions::default()).await
}

/// Connects to multiple LND nodes using the supplied [`ConnectOptions`] for
/// each connection.
///
/// The aliases of all nodes are checked first. The options are checked when a
/// node's channel is created, after that node's certificate has been decoded
/// from hex and its address parsed, and before the certificate itself is read:
/// a keepalive duration that [`ConnectOptions`] refuses then comes back as
/// [`LndConnectError::NodeConnect`] for the first node, and with no nodes
/// nothing is checked.
pub async fn connect_nodes_with_options(
    nodes: impl IntoIterator<Item = LndNodeConfig>,
    options: ConnectOptions,
) -> Result<LndNodeClients, LndConnectError> {
    let mut configs = Vec::new();
    let mut aliases = HashSet::new();

    for config in nodes {
        if config.alias.is_empty() {
            return Err(LndConnectError::EmptyAlias);
        }

        if !aliases.insert(config.alias.clone()) {
            return Err(LndConnectError::DuplicateAlias(config.alias));
        }

        configs.push(config);
    }

    let mut clients = HashMap::with_capacity(configs.len());
    for config in configs {
        let alias = config.alias;
        let client =
            connect_with_options(config.cert, config.macaroon, config.socket, options.clone())
                .await
                .map_err(|source| LndConnectError::NodeConnect {
                    alias: alias.clone(),
                    message: source.to_string(),
                })?;
        clients.insert(alias, client);
    }

    Ok(LndNodeClients { nodes: clients })
}

#[derive(Clone)]
pub struct MyChannel {
    uri: Uri,
    client: MyClient,
}

#[derive(Clone)]
enum MyClient {
    ClearText(Client<HttpConnector, tonic::body::Body>),
    Tls(Client<HttpsConnector<HttpConnector>, tonic::body::Body>),
}

fn client_builder(options: &ConnectOptions) -> hyper_util::client::legacy::Builder {
    let mut builder = Client::builder(TokioExecutor::new());
    builder.http2_only(true);
    if let Some(interval) = options.http2_keep_alive_interval {
        builder.timer(TokioTimer::new());
        builder.http2_keep_alive_interval(interval);
        if let Some(timeout) = options.http2_keep_alive_timeout {
            builder.http2_keep_alive_timeout(timeout);
        }
        builder.http2_keep_alive_while_idle(options.http2_keep_alive_while_idle);
    }
    builder
}

impl MyChannel {
    pub async fn new(certificate: Option<Vec<u8>>, uri: Uri) -> Result<Self, Box<dyn Error>> {
        Self::new_with_options(certificate, uri, ConnectOptions::default()).await
    }

    /// Creates a channel using the supplied [`ConnectOptions`] for either
    /// clear-text (`certificate == None`) or TLS (`certificate == Some(pem)`).
    ///
    /// Returns an error if a keepalive duration in `options` is zero or above
    /// [`ConnectOptions::MAX_HTTP2_KEEP_ALIVE_DURATION`]. With keepalive set,
    /// calls on the channel need a Tokio runtime with the time driver enabled
    /// and panic without one.
    pub async fn new_with_options(
        certificate: Option<Vec<u8>>,
        uri: Uri,
        options: ConnectOptions,
    ) -> Result<Self, Box<dyn Error>> {
        options.validate()?;
        let mut http = HttpConnector::new();
        http.enforce_http(false);
        let client = match certificate {
            None => MyClient::ClearText(client_builder(&options).build(http)),
            Some(pem) => {
                let ca = X509::from_pem(&pem[..])?;
                let mut connector = SslConnector::builder(SslMethod::tls())?;
                // Trust only the supplied certificate. `SslConnector::builder` loads the
                // system CA store, and the hostname is not verified below, so keeping
                // that store would let any CA-signed certificate pass for lnd and
                // receive the macaroon.
                let mut store = X509StoreBuilder::new()?;
                store.add_cert(ca)?;
                connector.set_cert_store(store.build());
                // Accept the supplied certificate itself as the trust anchor even when
                // it is not self-signed (for example a CA-issued certificate).
                connector
                    .verify_param_mut()
                    .set_flags(X509VerifyFlags::PARTIAL_CHAIN)?;
                connector.set_alpn_protos(ALPN_H2_WIRE)?;
                let mut https = HttpsConnector::with_connector(http, connector)?;
                https.set_callback(|c, _| {
                    c.set_verify_hostname(false);
                    Ok(())
                });
                MyClient::Tls(client_builder(&options).build(https))
            }
        };

        Ok(Self { client, uri })
    }
}

impl Service<Request<tonic::body::Body>> for MyChannel {
    type Response = Response<tonic::body::Body>;
    type Error = hyper_util::client::legacy::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
    >;

    fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> Poll<Result<(), Self::Error>> {
        Ok(()).into()
    }

    fn call(&mut self, mut req: Request<tonic::body::Body>) -> Self::Future {
        let uri = Uri::builder()
            .scheme(self.uri.scheme().unwrap().clone())
            .authority(self.uri.authority().unwrap().clone())
            .path_and_query(req.uri().path_and_query().unwrap().clone())
            .build()
            .unwrap();
        *req.uri_mut() = uri;
        let fut = match &self.client {
            MyClient::ClearText(client) => {
                let client = client.clone();
                client.request(req)
            }
            MyClient::Tls(client) => {
                let client = client.clone();
                client.request(req)
            }
        };
        Box::pin(async move {
            let res = fut.await?;
            let (parts, body) = res.into_parts();
            let body = tonic::body::Body::new(body);
            Ok(Response::from_parts(parts, body))
        })
    }
}
