//! Local integration test for endpoint ID based connections.
#![cfg(not(wasm_browser))]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use iroh::{
    Endpoint, EndpointAddr, TransportAddr,
    address_lookup::MemoryLookup,
    endpoint::presets,
};
use n0_error::{Result, StdResultExt};
use n0_future::task;
use tokio::test;
use tracing::{Instrument, info_span};


const ECHO_ALPN: &[u8] = b"echo";

#[test]
async fn simple_endpoint_id_based_connection_transfer() -> Result {
    std::panic::set_hook(Box::new(console_error_panic_hook::hook));
    setup_logging();
    let lookup = MemoryLookup::new();
    let client = Endpoint::builder(presets::Minimal)
        .address_lookup(lookup.clone())
        .bind()
        .await?;
    tracing::info!("started client, id {}", client.id().fmt_short());
    let server = Endpoint::builder(presets::Minimal)
        .alpns(vec![ECHO_ALPN.to_vec()])
        .bind()
        .await?;
    tracing::info!("started server, id {}", server.id().fmt_short());

    let port = server.bound_sockets().into_iter()
        .find(|addr| addr.is_ipv4())
        .expect("endpoint has an IPv4 socket")
        .port();
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    lookup.add_endpoint_info(EndpointAddr::from_parts(server.id(), [TransportAddr::Ip(addr)]));

    // Make the server respond to requests with an echo
    task::spawn({
        tracing::info!("waiting for incoming connections on the server");
        let server = server.clone();
        async move {
            while let Some(incoming) = server.accept().await {
                tracing::info!("accepting connection");
                let conn = incoming.await?;
                let endpoint_id = conn.remote_id();
                tracing::info!(endpoint_id = %endpoint_id.fmt_short(), "Accepted connection");

                let (mut send, mut recv) = conn.accept_bi().await.anyerr()?;
                let mut bytes_sent = 0;
                while let Some(chunk) = recv.read_chunk(10_000).await.anyerr()? {
                    bytes_sent += chunk.len();
                    send.write_chunk(chunk).await.anyerr()?;
                }
                send.finish().anyerr()?;
                tracing::info!("Copied over {bytes_sent} byte(s)");

                let code = conn.closed().await;
                tracing::info!("Closed with code: {code:?}");
            }

            n0_error::Ok(())
        }
        .instrument(info_span!("server"))
    });


    tracing::info!(to = %server.id().fmt_short(), "Opening a connection");
    let conn = client.connect(server.id(), ECHO_ALPN).await?;
    tracing::info!("Connection opened");

    let (mut send, mut recv) = conn.open_bi().await.anyerr()?;
    send.write_all(b"Hello, World!").await.anyerr()?;
    send.finish().anyerr()?;
    tracing::info!("Sent request");

    let response = recv.read_to_end(10_000).await.anyerr()?;
    tracing::info!(len = response.len(), "Received response");
    assert_eq!(&response, b"Hello, World!");

    tracing::info!("Closing connection");
    conn.close(1u32.into(), b"thank you, bye");

    client.close().await;
    server.close().await;

    Ok(())
}

fn setup_logging() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
}
