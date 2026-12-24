//! Which instances count as running, and where a world that nobody has loaded goes.

use super::registry::Instance;
use crate::util::clock::Timestamp;

/// An instance whose last heartbeat is this old is gone.
const HEARTBEAT_STALE_MS: i64 = 30_000;

/// An instance runs when it beat after this moment.
pub fn stale_since(now: Timestamp) -> Timestamp {
    now.plus_millis(-HEARTBEAT_STALE_MS)
}

/// The running instance with room and the fewest worlds. Between equals the lowest id, so
/// that everybody who asks is sent to the same one.
pub fn pick_instance(instances: Vec<Instance>, now: Timestamp) -> Option<Instance> {
    let has_room =
        |instance: &Instance| instance.heartbeat_at > stale_since(now) && instance.loaded_worlds < instance.max_worlds;
    let rank = |a: &Instance, b: &Instance| (a.loaded_worlds, &a.server_id).cmp(&(b.loaded_worlds, &b.server_id));
    instances.into_iter().filter(has_room).min_by(rank)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_running_instance_with_room_and_the_fewest_worlds() {
        let now = Timestamp::parse("2026-01-01T00:00:00Z").unwrap();
        let instance = |server_id: &str, heartbeat_at, max_worlds, loaded_worlds| Instance {
            server_id: server_id.to_owned(),
            name: String::new(),
            host: String::new(),
            port: 1,
            max_worlds,
            heartbeat_at,
            loaded_worlds,
        };
        let instances = vec![
            instance("d", now, 5, 2),
            instance("b", now, 1, 1),
            instance("a", now.plus_seconds(-30), 5, 0),
            instance("c", now, 5, 2),
        ];
        assert_eq!(pick_instance(instances, now).unwrap().server_id, "c");
        assert!(pick_instance(Vec::new(), now).is_none());
    }
}
