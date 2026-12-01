use std::sync::Arc;

use nlecloud_core::prelude::NleClient;

/// 共享应用状态（Rule of 4: 2 fields）
#[derive(Clone)]
pub struct AppState {
    pub client: NleClient,
    pub version: &'static str,
}

impl AppState {
    pub fn new(client: NleClient) -> Arc<Self> {
        Arc::new(Self {
            client,
            version: env!("CARGO_PKG_VERSION"),
        })
    }
}
