use std::collections::HashSet;

use neo4rs::{Graph, query};

use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct SupplyFieldInfo {
    pub field_id: String,
    pub is_capital: bool,
    pub is_city: bool,
    pub has_factory: bool,
    pub is_connected: bool,
}

pub async fn find_transport_path(
    graph: &Graph,
    player_id: &str,
    from_id: &str,
    to_id: &str,
) -> Result<Option<(Vec<String>, f64)>, AppError> {
    let mut res = graph
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(start:Field {id: $fromId}), \
                       (p)-[:CONTROLS]->(end:Field {id: $toId}) \
                 WHERE start.id <> end.id \
                 CALL apoc.algo.dijkstra(start, end, 'BORDERS>', 'cost_' + p.slot) YIELD path, weight \
                 WHERE weight < 1000000.0 AND all(n IN nodes(path) WHERE p.slot IN labels(n)) \
                 RETURN [n IN nodes(path) | n.id] AS fieldIds, weight AS totalCost",
            )
            .param("playerId", player_id)
            .param("fromId", from_id)
            .param("toId", to_id),
        )
        .await?;

    if let Some(row) = res.next().await? {
        let field_ids: Vec<String> = row.get("fieldIds").unwrap_or_default();
        let total_cost: f64 = row.get("totalCost").unwrap_or(0.0);
        if !field_ids.is_empty() {
            return Ok(Some((field_ids, total_cost)));
        }
    }
    Ok(None)
}

pub async fn find_tactical_attack_path(
    graph: &Graph,
    player_id: &str,
    from_id: &str,
    to_id: &str,
) -> Result<Option<(Vec<String>, f64)>, AppError> {
    let mut res = graph
        .execute(
            query(
                "MATCH (p:Player {id: $playerId})-[:CONTROLS]->(start:Field {id: $fromId}), \
                       (end:Field {id: $toId}) \
                 WHERE start.id <> end.id \
                 CALL apoc.algo.dijkstra(start, end, 'BORDERS>', 'tac_' + p.slot) YIELD path, weight \
                 RETURN [n IN nodes(path) | n.id] AS fieldIds, weight AS totalCost",
            )
            .param("playerId", player_id)
            .param("fromId", from_id)
            .param("toId", to_id),
        )
        .await?;

    if let Some(row) = res.next().await? {
        let field_ids: Vec<String> = row.get("fieldIds").unwrap_or_default();
        let total_cost: f64 = row.get("totalCost").unwrap_or(0.0);
        if !field_ids.is_empty() {
            return Ok(Some((field_ids, total_cost)));
        }
    }
    Ok(None)
}

pub async fn get_player_supply_nodes(
    graph: &Graph,
    player_id: &str,
) -> Result<Vec<SupplyFieldInfo>, AppError> {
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
                   RETURN collect(DISTINCT node) AS connectedFields \
                 } \
                 MATCH (p)-[:CONTROLS]->(allF:Field) \
                 OPTIONAL MATCH (allF)-[:HAS_BUILDING]->(b:Building) \
                 RETURN allF.id AS fieldId, \
                        labels(allF) AS labels, \
                        b.kind AS buildingKind, \
                        (allF IN connectedFields) AS isConnected",
            )
            .param("playerId", player_id),
        )
        .await?;

    let mut list = Vec::new();
    while let Some(row) = res.next().await? {
        let field_id: String = row.get("fieldId")?;
        let labels: Vec<String> = row.get("labels").unwrap_or_default();
        let building_kind: Option<String> = row.get("buildingKind").ok();
        let is_connected: bool = row.get("isConnected").unwrap_or(false);

        list.push(SupplyFieldInfo {
            field_id,
            is_capital: labels.iter().any(|l| l == "Capital"),
            is_city: labels.iter().any(|l| l == "City"),
            has_factory: building_kind.as_deref() == Some("factory"),
            is_connected,
        });
    }
    Ok(list)
}

pub async fn get_player_completed_regions_bonus(
    graph: &Graph,
    player_id: &str,
    connected_ids: &HashSet<String>,
) -> Result<i64, AppError> {
    let mut res = graph
        .execute(
            query(
                "MATCH (p:Player {id: $playerId}) \
                 MATCH (r:Region)<-[:IN_REGION]-(f:Field) \
                 WITH p, r, collect(f) AS regionFields \
                 WHERE all(field IN regionFields WHERE (p)-[:CONTROLS]->(field)) \
                 RETURN r.bonus_supply AS bonus, [field IN regionFields | field.id] AS fieldIds",
            )
            .param("playerId", player_id),
        )
        .await?;

    let mut total_bonus = 0_i64;
    while let Some(row) = res.next().await? {
        let bonus: i64 = row.get("bonus").unwrap_or(0);
        let field_ids: Vec<String> = row.get("fieldIds").unwrap_or_default();
        if !field_ids.is_empty() && field_ids.iter().all(|id| connected_ids.contains(id)) {
            total_bonus += bonus;
        }
    }
    Ok(total_bonus)
}
