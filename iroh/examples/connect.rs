//! The smallest example showing how to use iroh and [`iroh::Endpoint`] to connect to a remote endpoint.
//!
//! We use the endpoint ID and direct UDP addresses to connect.
//!
//! Run the `listen` example first (`iroh/examples/listen.rs`), which will give you instructions on how to run this example to watch two endpoints connect and exchange bytes.
use std::net::SocketAddr;

use clap::Parser;
use iroh::{
    Endpoint, EndpointAddr, SecretKey, TransportAddr, endpoint::presets,
};
use n0_error::{Result, StdResultExt};
use tracing::info;

// An example ALPN that we are using to communicate over the `Endpoint`
const EXAMPLE_ALPN: &[u8] = b"n0/iroh/examples/0";

#[derive(Debug, Parser)]
struct Cli {
    /// The id of the remote endpoint.
    #[clap(long)]
    endpoint_id: iroh::EndpointId,
    /// The list of direct UDP addresses for the remote endpoint.
    #[clap(long, value_parser, num_args = 1.., value_delimiter = ' ')]
    addrs: Vec<SocketAddr>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    println!("\nconnect example!\n");
    let args = Cli::parse();
    let secret_key = SecretKey::generate();
    println!("public key: {}", secret_key.public());

    // Build an endpoint for direct connections.
    let endpoint = Endpoint::builder(presets::N0)
        // The secret key is used to authenticate with other endpoints. The PublicKey portion of this secret key is how we identify endpoints, often referred to as the `endpoint_id` in our codebase.
        .secret_key(secret_key)
        // Set the ALPN protocols this endpoint will accept on incoming connections
        .alpns(vec![EXAMPLE_ALPN.to_vec()])
        // You can choose an address to bind to, but passing in `None` will bind the socket to a random available port
        .bind()
        .await?;


    let endpoint_addr = endpoint.addr();
    let me = endpoint.id();
    println!("endpoint id: {me}");
    println!("endpoint listening addresses:");
    for addr in endpoint_addr.ip_addrs() {
        println!("\t{addr}")
    }

    // Build an `EndpointAddr` from the endpoint ID and UDP addresses.
    let addrs = args
        .addrs
        .into_iter()
        .map(TransportAddr::Ip);
    let addr = EndpointAddr::from_parts(args.endpoint_id, addrs);

    // Attempt to connect, over the given ALPN.
    // Returns a Noq connection.
    let conn = endpoint.connect(addr, EXAMPLE_ALPN).await?;
    info!("connected");

    // Use the Noq API to send and recv content.
    let (mut send, mut recv) = conn.open_bi().await.anyerr()?;

    let message = format!("{me} is saying 'hello!'");
    send.write_all(message.as_bytes()).await.anyerr()?;

    // Call `finish` to close the send side of the connection gracefully.
    send.finish().anyerr()?;
    let message = recv.read_to_end(100).await.anyerr()?;
    let message = String::from_utf8(message).anyerr()?;
    println!("received: {message}");

    // We received the last message: close all connections and allow for the close
    // message to be sent.
    endpoint.close().await;
    Ok(())
}
