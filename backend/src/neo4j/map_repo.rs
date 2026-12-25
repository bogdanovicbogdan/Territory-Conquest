use std::collections::{HashMap, HashSet};

use neo4rs::{Graph, query};
use redis::{AsyncCommands, aio::MultiplexedConnection};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        lobby::{MatchStateDto, PlayerProfile},
        map::{
            BuildResponse, BuildingDto, DemolishResponse, FieldDto, GameMapSnapshot, HexCoord,
            RegionDto,
        },
    },
    neo4j::seed::{LAKES, sync_field_edge_weights},
};

pub async fn get_connected_fields_for_player(
    graph: &Graph,
    player_id: &str,
) -> Result<HashSet<String>, AppError> {
    let mut res = graph
        .execute(
            query(
                "MATCH (p:Player {id: $playerId}) \
                 OPTIONAL MATCH (p)-[:CONTROLS]->(cap:Field:Capital) \
                 WITH p, collect(cap) AS capitals \
                 CALL { \
                   WITH p, capitals \
                   CALL apoc.path.subgraphNodes(capitals, { \
                     relationshipFilter: 'BORDERS', \
                     labelFilter: '+' + p.slot, \
                     optional: true \
                   }) YIELD node \
                   RETURN collect(DISTINCT node.id) AS connectedIds \
                 } \
                 RETURN connectedIds",
            )
            .param("playerId", player_id),
        )
        .await?;

    let mut set = HashSet::new();
    if let Some(row) = res.next().await? {
        let ids: Vec<String> = row.get("connectedIds").unwrap_or_default();
        for id in ids {
            set.insert(id);
        }
    }
    Ok(set)
}

pub async fn get_map_snapshot(
    graph: &Graph,
    redis: &mut MultiplexedConnection,
    match_state: MatchStateDto,
) -> Result<GameMapSnapshot, AppError> {
    let mut p_res = graph
        .execute(query(
            "MATCH (p:Player) RETURN p.id AS id, p.username AS username, p.color AS color, p.slot AS slot ORDER BY p.slot",
        ))
        .await?;
    let mut players = Vec::new();
    while let Some(row) = p_res.next().await? {
        players.push(PlayerProfile {
            id: row.get("id")?,
            username: row.get("username")?,
            color: row.get("color")?,
            slot: row.get("slot")?,
            ready: true,
        });
    }

    let mut connected_all: HashSet<String> = HashSet::new();
    let mut connected_by_player: HashMap<String, HashSet<String>> = HashMap::new();
    for p in &players {
        let conn_set = get_connected_fields_for_player(graph, &p.id).await?;
        for id in &conn_set {
            connected_all.insert(id.clone());
        }
        connected_by_player.insert(p.id.clone(), conn_set);
    }

    let mut f_res = graph
        .execute(query(
            "MATCH (f:Field)-[:IN_REGION]->(r:Region) \
             OPTIONAL MATCH (owner:Player)-[:CONTROLS]->(f) \
             OPTIONAL MATCH (f)-[:HAS_BUILDING]->(b:Building) \
             OPTIONAL MATCH (f)-[:BORDERS]->(nbr:Field) \
             RETURN f.id AS id, f.name AS name, toString(f.q) AS qStr, toString(f.r) AS rStr, \
                    r.id AS regionId, f.terrain AS terrain, f.terrain_cost AS terrainCost, \
                    f.troops AS troops, labels(f) AS labels, \
                    owner.id AS ownerId, owner.slot AS ownerSlot, owner.color AS ownerColor, owner.username AS ownerName, \
                    b.id AS bId, b.kind AS bKind, b.bonus AS bBonus, \
                    collect(DISTINCT nbr.id) AS neighbors \
             ORDER BY f.id",
        ))
        .await?;

    let mut fields = Vec::new();
    let mut field_owner_map: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
    let mut region_fields_map: HashMap<String, Vec<String>> = HashMap::new();

    while let Some(row) = f_res.next().await? {
        let id: String = row.get("id")?;
        let name: String = row.get("name")?;
        let q: i32 = row.get::<String>("qStr")?.parse().unwrap_or(0);
        let r: i32 = row.get::<String>("rStr")?.parse().unwrap_or(0);
        let region_id: String = row.get("regionId")?;
        let terrain: String = row.get("terrain")?;
        let terrain_cost: i64 = row.get("terrainCost")?;
        let troops: i64 = row.get("troops")?;
        let labels: Vec<String> = row.get("labels").unwrap_or_default();

        let owner_id: Option<String> = row.get("ownerId").ok();
        let owner_slot: Option<String> = row.get("ownerSlot").ok();
        let owner_color: Option<String> = row.get("ownerColor").ok();
        let owner_name: Option<String> = row.get("ownerName").ok();

        let building = match (
            row.get::<String>("bId").ok(),
            row.get::<String>("bKind").ok(),
            row.get::<f64>("bBonus").ok(),
        ) {
            (Some(bid), Some(bkind), Some(bbonus)) => Some(BuildingDto {
                id: bid,
                kind: bkind,
                bonus: bbonus,
            }),
            _ => None,
        };

        let mut neighbors: Vec<String> = row.get("neighbors").unwrap_or_default();
        neighbors.sort();

        let base_def = match terrain.as_str() {
            "mountain" => 1.30,
            "forest" => 1.15,
            _ => 1.0,
        };
        let fort_bonus = match building.as_ref().map(|b| b.kind.as_str()) {
            Some("fort") => 0.35,
            _ => 0.0,
        };

        let is_city = labels.iter().any(|l| l == "City");
        let is_capital = labels.iter().any(|l| l == "Capital");

        let shield_pttl: i64 = redis.pttl(format!("shield:field:{id}")).await?;
        let lock_pttl: i64 = redis.pttl(format!("lock:field:{id}")).await?;
        let isolated_seen: bool = redis.exists(format!("isolated:seen:{id}")).await?;
        let grace_pttl: i64 = redis.pttl(format!("grace:isolated:{id}")).await?;

        let is_connected = if owner_id.is_some() {
            connected_all.contains(&id)
        } else {
            false
        };
        let is_isolated = owner_id.is_some() && !is_connected;

        field_owner_map.insert(id.clone(), (owner_id.clone(), owner_slot.clone()));
        region_fields_map
            .entry(region_id.clone())
            .or_default()
            .push(id.clone());

        fields.push(FieldDto {
            id,
            name,
            q,
            r,
            region_id,
            terrain,
            terrain_cost,
            defense_multiplier: base_def + fort_bonus,
            troops,
            is_city,
            is_capital,
            owner_id,
            owner_slot,
            owner_color,
            owner_name,
            building,
            neighbors,
            shield_ttl_ms: if shield_pttl > 0 {
                Some(shield_pttl)
            } else {
                None
            },
            lock_ttl_ms: if lock_pttl > 0 { Some(lock_pttl) } else { None },
            is_connected,
            is_isolated: is_isolated || isolated_seen,
            grace_ttl_ms: if grace_pttl > 0 {
                Some(grace_pttl)
            } else {
                None
            },
        });
    }

    let mut r_res = graph
        .execute(query(
            "MATCH (r:Region) RETURN r.id AS id, r.name AS name, r.color AS color, r.bonus_supply AS bonus ORDER BY r.id",
        ))
        .await?;
    let mut regions = Vec::new();
    while let Some(row) = r_res.next().await? {
        let id: String = row.get("id")?;
        let name: String = row.get("name")?;
        let color: String = row.get("color")?;
        let bonus_supply: i64 = row.get("bonus")?;

        let rf_ids = region_fields_map.get(&id).cloned().unwrap_or_default();
        let total_fields = rf_ids.len();

        let mut owner_id: Option<String> = None;
        let mut owner_slot: Option<String> = None;
        let mut is_fully_controlled = false;

        if !rf_ids.is_empty() {
            if let Some((Some(first_oid), Some(first_slot))) = field_owner_map.get(&rf_ids[0]) {
                let all_owned = rf_ids.iter().all(|fid| {
                    field_owner_map.get(fid).and_then(|(oid, _)| oid.as_ref()) == Some(first_oid)
                });
                if all_owned {
                    let all_conn = connected_by_player
                        .get(first_oid)
                        .map(|s| rf_ids.iter().all(|fid| s.contains(fid)))
                        .unwrap_or(false);
                    if all_conn {
                        owner_id = Some(first_oid.clone());
                        owner_slot = Some(first_slot.clone());
                        is_fully_controlled = true;
                    }
                }
            }
        }

        regions.push(RegionDto {
            id,
            name,
            color,
            bonus_supply,
            owner_id,
            owner_slot,
            total_fields,
            is_fully_controlled,
        });
    }

    let mut l_res = graph
        .execute(query(
            "MATCH (l:Lake) RETURN toString(l.q) AS qStr, toString(l.r) AS rStr ORDER BY l.q, l.r",
        ))
        .await?;
    let mut lakes = Vec::new();
    while let Some(row) = l_res.next().await? {
        let q: i32 = row.get::<String>("qStr")?.parse().unwrap_or(0);
        let r: i32 = row.get::<String>("rStr")?.parse().unwrap_or(0);
        lakes.push(HexCoord { q, r });
    }
    if lakes.is_empty() {
        lakes = LAKES.to_vec();
    }

    Ok(GameMapSnapshot {
        match_state,
        players,
        regions,
        fields,
        lakes,
    })
}

pub async fn build_building(
    graph: &Graph,
    player_id: &str,
    field_id: &str,
    kind: &str,
) -> Result<BuildResponse, AppError> {
    let bonus = match kind {
        "factory" => 2.0_f64,
        "fort" => 0.35_f64,
        _ => {
            return Err(AppError::bad_request(
                "INVALID_BUILDING_KIND",
                "Objekat može biti samo 'factory' ili 'fort'.",
            ));
        }
    };

    let building_id = Uuid::new_v4().to_string();
    let mut res = graph
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(f:Field {id: $fieldId}) \
                 WHERE NOT f:City AND NOT (f)-[:HAS_BUILDING]->(:Building) AND f.troops >= 8 \
                 SET f.troops = f.troops - 8 \
                 CREATE (f)-[:HAS_BUILDING]->(b:Building { \
                   id: $buildingId, \
                   kind: $kind, \
                   bonus: $bonus, \
                   created_at: timestamp() \
                 }) \
                 RETURN f.troops AS troops, b.id AS bid",
            )
            .param("playerId", player_id)
            .param("fieldId", field_id)
            .param("buildingId", building_id.as_str())
            .param("kind", kind)
            .param("bonus", bonus),
        )
        .await?;

    if let Some(row) = res.next().await? {
        let troops: i64 = row.get("troops")?;
        let bid: String = row.get("bid")?;
        sync_field_edge_weights(graph, field_id).await?;
        return Ok(BuildResponse {
            field_id: field_id.to_string(),
            building: BuildingDto {
                id: bid,
                kind: kind.to_string(),
                bonus,
            },
            remaining_troops: troops,
        });
    }

    let mut check = graph
        .execute(
            query(
                "MATCH (f:Field {id: $fieldId}) \
                 OPTIONAL MATCH (owner:Player)-[:CONTROLS]->(f) \
                 OPTIONAL MATCH (f)-[:HAS_BUILDING]->(b:Building) \
                 RETURN f:City AS isCity, f.troops AS troops, owner.id AS ownerId, b.id AS bid",
            )
            .param("fieldId", field_id),
        )
        .await?;

    let row = check
        .next()
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Polje '{field_id}' nije pronađeno.")))?;

    let owner_id: Option<String> = row.get("ownerId").ok();
    if owner_id.as_deref() != Some(player_id) {
        return Err(AppError::bad_request(
            "NOT_OWNER",
            "Možeš graditi samo na sopstvenom polju.",
        ));
    }
    let is_city: bool = row.get("isCity").unwrap_or(false);
    if is_city {
        return Err(AppError::bad_request(
            "CANNOT_BUILD_ON_CITY",
            "Gradnja objekata nije dozvoljena na Gradu ili Prestonici.",
        ));
    }
    let existing_bid: Option<String> = row.get("bid").ok();
    if existing_bid.is_some() {
        return Err(AppError::bad_request(
            "BUILDING_EXISTS",
            "Na ovom polju već postoji objekat.",
        ));
    }
    let troops: i64 = row.get("troops").unwrap_or(0);
    if troops < 8 {
        return Err(AppError::bad_request(
            "INSUFFICIENT_TROOPS",
            format!("Potrebno je najmanje 8 trupa za gradnju (trenutno: {troops})."),
        ));
    }

    Err(AppError::bad_request(
        "BUILD_FAILED",
        "Gradnja nije uspela.",
    ))
}

pub async fn demolish_building(
    graph: &Graph,
    player_id: &str,
    field_id: &str,
) -> Result<DemolishResponse, AppError> {
    let mut res = graph
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(f:Field {id: $fieldId})-[:HAS_BUILDING]->(b:Building) \
                 WITH f, b, b.kind AS kind \
                 DETACH DELETE b \
                 SET f.troops = f.troops + 3 \
                 RETURN f.troops AS troops, kind",
            )
            .param("playerId", player_id)
            .param("fieldId", field_id),
        )
        .await?;

    if let Some(row) = res.next().await? {
        let troops: i64 = row.get("troops")?;
        let kind: String = row.get("kind")?;
        sync_field_edge_weights(graph, field_id).await?;
        return Ok(DemolishResponse {
            field_id: field_id.to_string(),
            removed_kind: kind,
            troops,
        });
    }

    Err(AppError::bad_request(
        "NO_BUILDING_OR_NOT_OWNER",
        "Na izabranom sopstvenom polju nema objekta za rušenje.",
    ))
}
