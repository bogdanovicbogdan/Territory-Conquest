use redis::aio::MultiplexedConnection;

use crate::error::AppError;

const ACQUIRE_BATTLE_LOCK_SCRIPT: &str = r#"
-- KEYS[1] = shield:field:<to_id>
-- KEYS[2] = lock:field:<to_id>
-- KEYS[3] = shield:field:<from_id>
-- KEYS[4] = lock:field:<from_id>
-- ARGV[1] = battle_id
-- ARGV[2] = duration_ms

if redis.call('EXISTS', KEYS[4]) == 1 then
    local ttl = redis.call('PTTL', KEYS[4])
    return {0, 'SOURCE_UNDER_ATTACK', ttl, 0}
end

if redis.call('EXISTS', KEYS[1]) == 1 then
    local ttl = redis.call('PTTL', KEYS[1])
    return {0, 'SHIELD_ACTIVE', ttl, 0}
end

if redis.call('EXISTS', KEYS[2]) == 1 then
    local ttl = redis.call('PTTL', KEYS[2])
    return {0, 'BATTLE_IN_PROGRESS', ttl, 0}
end

redis.call('SET', KEYS[2], ARGV[1], 'NX', 'PX', tonumber(ARGV[2]))
local broke_shield = redis.call('DEL', KEYS[3])
return {1, 'OK', tonumber(ARGV[2]), broke_shield}
"#;

const RELEASE_BATTLE_LOCK_SCRIPT: &str = r#"
-- KEYS[1] = lock:field:<to_id>
-- ARGV[1] = battle_id
if redis.call('GET', KEYS[1]) == ARGV[1] then
    return redis.call('DEL', KEYS[1])
end
return 0
"#;

#[derive(Debug)]
pub struct LockAcquireResult {
    pub acquired: bool,
    pub code: String,
    pub ttl_ms: i64,
    pub broke_shield: bool,
}

pub async fn acquire_battle_lock(
    conn: &mut MultiplexedConnection,
    from_id: &str,
    to_id: &str,
    battle_id: &str,
    duration_ms: u64,
) -> Result<LockAcquireResult, AppError> {
    let script = redis::Script::new(ACQUIRE_BATTLE_LOCK_SCRIPT);
    let (ok, code, ttl_ms, broke_shield): (i32, String, i64, i32) = script
        .key(format!("shield:field:{to_id}"))
        .key(format!("lock:field:{to_id}"))
        .key(format!("shield:field:{from_id}"))
        .key(format!("lock:field:{from_id}"))
        .arg(battle_id)
        .arg(duration_ms as i64)
        .invoke_async(conn)
        .await?;

    Ok(LockAcquireResult {
        acquired: ok == 1,
        code,
        ttl_ms,
        broke_shield: broke_shield > 0,
    })
}

pub async fn release_battle_lock(
    conn: &mut MultiplexedConnection,
    to_id: &str,
    battle_id: &str,
) -> Result<bool, AppError> {
    let script = redis::Script::new(RELEASE_BATTLE_LOCK_SCRIPT);
    let deleted: i32 = script
        .key(format!("lock:field:{to_id}"))
        .arg(battle_id)
        .invoke_async(conn)
        .await?;
    Ok(deleted > 0)
}
