use std::env;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::watch;
use tracing_subscriber::EnvFilter;

use liturgical_color_colombia::config::{AppConfig, DEFAULT_PORT};
use liturgical_color_colombia::create_services;
use liturgical_color_colombia::http::build_router;
use liturgical_color_colombia::scheduler::CalendarRefreshScheduler;

fn main() -> ExitCode {
    let command = env::args().nth(1);
    match command.as_deref() {
        Some("healthcheck") => run_healthcheck(),
        Some("refresh") => run_async(run_refresh()),
        Some("serve") | None => run_async(run_server()),
        Some(other) => {
            eprintln!("unknown subcommand: {other} (expected serve, refresh, or healthcheck)");
            ExitCode::FAILURE
        }
    }
}

fn run_async(future: impl std::future::Future<Output = ExitCode>) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("failed to initialize async runtime: {err}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(future)
}

fn init_logging(log_level: &str) {
    let filter = EnvFilter::try_new(log_level).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .json()
        .init();
}

async fn run_server() -> ExitCode {
    let config = match AppConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("configuration error: {err}");
            return ExitCode::FAILURE;
        }
    };

    init_logging(&config.log_level);

    let services = match create_services(&config).await {
        Ok(svc) => svc,
        Err(err) => {
            tracing::error!(error = %err, "failed to initialize services");
            return ExitCode::FAILURE;
        }
    };

    if services.calendars.needs_refresh() {
        let refresh = Arc::clone(&services.refresh);
        tokio::spawn(async move {
            refresh.refresh().await;
        });
    }

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let scheduler_handle =
        CalendarRefreshScheduler::new(Arc::clone(&services.refresh)).spawn(shutdown_rx);

    let router = build_router(services.calendars);
    let listener = match bind_listener(&config.host, config.port).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!(
                host = %config.host,
                port = config.port,
                error = %err,
                "failed to bind TCP listener"
            );
            let _ = shutdown_tx.send(true);
            let _ = scheduler_handle.await;
            return ExitCode::FAILURE;
        }
    };

    let bind_addr = match listener.local_addr() {
        Ok(addr) => addr.to_string(),
        Err(_) => format!("{}:{}", config.host, config.port),
    };
    tracing::info!(addr = %bind_addr, "listening");

    let serve_result = axum::serve(listener, router)
        .with_graceful_shutdown(wait_for_shutdown_signal())
        .await;

    let _ = shutdown_tx.send(true);
    let _ = scheduler_handle.await;

    if let Err(err) = serve_result {
        tracing::error!(error = %err, "server exited with error");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

async fn run_refresh() -> ExitCode {
    let config = match AppConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("configuration error: {err}");
            return ExitCode::FAILURE;
        }
    };

    init_logging(&config.log_level);

    let services = match create_services(&config).await {
        Ok(svc) => svc,
        Err(err) => {
            tracing::error!(error = %err, "failed to initialize services");
            return ExitCode::FAILURE;
        }
    };

    if services.refresh.refresh().await {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run_healthcheck() -> ExitCode {
    let port = env::var("PORT")
        .ok()
        .and_then(|raw| raw.parse::<u16>().ok())
        .filter(|&port| port > 0)
        .unwrap_or(DEFAULT_PORT);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let timeout = Duration::from_secs(2);

    let Ok(mut stream) = TcpStream::connect_timeout(&addr, timeout) else {
        return ExitCode::FAILURE;
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let request =
        format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return ExitCode::FAILURE;
    }

    let mut buffer = [0_u8; 64];
    let Ok(read_bytes) = stream.read(&mut buffer) else {
        return ExitCode::FAILURE;
    };

    let head = std::str::from_utf8(&buffer[..read_bytes]).unwrap_or("");
    if head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200") {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn bind_host(host: &str) -> &str {
    match host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        Some(inner) if inner.contains(':') => inner,
        _ => host,
    }
}

async fn bind_listener(host: &str, port: u16) -> std::io::Result<TcpListener> {
    let host = bind_host(host);
    match TcpListener::bind((host, port)).await {
        Ok(listener) => Ok(listener),
        Err(err) if host == "::" => {
            tracing::warn!(error = %err, "IPv6 bind failed, falling back to 0.0.0.0");
            TcpListener::bind(("0.0.0.0", port)).await
        }
        Err(err) => Err(err),
    }
}

async fn wait_for_shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}

#[cfg(test)]
mod bind_tests {
    use super::{bind_host, bind_listener};

    #[test]
    fn strips_optional_ipv6_brackets() {
        assert_eq!(bind_host("[::]"), "::");
        assert_eq!(bind_host("[::1]"), "::1");
        assert_eq!(bind_host("::"), "::");
        assert_eq!(bind_host("::1"), "::1");
        assert_eq!(bind_host("0.0.0.0"), "0.0.0.0");
        assert_eq!(bind_host("localhost"), "localhost");
        assert_eq!(bind_host("[localhost]"), "[localhost]");
    }

    #[tokio::test]
    async fn binds_bracketed_ipv6_hosts() {
        for host in ["[::]", "[::1]", "::", "::1"] {
            let listener = bind_listener(host, 0)
                .await
                .unwrap_or_else(|err| panic!("bind {host}: {err}"));
            let addr = listener.local_addr().expect("local addr");
            if bind_host(host) == "::1" {
                assert!(addr.ip().is_loopback());
            }
        }
    }
}
