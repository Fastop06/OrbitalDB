use thiserror::Error;

#[derive(Error, Debug)]
pub enum OrbitalError {
    #[error("database not initialized")]
    NotInitialized,

    #[error("database already initialized")]
    AlreadyInitialized,

    #[error("zone not found: {0}")]
    ZoneNotFound(String),

    #[error("zone already exists: {0}")]
    ZoneExists(String),

    #[error("no route found to target zone")]
    NoRouteFound,

    #[error("spatial overflow in zone: {0}")]
    SpatialOverflow(String),

    #[error("chain read failed at coordinate")]
    ChainBroken,

    #[error("invalid token or password")]
    AccessDenied,

    #[error("storage error: {0}")]
    Storage(String),

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("invalid configuration: {0}")]
    Config(String),

    #[error("internal error: {0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, OrbitalError>;
