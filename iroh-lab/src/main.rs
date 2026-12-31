//! Can two devices reach each other through iroh, and how? See README.md.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use iroh::{
    Endpoint, EndpointId,
    endpoint::{Connection, presets},
};
#[cfg(test)]
use iroh::{EndpointAddr, RelayMode};

const ALPN: &[u8] = b"homeroom-lab/0";
/// The size of the speed test.
const BULK: usize = 4 * 1024 * 1024;
/// How long `connect` watches the connection.
const PINGS: u32 = 20;

#[tokio::main]
async fn main() -> Result<()> {
    // RUST_LOG=iroh=debug shows what happens underneath.
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["listen"] => listen().await,
        ["connect", id] => connect(id.parse().context("not an endpoint ID")?).await,
        _ => bail!("usage: iroh-lab listen | connect <ID>"),
    }
}

/// An endpoint with n0's public relays and address lookup.
async fn public() -> Result<Endpoint> {
    let endpoint = Endpoint::builder(presets::N0)
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await?;
    tokio::time::timeout(Duration::from_secs(20), endpoint.online())
        .await
        .context("no relay reached within 20 s")?;
    Ok(endpoint)
}

async fn listen() -> Result<()> {
    let endpoint = public().await?;
    // The script reads this line.
    println!("ID {}", endpoint.id());
    serve(endpoint).await;
    Ok(())
}

/// Answer every stream of every connection: send back what came, or for a large
/// message only its length.
async fn serve(endpoint: Endpoint) {
    while let Some(incoming) = endpoint.accept().await {
        tokio::spawn(async move {
            let Ok(connection) = incoming.await else {
                return;
            };
            eprintln!("listener: {} connected", connection.remote_id().fmt_short());
            while let Ok((mut send, mut recv)) = connection.accept_bi().await {
                let Ok(data) = recv.read_to_end(BULK).await else {
                    break;
                };
                let answer = if data.len() > 64 {
                    data.len().to_string().into_bytes()
                } else {
                    data
                };
                if send.write_all(&answer).await.is_err() || send.finish().is_err() {
                    break;
                }
            }
            eprintln!("listener: connection closed");
        });
    }
}

async fn exchange(connection: &Connection, data: &[u8]) -> Result<Vec<u8>> {
    let (mut send, mut recv) = connection.open_bi().await?;
    send.write_all(data).await?;
    send.finish()?;
    Ok(recv.read_to_end(64).await?)
}

/// The path data takes right now.
fn path(connection: &Connection) -> String {
    let paths = connection.paths();
    match paths.iter().find(|p| p.is_selected()) {
        Some(p) => {
            let kind = if p.is_relay() { "relay " } else { "direct" };
            format!("{kind} {:?}", p.remote_addr())
        }
        None => "no path".into(),
    }
}

async fn connect(id: EndpointId) -> Result<()> {
    let endpoint = public().await?;
    let started = Instant::now();
    // Only the ID: the addresses are looked up.
    let connection = endpoint.connect(id, ALPN).await?;
    println!("connected after {} ms", started.elapsed().as_millis());

    let mut direct = None;
    for n in 1..=PINGS {
        let sent = Instant::now();
        exchange(&connection, b"ping").await?;
        let now = path(&connection);
        println!("ping {n:2}: {:4} ms  {now}", sent.elapsed().as_millis());
        if direct.is_none() && now.starts_with("direct") {
            direct = Some(started.elapsed());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }

    let sent = Instant::now();
    let got = exchange(&connection, &vec![7; BULK]).await?;
    if got != BULK.to_string().into_bytes() {
        bail!("the large message did not arrive whole");
    }
    let seconds = sent.elapsed().as_secs_f64();
    println!("sent 4 MiB in {seconds:.1} s, over {}", path(&connection));
    match direct {
        Some(after) => println!("RESULT: direct after {:.1} s", after.as_secs_f64()),
        None => println!("RESULT: only through the relay"),
    }
    connection.close(0u32.into(), b"done");
    endpoint.close().await;
    Ok(())
}

/// An endpoint that talks to nobody outside, for the test.
#[cfg(test)]
async fn local() -> Result<Endpoint> {
    Ok(Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn two_endpoints_on_this_machine_exchange_data() {
        let (listener, caller) = (local().await.unwrap(), local().await.unwrap());
        let port = listener
            .bound_sockets()
            .iter()
            .find(|a| a.is_ipv4())
            .unwrap()
            .port();
        let addr = EndpointAddr::new(listener.id()).with_ip_addr(([127, 0, 0, 1], port).into());
        tokio::spawn(serve(listener));

        let connection = caller.connect(addr, ALPN).await.unwrap();
        assert_eq!(exchange(&connection, b"ping").await.unwrap(), b"ping");
        let got = exchange(&connection, &vec![7; BULK]).await.unwrap();
        assert_eq!(got, BULK.to_string().into_bytes());
        assert!(path(&connection).starts_with("direct"));
    }
}
