use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use crate::{
    auth::{Accounts, Sessions, Throttle, Tokens},
    config::Config,
    db::Db,
    error::Result,
    events::Events,
    map::Tickets,
};

pub type AppState = Arc<App>;

/// Everything request handlers share.
pub struct App {
    pub config: Config,
    pub db: Db,
    pub events: Events,
    pub accounts: Accounts,
    pub sessions: Sessions,
    pub tokens: Tokens,
    pub throttle: Throttle,
    pub scans: Tickets,
    /// Cancelled when the server starts shutting down.
    pub shutdown: CancellationToken,
}

impl App {
    pub async fn new(config: Config) -> Result<AppState> {
        let db = Db::open(&config.database_path()).await?;
        Ok(Arc::new(Self {
            accounts: Accounts::new(db.clone(), config.setup_code.clone()),
            sessions: Sessions::new(db.clone()),
            tokens: Tokens::new(db.clone()),
            throttle: Throttle::default(),
            scans: Tickets::default(),
            events: Events::default(),
            shutdown: CancellationToken::new(),
            db,
            config,
        }))
    }
}
