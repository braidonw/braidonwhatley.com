use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};

use braidonwhatley::{app, Config};
use tokio::net::TcpListener;

/// The port the Phoenix release listened on, kept so the hosting set-up
/// carries over unchanged.
const DEFAULT_PORT: u16 = 4100;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = match std::env::var("PORT") {
        Ok(value) => value
            .parse()
            .map_err(|_| std::io::Error::other(format!("PORT is not a port number: {value}")))?,
        Err(_) => DEFAULT_PORT,
    };

    let listener = bind(port).await?;
    println!("listening on http://{}", listener.local_addr()?);

    axum::serve(listener, app(Config::from_env()))
        .with_graceful_shutdown(shutdown_signal())
        .await
}

/// Listen on every interface: IPv6 with IPv4 mapped in where the host allows
/// it, plain IPv4 otherwise.
async fn bind(port: u16) -> std::io::Result<TcpListener> {
    match TcpListener::bind(SocketAddr::from((Ipv6Addr::UNSPECIFIED, port))).await {
        Ok(listener) => Ok(listener),
        Err(_) => TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port))).await,
    }
}

/// Resolve on Ctrl-C or SIGTERM so a deploy can drain open connections.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}
