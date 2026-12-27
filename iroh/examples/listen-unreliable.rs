//! The smallest example showing how to use iroh and [`iroh::Endpoint`] to connect two devices and pass bytes using unreliable datagrams.
//!
//! This example uses direct UDP addresses exchanged out of band.
//! run this example from the project root:
//!     $ cargo run --example listen-unreliable
use iroh::{Endpoint, SecretKey, endpoint::presets};
use n0_error::{AnyError as Error, Result, StdResultExt};
use tracing::{info, warn};

// An example ALPN that we are using to communicate over the `Endpoint`
const EXAMPLE_ALPN: &[u8] = b"n0/iroh/examples/0";

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    println!("\nlisten (unreliable) example!\n");
    let secret_key = SecretKey::generate();
    println!("public key: {}", secret_key.public());

    // Build an endpoint for direct connections.
    let endpoint = Endpoint::builder(presets::N0)
        // The secret key is used to authenticate with other endpoints. The PublicKey portion of this secret key is how we identify endpoints, often referred to as the `endpoint_id` in our codebase.
        .secret_key(secret_key)
        // set the ALPN protocols this endpoint will accept on incoming connections
        .alpns(vec![EXAMPLE_ALPN.to_vec()])
        // you can choose a port to bind to, but passing in `0` will bind the socket to a random available port
        .bind()
        .await?;

    let me = endpoint.id();
    println!("endpoint id: {me}");
    println!("endpoint listening addresses:");


    let endpoint_addr = endpoint.addr();
    let local_addrs = endpoint_addr
        .ip_addrs()
        .map(|addr| {
            let addr = addr.to_string();
            println!("\t{addr}");
            addr
        })
        .collect::<Vec<_>>()
        .join(" ");
    println!("\nin a separate terminal run:");

    println!(
        "\tcargo run --example connect-unreliable -- --endpoint-id {me} --addrs \"{local_addrs}\"\n"
    );
    // accept incoming connections, returns a normal QUIC connection

    while let Some(incoming) = endpoint.accept().await {
        let mut accepting = match incoming.accept() {
            Ok(accepting) => accepting,
            Err(err) => {
                warn!("incoming connection failed: {err:#}");
                // we can carry on in these cases:
                // this can be caused by retransmitted datagrams
                continue;
            }
        };
        let alpn = accepting.alpn().await?;
        let conn = accepting.await?;
        let endpoint_id = conn.remote_id();
        info!(
            "new (unreliable) connection from {endpoint_id} with ALPN {}",
            String::from_utf8_lossy(&alpn),
        );
        // spawn a task to handle reading and writing off of the connection
        tokio::spawn(async move {
            // use the `noq` API to read a datagram off the connection, and send a datagra, in return
            while let Ok(message) = conn.read_datagram().await {
                let message = String::from_utf8(message.into()).anyerr()?;
                println!("received: {message}");

                let message = format!("hi! you connected to {me}. bye bye");
                conn.send_datagram(message.as_bytes().to_vec().into())
                    .anyerr()?;
            }

            Ok::<_, Error>(())
        });
    }
    // stop with SIGINT (ctrl-c)

    Ok(())
}
