//! Stream ticker updates for one product to stdout.
//!
//! Usage: `cargo run --bin ticker [PRODUCT_ID]` (defaults to `BTC-USD`).
//! Reads credentials from `COINBASE_API_KEY` / `COINBASE_API_SECRET`.

use std::env;
use std::process::ExitCode;

use abcb_rs::{Channel, MarketEvent, MarketStream, ProductId};
use futures::StreamExt;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let product_id: ProductId = env::args()
        .nth(1)
        .unwrap_or_else(|| "BTC-USD".to_string())
        .into();

    let api_key = env::var("COINBASE_API_KEY")
        .map_err(|_| "COINBASE_API_KEY not set")?;
    let api_secret = env::var("COINBASE_API_SECRET")
        .map_err(|_| "COINBASE_API_SECRET not set")?;

    eprintln!("subscribing ticker: {product_id}");

    let mut stream = MarketStream::connect(
        &api_key,
        &api_secret,
        &[product_id],
        &[Channel::Ticker],
    )
    .await?;

    while let Some(event) = stream.next().await {
        match event {
            Ok(env) => {
                if let MarketEvent::Ticker {
                    product_id,
                    price,
                    best_bid,
                    best_ask,
                    best_bid_quantity,
                    best_ask_quantity,
                    ..
                } = env.event
                {
                    println!(
                        "{} {} seq={} price={} bid={}@{} ask={}@{}",
                        env.timestamp.to_rfc3339(),
                        product_id,
                        env.sequence_num,
                        fmt_opt(price.as_ref()),
                        fmt_opt(best_bid.as_ref()),
                        fmt_opt(best_bid_quantity.as_ref()),
                        fmt_opt(best_ask.as_ref()),
                        fmt_opt(best_ask_quantity.as_ref()),
                    );
                }
            }
            Err(e) => eprintln!("stream error: {e}"),
        }
    }

    Ok(())
}

fn fmt_opt<T: std::fmt::Display>(v: Option<&T>) -> String {
    v.map(|x| x.to_string()).unwrap_or_else(|| "-".into())
}
