// SPDX-License-Identifier: Apache-2.0
use paceborne_server::{hex, http, random, Conf, Server};
use std::{env, error::Error, io::Read as _, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};

const HELP: &str = "A small Paceborne server for a circle of friends or a club.

Settings come from the environment:
  PACEBORNE_DATA     folder for the data (data)
  PACEBORNE_LISTEN   address and port (127.0.0.1:8080)
  PACEBORNE_NAME     name that people see (Paceborne)
  PACEBORNE_ADDRESS  where people reach it, such as https://run.example.org
  PACEBORNE_OPEN     yes lets everybody make an account; otherwise they need an invitation
  PACEBORNE_ROOM_MB  room for the encrypted copies of one person (200)

  paceborne-server check   asks a running server whether it is well";

fn set(name: &str, or: &str) -> String {
    env::var(name).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| or.into())
}

/// For the health check of a container, which has no other program.
fn check(at: SocketAddr) -> Result<(), Box<dyn Error>> {
    use std::io::Write as _;
    let at = SocketAddr::new(if at.ip().is_unspecified() { [127, 0, 0, 1].into() } else { at.ip() }, at.port());
    let mut line = std::net::TcpStream::connect_timeout(&at, Duration::from_secs(3))?;
    line.set_read_timeout(Some(Duration::from_secs(3)))?;
    line.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut text = String::new();
    line.read_to_string(&mut text)?;
    if text.starts_with("HTTP/1.1 200") {
        Ok(())
    } else {
        Err("not well".into())
    }
}

async fn end() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut stop) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = stop.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let listen: SocketAddr = set("PACEBORNE_LISTEN", "127.0.0.1:8080").parse()?;
    match env::args().nth(1).as_deref() {
        None => {}
        Some("check") => return check(listen),
        Some(_) => {
            println!("{HELP}");
            return Ok(());
        }
    }
    let data = PathBuf::from(set("PACEBORNE_DATA", "data"));
    std::fs::create_dir_all(&data)?;
    let conf = Conf {
        name: set("PACEBORNE_NAME", "Paceborne"),
        open: matches!(set("PACEBORNE_OPEN", "no").as_str(), "yes" | "true" | "1"),
        address: set("PACEBORNE_ADDRESS", "").trim_end_matches('/').into(),
        code: hex(&random::<6>()),
        room: set("PACEBORNE_ROOM_MB", "200").parse::<u64>()?.clamp(1, 4096) << 20,
    };
    let server = Arc::new(Server::open(&data.join("server.db"), conf)?);
    if server.call(None, paceborne_social::Hello {}).is_ok_and(|h| h.fresh) {
        println!("The first account needs this code: {}", server.conf.code);
    }
    let tidy = server.clone();
    tokio::spawn(async move {
        let mut hourly = tokio::time::interval(Duration::from_secs(3600));
        loop {
            hourly.tick().await;
            let server = tidy.clone();
            let _ = tokio::task::spawn_blocking(move || server.tidy()).await;
        }
    });
    let socket = tokio::net::TcpListener::bind(listen).await?;
    println!("Listening on {}", socket.local_addr()?);
    axum::serve(socket, http::routes(server)).with_graceful_shutdown(end()).await?;
    Ok(())
}
