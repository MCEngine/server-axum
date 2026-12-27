//! The tables of each family.

/// The tables of one plugin.
pub struct ActivityTables {
    pub event: &'static str,
    pub audit: &'static str,
    pub stay: &'static str,
    pub first: &'static str,
    pub sample: &'static str,
    pub period: &'static str,
    pub state: &'static str,
    pub server: &'static str,
    pub server_type: &'static str,
    /// Whether a world belongs to a universe of a realm. MCMultiverse has only worlds.
    pub has_realms: bool,
}

/// A plugin that records its activity here.
pub trait ActivityFamily: Send + Sync + 'static {
    const ACTIVITY: &'static ActivityTables;
}
