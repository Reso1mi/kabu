use kabu_core::market::{PoolClass, PoolId};

#[derive(Clone, Debug)]
pub enum LoomTask {
    FetchAndAddPools(Vec<(PoolId, PoolClass)>),
}
