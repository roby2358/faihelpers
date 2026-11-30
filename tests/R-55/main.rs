//! R-55 Local only: the server listens on 127.0.0.1.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;

use std::net::{IpAddr, Ipv4Addr};

use faihelpers::server::bind;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn listens_on_loopback() {
    let listener = bind(0).await.expect("bind");
    assert_eq!(listener.local_addr().unwrap().ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    let live = live(vec![]).await;
    assert_eq!(live.addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    live.shutdown().await;
}
