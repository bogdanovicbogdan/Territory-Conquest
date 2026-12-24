use std::collections::{HashMap, HashSet};

use neo4rs::{Graph, query};
use redis::{AsyncCommands, aio::MultiplexedConnection};

use crate::{
    error::AppError,
    models::{
        lobby::PlayerProfile,
        map::{GlobalLeaderboardEntry, LeaderboardResponse, MatchLeaderboardEntry},
    },
    redis::lobby_repo,
};

pub async fn set_field_shield(
    conn: &mut MultiplexedConnection,
    field_id: &str,
    ttl_sec: u64,
) -> Result<(), AppError> {
    conn.set_ex::<_, _, ()>(format!("shield:field:{field_id}"), "1", ttl_sec)
        .await?;
    Ok(())
}

pub async fn clear_field_isolation(
    conn: &mut MultiplexedConnection,
    field_id: &str,
) -> Result<(), AppError> {
    let _: () = conn
        .del(vec![
            format!("isolated:seen:{field_id}"),
            format!("grace:isolated:{field_id}"),
        ])
        .await?;
    Ok(())
}

pub async fn mark_field_isolated_if_new(
    conn: &mut MultiplexedConnection,
    field_id: &str,
) -> Result<bool, AppError> {
    let seen_key = format!("isolated:seen:{field_id}");
    let grace_key = format!("grace:isolated:{field_id}");
    let already_seen: bool = conn.exists(&seen_key).await?;
    if !already_seen {
        conn.set::<_, _, ()>(&seen_key, "1").await?;
        conn.set_ex::<_, _, ()>(&grace_key, "1", 30).await?;
    }
    let grace_active: bool = conn.exists(&grace_key).await?;
    Ok(grace_active)
}

pub async fn sync_isolation_markers(
    conn: &mut MultiplexedConnection,
    owned_connected: &HashSet<String>,
    owned_all: &HashSet<String>,
) -> Result<(), AppError> {
    for fid in owned_all {
        if owned_connected.contains(fid) {
            clear_field_isolation(conn, fid).await?;
        } else {
            let _ = mark_field_isolated_if_new(conn, fid).await?;
        }
    }
    Ok(())
}

pub async fn set_match_leaderboard_counts(
    conn: &mut MultiplexedConnection,
    counts: &[(String, i64)],
) -> Result<(), AppError> {
    let _: () = conn.del("lb:match:fields").await?;
    for (player_id, count) in counts {
        let _: () = conn.zadd("lb:match:fields", player_id, *count).await?;
    }
    Ok(())
}

pub async fn increment_global_capitals(
    conn: &mut MultiplexedConnection,
    username: &str,
) -> Result<(), AppError> {
    let _: () = conn.zincr("lb:global:capitals", username, 1_i64).await?;
    Ok(())
}

pub async fn get_leaderboards(
    conn: &mut MultiplexedConnection,
    neo4j: &Graph,
) -> Result<LeaderboardResponse, AppError> {
    let players = lobby_repo::list_players(conn).await?;
    let mut player_map: HashMap<String, PlayerProfile> =
        players.into_iter().map(|p| (p.id.clone(), p)).collect();

    if player_map.is_empty() {
        let mut p_res = neo4j
            .execute(query(
                "MATCH (p:Player) RETURN p.id AS id, p.username AS username, p.color AS color, p.slot AS slot",
            ))
            .await?;
        while let Some(row) = p_res.next().await? {
            let p = PlayerProfile {
                id: row.get("id")?,
                username: row.get("username")?,
                color: row.get("color")?,
                slot: row.get("slot")?,
                ready: true,
            };
            player_map.insert(p.id.clone(), p);
        }
    }

    let match_raw: Vec<(String, f64)> = conn.zrevrange_withscores("lb:match:fields", 0, -1).await?;
    let mut match_fields = Vec::new();
    for (pid, score) in match_raw {
        if let Some(p) = player_map.get(&pid) {
            match_fields.push(MatchLeaderboardEntry {
                player_id: pid,
                username: p.username.clone(),
                color: p.color.clone(),
                slot: p.slot.clone(),
                fields_count: score.round() as i64,
            });
        }
    }

    let global_raw: Vec<(String, f64)> = conn
        .zrevrange_withscores("lb:global:capitals", 0, 19)
        .await?;
    let global_capitals = global_raw
        .into_iter()
        .map(|(username, score)| GlobalLeaderboardEntry {
            username,
            capitals_captured: score.round() as i64,
        })
        .collect();

    Ok(LeaderboardResponse {
        match_fields,
        global_capitals,
    })
}
