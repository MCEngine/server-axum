//! What every service works with.

use std::ops::Deref;
use std::sync::Arc;

use crate::config::Config;
use crate::db::{self, Db};
use crate::modules::auth;
use crate::modules::central::CentralGuard;
use crate::storage::{DiskStorage, Storage};
use crate::util::clock::{Clock, SystemClock, Timestamp};
use crate::util::logger::Logger;
use crate::util::net::{Internet, SystemInternet};
use crate::util::rate_limit::WindowLimiter;

/// The configuration and the outside world: the database, the storage, the clock and the
/// network. Cloning is cheap. A test builds one with stand-ins.
#[derive(Clone)]
pub struct AppState(Arc<Resources>);

pub struct Resources {
    pub config: Config,
    pub logger: Logger,
    pub clock: Arc<dyn Clock>,
    pub db: Db,
    pub storage: Arc<dyn Storage>,
    pub internet: Arc<dyn Internet>,
    pub central: CentralGuard,
    pub sign_ins: WindowLimiter,
}

impl AppState {
    pub fn new(
        config: Config,
        logger: Logger,
        clock: Arc<dyn Clock>,
        db: Db,
        storage: Arc<dyn Storage>,
        internet: Arc<dyn Internet>,
    ) -> Self {
        let central = CentralGuard::new(&config, clock.now());
        let sign_ins = WindowLimiter::new(auth::SIGN_INS_PER_MINUTE, 60_000);
        Self(Arc::new(Resources { config, logger, clock, db, storage, internet, central, sign_ins }))
    }

    /// The state of a deployment, with its database migrated.
    pub async fn open(config: Config, logger: Logger) -> Result<Self, String> {
        let db = Db::open(&config).map_err(|error| error.to_string())?;
        let applied = db::migrate_to_latest(&db).await?;
        if !applied.is_empty() {
            logger.info("migrations applied", serde_json::json!({ "migrations": applied }));
        }
        let storage = Arc::new(DiskStorage::new(&config.storage_dir));
        let internet = Arc::new(SystemInternet::new().map_err(|error| error.to_string())?);
        Ok(Self::new(config, logger, Arc::new(SystemClock), db, storage, internet))
    }

    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }
}

impl Deref for AppState {
    type Target = Resources;

    fn deref(&self) -> &Resources {
        &self.0
    }
}
