//! Who may write what a world holds.

use super::sessions;
use crate::db::{self, Db};
use crate::error::{Error, Result};
use crate::modules::central::http::AccountKey;
use crate::modules::central::mcrealm::leases;
use crate::util::clock::Timestamp;

/// The account type whose session is the lock of a world, with the id of the world as UUID.
const WORLD: &str = "world";

/// How a plugin decides which server has a world.
#[derive(Clone, Copy)]
pub enum WorldGuard {
    /// MCMultiverse: the server that holds the session of the world.
    Session,
    /// MCRealm: the instance the lease of the world names.
    Lease,
}

/// The server that wants to write.
pub struct WorldWriter {
    pub guard: WorldGuard,
    pub server_id: Option<String>,
}

impl WorldWriter {
    /// Whether the server has the world. Run it in the transaction of the
    /// write: it locks the row that names the server, so nobody takes the world before the
    /// write is done.
    ///
    /// A lease that expired still counts while it names the server, because then no other
    /// had the world. A server without instances names nobody. It may write as long as no
    /// instance has the world.
    pub async fn has(&self, tx: &Db, world_id: &str, now: Timestamp) -> Result<bool, db::Error> {
        let server_id = self.server_id.as_deref();
        Ok(match (self.guard, server_id) {
            (WorldGuard::Session, Some(server_id)) => {
                let world = AccountKey { account_type: WORLD.to_owned(), account_uuid: world_id.to_owned() };
                sessions::renew(tx, &world, server_id, now).await?.is_some()
            }
            (WorldGuard::Session, None) => false,
            (WorldGuard::Lease, Some(server_id)) => leases::lock(tx, world_id, server_id).await?,
            (WorldGuard::Lease, None) => leases::locate(tx, world_id, now).await?.is_none(),
        })
    }

    /// Answers 409 to a server that does not have the world.
    pub async fn require(&self, tx: &Db, world_id: &str, now: Timestamp) -> Result<()> {
        if self.has(tx, world_id, now).await? {
            return Ok(());
        }
        Err(match self.guard {
            WorldGuard::Session => sessions::session_lost(),
            WorldGuard::Lease => {
                Error::conflict("world_leased_elsewhere", "This instance does not have the lease of this world.")
            }
        })
    }
}
