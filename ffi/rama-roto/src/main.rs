use roto::{FileTree, Runtime, Val, Verdict, roto_method};
use std::net::IpAddr;
use std::path::Path;

#[derive(Clone, Copy)]
struct AddrRange {
    min: IpAddr,
    max: IpAddr,
}

fn run_script(path: &Path) {
    // Create a runtime
    let mut runtime = Runtime::new();

    // Register the AddrRange type into the runtime with a docstring
    runtime
        .register_clone_type::<AddrRange>("A range of IP addresses")
        .unwrap();

    // Register the contains method on AddrRange
    #[roto_method(runtime, AddrRange)]
    fn contains(range: &AddrRange, addr: &IpAddr) -> bool {
        range.min <= *addr && *addr <= range.max
    }

    // Compile the program
    let mut program = FileTree::read(path).compile(runtime).unwrap();

    // Extract the Roto filtermap, which is accessed as a function
    let function = program
        .get_function::<(), (Val<AddrRange>, IpAddr), Verdict<IpAddr, ()>>("within_range")
        .unwrap();

    // Run the filtermap
    let range = AddrRange {
        min: "10.10.10.10".parse().unwrap(),
        max: "10.10.10.12".parse().unwrap(),
    };

    let in_range = "10.10.10.11".parse().unwrap();
    println!("{:?}", function.call(&mut (), roto::Val(range), in_range));

    let out_of_range = "10.10.11.10".parse().unwrap();
    println!(
        "{:?}",
        function.call(&mut (), roto::Val(range), out_of_range)
    );
}

use rama_core::{
    Context, Layer,
    bytes::Bytes,
    layer::{MapResponseLayer, TimeoutLayer, TraceErrLayer},
    rt::Executor,
    service::service_fn,
};

use rama_http::{
    Request, header,
    layer::{
        compression::CompressionLayer,
        sensitive_headers::{SetSensitiveRequestHeadersLayer, SetSensitiveResponseHeadersLayer},
        trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer},
    },
    service::web::response::{Html, IntoResponse},
};

use rama_http_backend::server::HttpServer;

use rama_net::stream::{
    SocketInfo,
    layer::{BytesRWTrackerHandle, IncomingBytesTrackerLayer},
};

use rama_tcp::server::TcpListener;

use rama_utils::latency::LatencyUnit;

use std::{sync::Arc, time::Duration};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(
            EnvFilter::builder()
                .with_default_directive(LevelFilter::DEBUG.into())
                .from_env_lossy(),
        )
        .init();

    let graceful = rama_core::graceful::Shutdown::default();

    let sensitive_headers: Arc<[_]> = vec![header::AUTHORIZATION, header::COOKIE].into();

    graceful.spawn_task_fn(async |guard| {
        let exec = Executor::graceful(guard.clone());

        let http_service = (
            CompressionLayer::new(),
            SetSensitiveRequestHeadersLayer::from_shared(sensitive_headers.clone()),
            TraceLayer::new_for_http()
                .on_body_chunk(|chunk: &Bytes, latency: Duration, _: &tracing::Span| {
                    tracing::trace!(size_bytes = chunk.len(), latency = ?latency, "sending body chunk")
                })
                .make_span_with(DefaultMakeSpan::new().include_headers(true))
                .on_response(DefaultOnResponse::new().include_headers(true).latency_unit(LatencyUnit::Micros)),
            SetSensitiveResponseHeadersLayer::from_shared(sensitive_headers),
            MapResponseLayer::new(IntoResponse::into_response),
        ).into_layer(service_fn(
                async |ctx: Context<()>, req: Request| {
                    let socket_info = ctx.get::<SocketInfo>().unwrap();
                    let tracker = ctx.get::<BytesRWTrackerHandle>().unwrap();
                    Ok(Html(format!(
                        r##"
                        <html>
                            <head>
                                <title>Rama — Http Service Hello</title>
                            </head>
                            <body>
                                <h1>Hello</h1>
                                <p>Peer: {}</p>
                                <p>Path: {}</p>
                                <p>Stats (bytes):</p>
                                <ul>
                                    <li>Read: {}</li>
                                    <li>Written: {}</li>
                                </ul>
                            </body>
                        </html>"##,
                        socket_info.peer_addr(),
                        req.uri().path(),
                        tracker.read(),
                        tracker.written(),
                    )))
                },
            ));

        let tcp_http_service = HttpServer::auto(exec).service(http_service);

        TcpListener::bind("127.0.0.1:62010")
            .await
            .expect("bind TCP Listener")
            .serve_graceful(
                guard,
                (
                    TraceErrLayer::new(),
                    TimeoutLayer::new(Duration::from_secs(8)),
                    IncomingBytesTrackerLayer::new(),
                ).into_layer(tcp_http_service),
            )
            .await;
    });

    graceful
        .shutdown_with_limit(Duration::from_secs(30))
        .await
        .expect("graceful shutdown");
}
