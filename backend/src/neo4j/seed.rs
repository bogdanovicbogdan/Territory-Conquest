use std::collections::HashMap;

use neo4rs::{Graph, query};

use crate::{
    error::AppError,
    models::{
        lobby::{GamePreset, PlayerProfile},
        map::HexCoord,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    Plain,
    Forest,
    Mountain,
}

impl Terrain {
    pub fn as_str(self) -> &'static str {
        match self {
            Terrain::Plain => "plain",
            Terrain::Forest => "forest",
            Terrain::Mountain => "mountain",
        }
    }

    pub fn cost(self) -> i64 {
        match self {
            Terrain::Plain => 1,
            Terrain::Forest => 2,
            Terrain::Mountain => 3,
        }
    }

    pub fn defense_multiplier(self) -> f64 {
        match self {
            Terrain::Plain => 1.0,
            Terrain::Forest => 1.15,
            Terrain::Mountain => 1.30,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RegionSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub color: &'static str,
    pub bonus_supply: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub q: i32,
    pub r: i32,
    pub region_id: &'static str,
    pub terrain: Terrain,
    pub is_city: bool,
    pub base_neutral_troops: i64,
    pub spawn_corner: Option<usize>,
    pub starter_for: Option<(usize, bool)>,
}

pub const REGIONS: [RegionSpec; 5] = [
    RegionSpec {
        id: "R1",
        name: "Severozapadna Ravnica",
        color: "#38bdf8",
        bonus_supply: 3,
    },
    RegionSpec {
        id: "R2",
        name: "Severoistočni Greben",
        color: "#f59e0b",
        bonus_supply: 3,
    },
    RegionSpec {
        id: "R3",
        name: "Jugozapadna Delta",
        color: "#10b981",
        bonus_supply: 3,
    },
    RegionSpec {
        id: "R4",
        name: "Jugoistočna Ravnica",
        color: "#f43f5e",
        bonus_supply: 3,
    },
    RegionSpec {
        id: "R5",
        name: "Centralna Kotlina",
        color: "#a855f7",
        bonus_supply: 4,
    },
];

pub const LAKES: [HexCoord; 6] = [
    HexCoord { q: 0, r: -2 },
    HexCoord { q: 1, r: -2 },
    HexCoord { q: 2, r: 0 },
    HexCoord { q: 0, r: 2 },
    HexCoord { q: -1, r: 2 },
    HexCoord { q: -2, r: 0 },
];

pub const HEX_DIRS: [(i32, i32); 6] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)];

pub const FIELDS: [FieldSpec; 43] = [
    // R1 - Severozapadna Ravnica (Spawn Corner 0)
    FieldSpec {
        id: "r1_cap",
        name: "Severni Bastion",
        q: -2,
        r: -2,
        region_id: "R1",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: Some(0),
        starter_for: None,
    },
    FieldSpec {
        id: "r1_f1",
        name: "Zapadno Polje",
        q: -3,
        r: -1,
        region_id: "R1",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((0, true)),
    },
    FieldSpec {
        id: "r1_f2",
        name: "Borova Šuma",
        q: -1,
        r: -2,
        region_id: "R1",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((0, false)),
    },
    FieldSpec {
        id: "r1_city",
        name: "Severna Luka",
        q: -1,
        r: -3,
        region_id: "R1",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r1_f3",
        name: "Vetrobrani",
        q: -2,
        r: -3,
        region_id: "R1",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r1_f4",
        name: "Severni Most Z",
        q: 0,
        r: -3,
        region_id: "R1",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r1_f5",
        name: "Ravna Dolina",
        q: -2,
        r: -1,
        region_id: "R1",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r1_f6",
        name: "Zeleni Gaj",
        q: -3,
        r: 0,
        region_id: "R1",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r1_f7",
        name: "Severni Prevoj",
        q: -1,
        r: -1,
        region_id: "R1",
        terrain: Terrain::Mountain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    // R4 - Jugoistočna Ravnica (Mirror of R1, Spawn Corner 1)
    FieldSpec {
        id: "r4_cap",
        name: "Južni Bastion",
        q: 2,
        r: 2,
        region_id: "R4",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: Some(1),
        starter_for: None,
    },
    FieldSpec {
        id: "r4_f1",
        name: "Istočno Polje",
        q: 3,
        r: 1,
        region_id: "R4",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((1, true)),
    },
    FieldSpec {
        id: "r4_f2",
        name: "Hrastova Šuma",
        q: 1,
        r: 2,
        region_id: "R4",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((1, false)),
    },
    FieldSpec {
        id: "r4_city",
        name: "Južna Luka",
        q: 1,
        r: 3,
        region_id: "R4",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r4_f3",
        name: "Sunčani Breg",
        q: 2,
        r: 3,
        region_id: "R4",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r4_f4",
        name: "Južni Most I",
        q: 0,
        r: 3,
        region_id: "R4",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r4_f5",
        name: "Donja Dolina",
        q: 2,
        r: 1,
        region_id: "R4",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r4_f6",
        name: "Svetli Gaj",
        q: 3,
        r: 0,
        region_id: "R4",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r4_f7",
        name: "Južni Prevoj",
        q: 1,
        r: 1,
        region_id: "R4",
        terrain: Terrain::Mountain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    // R2 - Severoistočni Greben (Spawn Corner 2)
    FieldSpec {
        id: "r2_cap",
        name: "Orlovska Tvrđava",
        q: 4,
        r: -2,
        region_id: "R2",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: Some(2),
        starter_for: None,
    },
    FieldSpec {
        id: "r2_f1",
        name: "Visoravan",
        q: 3,
        r: -2,
        region_id: "R2",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((2, true)),
    },
    FieldSpec {
        id: "r2_f2",
        name: "Četinarska Šuma",
        q: 3,
        r: -1,
        region_id: "R2",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((2, false)),
    },
    FieldSpec {
        id: "r2_city",
        name: "Istočni Grad",
        q: 2,
        r: -3,
        region_id: "R2",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r2_f3",
        name: "Kamena Ravnica",
        q: 3,
        r: -3,
        region_id: "R2",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r2_f4",
        name: "Severni Most I",
        q: 1,
        r: -3,
        region_id: "R2",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r2_f5",
        name: "Tamni Lug",
        q: 2,
        r: -2,
        region_id: "R2",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r2_f6",
        name: "Istočna Stepa",
        q: 4,
        r: -1,
        region_id: "R2",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r2_f7",
        name: "Istočni Klanac",
        q: 2,
        r: -1,
        region_id: "R2",
        terrain: Terrain::Mountain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    // R3 - Jugozapadna Delta (Mirror of R2, Spawn Corner 3)
    FieldSpec {
        id: "r3_cap",
        name: "Rečna Tvrđava",
        q: -4,
        r: 2,
        region_id: "R3",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: Some(3),
        starter_for: None,
    },
    FieldSpec {
        id: "r3_f1",
        name: "Rečna Terasa",
        q: -3,
        r: 2,
        region_id: "R3",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((3, true)),
    },
    FieldSpec {
        id: "r3_f2",
        name: "Vrbov Gaj",
        q: -3,
        r: 1,
        region_id: "R3",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: Some((3, false)),
    },
    FieldSpec {
        id: "r3_city",
        name: "Zapadni Grad",
        q: -2,
        r: 3,
        region_id: "R3",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 4,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r3_f3",
        name: "Močvarna Ravnica",
        q: -3,
        r: 3,
        region_id: "R3",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r3_f4",
        name: "Južni Most Z",
        q: -1,
        r: 3,
        region_id: "R3",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r3_f5",
        name: "Magloviti Lug",
        q: -2,
        r: 2,
        region_id: "R3",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r3_f6",
        name: "Zapadna Stepa",
        q: -4,
        r: 1,
        region_id: "R3",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r3_f7",
        name: "Zapadni Klanac",
        q: -2,
        r: 1,
        region_id: "R3",
        terrain: Terrain::Mountain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    // R5 - Centralna Kotlina
    FieldSpec {
        id: "r5_citadel",
        name: "Centralna Citadela",
        q: 0,
        r: 0,
        region_id: "R5",
        terrain: Terrain::Plain,
        is_city: true,
        base_neutral_troops: 5,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r5_e",
        name: "Istočni Prilaz",
        q: 1,
        r: 0,
        region_id: "R5",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r5_w",
        name: "Zapadni Prilaz",
        q: -1,
        r: 0,
        region_id: "R5",
        terrain: Terrain::Plain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r5_s",
        name: "Južni Šumar",
        q: 0,
        r: 1,
        region_id: "R5",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r5_n",
        name: "Severni Šumar",
        q: 0,
        r: -1,
        region_id: "R5",
        terrain: Terrain::Forest,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r5_ne",
        name: "Severoistočni Vrh",
        q: 1,
        r: -1,
        region_id: "R5",
        terrain: Terrain::Mountain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
    FieldSpec {
        id: "r5_sw",
        name: "Jugozapadni Vrh",
        q: -1,
        r: 1,
        region_id: "R5",
        terrain: Terrain::Mountain,
        is_city: false,
        base_neutral_troops: 0,
        spawn_corner: None,
        starter_for: None,
    },
];

pub fn build_border_pairs() -> Vec<(&'static str, &'static str)> {
    let mut coord_map: HashMap<(i32, i32), &'static str> = HashMap::new();
    for f in FIELDS {
        coord_map.insert((f.q, f.r), f.id);
    }
    let mut pairs = Vec::new();
    for f in FIELDS {
        for (dq, dr) in HEX_DIRS {
            if let Some(&neighbor_id) = coord_map.get(&(f.q + dq, f.r + dr)) {
                pairs.push((f.id, neighbor_id));
            }
        }
    }
    pairs
}

pub async fn ensure_map_topology(graph: &Graph) -> Result<(), AppError> {
    let _ = graph
        .run(query(
            "CREATE CONSTRAINT field_id_unique IF NOT EXISTS FOR (f:Field) REQUIRE f.id IS UNIQUE",
        ))
        .await;
    let _ = graph
        .run(query(
            "CREATE CONSTRAINT region_id_unique IF NOT EXISTS FOR (r:Region) REQUIRE r.id IS UNIQUE",
        ))
        .await;
    let _ = graph
        .run(query(
            "CREATE CONSTRAINT player_id_unique IF NOT EXISTS FOR (p:Player) REQUIRE p.id IS UNIQUE",
        ))
        .await;

    let mut existing_res = graph
        .execute(query(
            "MATCH (f:Field) WHERE f.base_neutral_troops IS NOT NULL RETURN count(f) AS cnt",
        ))
        .await?;
    let existing_count: i64 = match existing_res.next().await? {
        Some(row) => row.get("cnt").unwrap_or(0),
        None => 0,
    };

    if existing_count > 0 {
        let mut lake_res = graph
            .execute(query("MATCH (l:Lake) RETURN count(l) AS cnt"))
            .await?;
        let lake_count: i64 = match lake_res.next().await? {
            Some(row) => row.get("cnt").unwrap_or(0),
            None => 0,
        };
        if lake_count == 0 {
            for lake in LAKES {
                graph
                    .run(
                        query("CREATE (:Lake {q: $q, r: $r})")
                            .param("q", lake.q as i64)
                            .param("r", lake.r as i64),
                    )
                    .await?;
            }
        }
        return Ok(());
    }

    graph
        .run(query(
            "MATCH (n) WHERE n:Field OR n:Region OR n:Player OR n:Building OR n:Lake DETACH DELETE n",
        ))
        .await?;

    for r in REGIONS {
        graph
            .run(
                query(
                    "CREATE (:Region {id: $id, name: $name, color: $color, bonus_supply: $bonus})",
                )
                .param("id", r.id)
                .param("name", r.name)
                .param("color", r.color)
                .param("bonus", r.bonus_supply),
            )
            .await?;
    }

    for lake in LAKES {
        graph
            .run(
                query("CREATE (:Lake {q: $q, r: $r})")
                    .param("q", lake.q as i64)
                    .param("r", lake.r as i64),
            )
            .await?;
    }

    for f in FIELDS {
        let spawn_corner = f.spawn_corner.map(|c| c as i64).unwrap_or(-1);
        let (starter_corner, starter_primary) = match f.starter_for {
            Some((c, is_primary)) => (c as i64, is_primary),
            None => (-1, false),
        };

        let cypher = "\
            MATCH (reg:Region {id: $regionId}) \
            CREATE (f:Field:Neutral { \
                id: $id, name: $name, q: $q, r: $r, \
                terrain: $terrain, terrain_cost: $terrainCost, \
                base_neutral_troops: $baseNeutralTroops, \
                troops: $baseNeutralTroops \
            })-[:IN_REGION]->(reg) \
            FOREACH (_ IN CASE WHEN $isCity THEN [1] ELSE [] END | SET f:City) \
            FOREACH (_ IN CASE WHEN $spawnCorner >= 0 THEN [1] ELSE [] END | SET f.spawn_corner = $spawnCorner) \
            FOREACH (_ IN CASE WHEN $starterCorner >= 0 THEN [1] ELSE [] END | SET f.starter_corner = $starterCorner, f.starter_primary = $starterPrimary)";

        graph
            .run(
                query(cypher)
                    .param("regionId", f.region_id)
                    .param("id", f.id)
                    .param("name", f.name)
                    .param("q", f.q as i64)
                    .param("r", f.r as i64)
                    .param("terrain", f.terrain.as_str())
                    .param("terrainCost", f.terrain.cost())
                    .param("baseNeutralTroops", f.base_neutral_troops)
                    .param("isCity", f.is_city)
                    .param("spawnCorner", spawn_corner)
                    .param("starterCorner", starter_corner)
                    .param("starterPrimary", starter_primary),
            )
            .await?;
    }

    let pairs = build_border_pairs();
    let pairs_cypher_list: Vec<HashMap<&'static str, &'static str>> = pairs
        .into_iter()
        .map(|(from, to)| {
            let mut m = HashMap::new();
            m.insert("from", from);
            m.insert("to", to);
            m
        })
        .collect();

    graph
        .run(
            query(
                "UNWIND $pairs AS pair \
                 MATCH (a:Field {id: pair.from}), (b:Field {id: pair.to}) \
                 CREATE (a)-[:BORDERS {cost: toFloat(b.terrain_cost)}]->(b)",
            )
            .param("pairs", pairs_cypher_list),
        )
        .await?;

    sync_all_edge_weights(graph).await?;

    Ok(())
}

pub async fn reset_match_state(graph: &Graph) -> Result<(), AppError> {
    ensure_map_topology(graph).await?;

    graph
        .run(query(
            "MATCH (n) WHERE n:Player OR n:Building DETACH DELETE n",
        ))
        .await?;

    graph
        .run(query(
            "MATCH (f:Field) \
             REMOVE f:Capital:P1:P2:P3:P4 \
             SET f:Neutral, f.troops = coalesce(f.base_neutral_troops, 0)",
        ))
        .await?;

    sync_all_edge_weights(graph).await?;

    Ok(())
}

pub async fn seed_match(
    graph: &Graph,
    players: &[PlayerProfile],
    preset: &GamePreset,
) -> Result<(), AppError> {
    reset_match_state(graph).await?;

    let primary_starter_troops = (preset.starting_troops - 4).max(8);
    let secondary_starter_troops = 4_i64;

    for (corner, p) in players.iter().enumerate() {
        graph
            .run(
                query(
                    "CREATE (:Player {id: $id, username: $username, color: $color, slot: $slot})",
                )
                .param("id", p.id.as_str())
                .param("username", p.username.as_str())
                .param("color", p.color.as_str())
                .param("slot", p.slot.as_str()),
            )
            .await?;

        graph
            .run(
                query(
                    "MATCH (p:Player {id: $playerId}) \
                     MATCH (f:Field) \
                     WHERE f.spawn_corner = $corner OR f.starter_corner = $corner \
                     REMOVE f:Neutral:P1:P2:P3:P4:Capital \
                     SET f.troops = CASE \
                         WHEN f.spawn_corner = $corner THEN $capitalTroops \
                         WHEN coalesce(f.starter_primary, false) THEN $primaryTroops \
                         ELSE $secondaryTroops \
                     END \
                     FOREACH (_ IN CASE WHEN f.spawn_corner = $corner THEN [1] ELSE [] END | SET f:Capital) \
                     FOREACH (_ IN CASE WHEN $slot = 'P1' THEN [1] ELSE [] END | SET f:P1) \
                     FOREACH (_ IN CASE WHEN $slot = 'P2' THEN [1] ELSE [] END | SET f:P2) \
                     FOREACH (_ IN CASE WHEN $slot = 'P3' THEN [1] ELSE [] END | SET f:P3) \
                     FOREACH (_ IN CASE WHEN $slot = 'P4' THEN [1] ELSE [] END | SET f:P4) \
                     CREATE (p)-[:CONTROLS {captured_at: timestamp()}]->(f)",
                )
                .param("playerId", p.id.as_str())
                .param("corner", corner as i64)
                .param("capitalTroops", preset.starting_troops)
                .param("primaryTroops", primary_starter_troops)
                .param("secondaryTroops", secondary_starter_troops)
                .param("slot", p.slot.as_str()),
            )
            .await?;
    }

    sync_all_edge_weights(graph).await?;

    Ok(())
}

pub async fn sync_all_edge_weights(graph: &Graph) -> Result<(), AppError> {
    graph
        .run(query(
            "MATCH (:Field)-[r:BORDERS]->(f:Field) \
             OPTIONAL MATCH (owner:Player)-[:CONTROLS]->(f) \
             OPTIONAL MATCH (f)-[:HAS_BUILDING]->(b:Building) \
             WITH r, f, owner, b, \
                  CASE f.terrain WHEN 'mountain' THEN 1.30 WHEN 'forest' THEN 1.15 ELSE 1.0 END \
                  + CASE WHEN b.kind = 'fort' THEN 0.35 ELSE 0.0 END AS defMult \
             SET r.cost = toFloat(f.terrain_cost), \
                 r.cost_P1 = CASE WHEN owner.slot = 'P1' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                 r.cost_P2 = CASE WHEN owner.slot = 'P2' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                 r.cost_P3 = CASE WHEN owner.slot = 'P3' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                 r.cost_P4 = CASE WHEN owner.slot = 'P4' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                 r.tac_P1 = CASE WHEN owner.slot = 'P1' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END, \
                 r.tac_P2 = CASE WHEN owner.slot = 'P2' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END, \
                 r.tac_P3 = CASE WHEN owner.slot = 'P3' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END, \
                 r.tac_P4 = CASE WHEN owner.slot = 'P4' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END",
        ))
        .await?;
    Ok(())
}

pub async fn sync_field_edge_weights(graph: &Graph, field_id: &str) -> Result<(), AppError> {
    graph
        .run(
            query(
                "MATCH (:Field)-[r:BORDERS]->(f:Field {id: $fieldId}) \
                 OPTIONAL MATCH (owner:Player)-[:CONTROLS]->(f) \
                 OPTIONAL MATCH (f)-[:HAS_BUILDING]->(b:Building) \
                 WITH r, f, owner, b, \
                      CASE f.terrain WHEN 'mountain' THEN 1.30 WHEN 'forest' THEN 1.15 ELSE 1.0 END \
                      + CASE WHEN b.kind = 'fort' THEN 0.35 ELSE 0.0 END AS defMult \
                 SET r.cost = toFloat(f.terrain_cost), \
                     r.cost_P1 = CASE WHEN owner.slot = 'P1' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                     r.cost_P2 = CASE WHEN owner.slot = 'P2' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                     r.cost_P3 = CASE WHEN owner.slot = 'P3' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                     r.cost_P4 = CASE WHEN owner.slot = 'P4' THEN toFloat(f.terrain_cost) ELSE 1000000.0 END, \
                     r.tac_P1 = CASE WHEN owner.slot = 'P1' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END, \
                     r.tac_P2 = CASE WHEN owner.slot = 'P2' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END, \
                     r.tac_P3 = CASE WHEN owner.slot = 'P3' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END, \
                     r.tac_P4 = CASE WHEN owner.slot = 'P4' THEN toFloat(f.terrain_cost) ELSE toFloat(f.terrain_cost) + toFloat(f.troops) * defMult END",
            )
            .param("fieldId", field_id),
        )
        .await?;
    Ok(())
}
