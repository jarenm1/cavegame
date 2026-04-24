#![forbid(unsafe_code)]

mod map;

pub use map::{
    Area, GeneratedMap, MapSpec, PlayerSpawn, Position, TileKind, WorldMap, generate_1v1_map,
};

use std::fmt;

use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

impl PlayerId {
    fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameWorldState {
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchConfig {
    pub width: u16,
    pub height: u16,
    pub seed: u64,
}

impl MatchConfig {
    pub const fn duel(seed: u64) -> Self {
        Self {
            width: 96,
            height: 64,
            seed,
        }
    }
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self::duel(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    Worker,
    Militia,
    Archer,
}

impl UnitKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Worker => "Worker",
            Self::Militia => "Militia",
            Self::Archer => "Archer",
        }
    }

    pub fn stone_cost(self) -> u32 {
        match self {
            Self::Worker => 1,
            Self::Militia => 3,
            Self::Archer => 5,
        }
    }

    pub fn max_health(self) -> u16 {
        match self {
            Self::Worker => 1,
            Self::Militia => 4,
            Self::Archer => 3,
        }
    }

    pub fn attack_damage(self) -> u16 {
        match self {
            Self::Worker => 1,
            Self::Militia => 2,
            Self::Archer => 1,
        }
    }

    pub fn attack_range(self) -> u16 {
        match self {
            Self::Archer => 2,
            Self::Worker | Self::Militia => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UnitOrderMode {
    #[default]
    Aggressive,
    HoldPosition,
}

impl UnitOrderMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Aggressive => "Aggressive",
            Self::HoldPosition => "Hold",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StructureKind {
    Core,
    Barracks,
    SupplyDepot,
}

impl StructureKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Core => "Core",
            Self::Barracks => "Barracks",
            Self::SupplyDepot => "Supply Depot",
        }
    }

    pub fn width(self) -> u16 {
        match self {
            Self::Core => 4,
            Self::Barracks => 3,
            Self::SupplyDepot => 2,
        }
    }

    pub fn height(self) -> u16 {
        match self {
            Self::Core => 4,
            Self::Barracks => 3,
            Self::SupplyDepot => 2,
        }
    }

    pub fn stone_cost(self) -> u32 {
        match self {
            Self::Core => 0,
            Self::Barracks => 4,
            Self::SupplyDepot => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Footprint {
    pub width: u16,
    pub height: u16,
}

impl Footprint {
    pub const fn new(width: u16, height: u16) -> Self {
        Self { width, height }
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct NetworkId(u32);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Owner(PlayerId);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct VisionRadius(u16);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct FootprintComponent(Footprint);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Health {
    current: u16,
    max: u16,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Unit {
    kind: UnitKind,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct UnitOrders {
    mode: UnitOrderMode,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Structure {
    kind: StructureKind,
}

#[derive(Resource, Debug, Clone)]
struct MapResource(WorldMap);

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct MatchMetadata {
    config: MatchConfig,
    spawns: [PlayerSpawn; 2],
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct WorldTick(u64);

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct NetworkIdCounter {
    next: u32,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct StoneStockpile {
    by_player: [u32; 2],
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct WorkerTrainingCounts {
    by_player: [u32; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlayerFog {
    visible: Vec<bool>,
    explored: Vec<bool>,
}

impl PlayerFog {
    fn new(tile_count: usize) -> Self {
        Self {
            visible: vec![false; tile_count],
            explored: vec![false; tile_count],
        }
    }

    fn reveal(&mut self, index: usize) {
        self.visible[index] = true;
        self.explored[index] = true;
    }

    fn is_visible(&self, index: usize) -> bool {
        self.visible[index]
    }

    fn is_explored(&self, index: usize) -> bool {
        self.explored[index]
    }
}

#[derive(Resource, Debug, Clone, PartialEq, Eq)]
struct FogOfWar {
    by_player: Vec<PlayerFog>,
}

impl FogOfWar {
    fn new(player_count: usize, tile_count: usize) -> Self {
        Self {
            by_player: (0..player_count)
                .map(|_| PlayerFog::new(tile_count))
                .collect(),
        }
    }

    fn player(&self, player_id: PlayerId) -> Option<&PlayerFog> {
        self.by_player.get(player_id.index())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntitySnapshot {
    pub network_id: u32,
    pub owner: PlayerId,
    pub position: Position,
    pub vision_radius: u16,
    pub unit: Option<UnitKind>,
    #[serde(default)]
    pub order_mode: Option<UnitOrderMode>,
    pub structure: Option<StructureKind>,
    pub footprint: Option<Footprint>,
    pub health: Option<HealthSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSnapshot {
    pub config: MatchConfig,
    pub tick: u64,
    pub spawns: [PlayerSpawn; 2],
    pub map: WorldMap,
    pub next_network_id: u32,
    pub stone_by_player: [u32; 2],
    #[serde(default)]
    pub worker_trained_by_player: [u32; 2],
    pub entities: Vec<EntitySnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoggedTile {
    Hidden,
    Explored(TileKind),
    Visible(TileKind),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoggedMap {
    pub width: u16,
    pub height: u16,
    pub tiles: Vec<FoggedTile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityView {
    pub network_id: u32,
    pub owner: PlayerId,
    pub position: Position,
    pub unit: Option<UnitKind>,
    pub order_mode: Option<UnitOrderMode>,
    pub structure: Option<StructureKind>,
    pub footprint: Option<Footprint>,
    pub health: Option<HealthSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerPacket {
    pub tick: u64,
    pub player: PlayerId,
    pub stone: u32,
    pub next_worker_cost: u32,
    pub troop_count: u32,
    pub troop_cap: u32,
    pub map: FoggedMap,
    pub entities: Vec<EntityView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthSnapshot {
    pub current: u16,
    pub max: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerCommand {
    MoveUnit {
        entity_id: u32,
        dx: i32,
        dy: i32,
    },
    AttackMoveUnit {
        entity_id: u32,
        dx: i32,
        dy: i32,
    },
    ToggleHoldPosition {
        entity_id: u32,
    },
    Mine {
        entity_id: u32,
        target: Position,
    },
    Build {
        structure: StructureKind,
        origin: Position,
    },
    TrainWorker {
        structure_id: u32,
    },
    TrainTroop {
        structure_id: u32,
        kind: UnitKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandResponse {
    pub lobby: LobbyInfo,
    pub packet: PlayerPacket,
    pub message: String,
}

pub struct GameServer {
    world: World,
}

impl GameServer {
    pub fn new_1v1(config: MatchConfig) -> Self {
        let generated = generate_1v1_map(MapSpec {
            width: config.width,
            height: config.height,
            seed: config.seed,
        });
        Self::from_generated_map(config, generated)
    }

    pub fn from_snapshot(snapshot: MatchSnapshot) -> Self {
        let mut world = World::new();
        let tile_count = snapshot.map.tile_count();

        world.insert_resource(MapResource(snapshot.map));
        world.insert_resource(MatchMetadata {
            config: snapshot.config,
            spawns: snapshot.spawns,
        });
        world.insert_resource(WorldTick(snapshot.tick));
        world.insert_resource(NetworkIdCounter {
            next: snapshot.next_network_id,
        });
        world.insert_resource(StoneStockpile {
            by_player: snapshot.stone_by_player,
        });
        world.insert_resource(WorkerTrainingCounts {
            by_player: snapshot.worker_trained_by_player,
        });
        world.insert_resource(FogOfWar::new(snapshot.spawns.len(), tile_count));

        for entity in snapshot.entities {
            spawn_snapshot_entity(&mut world, entity);
        }

        recompute_fog_of_war(&mut world);
        Self { world }
    }

    pub fn snapshot(&mut self) -> MatchSnapshot {
        let metadata = world_metadata(&self.world).clone();
        let map = self.world.resource::<MapResource>().0.clone();
        let tick = self.world.resource::<WorldTick>().0;
        let next_network_id = self.world.resource::<NetworkIdCounter>().next;
        let stone_by_player = self.world.resource::<StoneStockpile>().by_player;
        let worker_trained_by_player = self.world.resource::<WorkerTrainingCounts>().by_player;
        let entities = collect_entity_snapshots(&mut self.world);

        MatchSnapshot {
            config: metadata.config,
            tick,
            spawns: metadata.spawns,
            map,
            next_network_id,
            stone_by_player,
            worker_trained_by_player,
            entities,
        }
    }

    pub fn state(&self) -> GameWorldState {
        GameWorldState {
            tick: self.world.resource::<WorldTick>().0,
        }
    }

    pub fn player_spawns(&self) -> [PlayerSpawn; 2] {
        self.world.resource::<MatchMetadata>().spawns
    }

    pub fn map(&self) -> WorldMap {
        self.world.resource::<MapResource>().0.clone()
    }

    pub fn tick(&mut self) {
        self.world.resource_mut::<WorldTick>().0 += 1;
        recompute_fog_of_war(&mut self.world);
    }

    pub fn player_packet(&mut self, player: PlayerId) -> Option<PlayerPacket> {
        recompute_fog_of_war(&mut self.world);

        let tick = self.world.resource::<WorldTick>().0;
        let map = self.world.resource::<MapResource>().0.clone();
        let fog = self.world.resource::<FogOfWar>().player(player)?.clone();
        let stone = self.world.resource::<StoneStockpile>().by_player[player.index()];
        let next_worker_cost = next_worker_cost(
            self.world.resource::<WorkerTrainingCounts>().by_player[player.index()],
        );
        let troop_count = troop_count_for_player(&mut self.world, player);
        let troop_cap = troop_cap_for_player(&mut self.world, player);
        let mut entities = collect_entity_views(&mut self.world, player, &map, &fog);

        entities.sort_by_key(|entity| entity.network_id);

        Some(PlayerPacket {
            tick,
            player,
            stone,
            next_worker_cost,
            troop_count,
            troop_cap,
            map: fogged_map(&map, &fog),
            entities,
        })
    }

    pub fn apply_command(
        &mut self,
        player: PlayerId,
        command: &PlayerCommand,
    ) -> Result<PlayerPacket, LobbyError> {
        match command {
            PlayerCommand::MoveUnit { entity_id, dx, dy } => {
                self.move_owned_unit(player, *entity_id, *dx, *dy)?
            }
            PlayerCommand::AttackMoveUnit { entity_id, dx, dy } => {
                self.attack_move_owned_unit(player, *entity_id, *dx, *dy)?
            }
            PlayerCommand::ToggleHoldPosition { entity_id } => {
                self.toggle_hold_position(player, *entity_id)?
            }
            PlayerCommand::Mine { entity_id, target } => {
                self.mine_with_worker(player, *entity_id, *target)?
            }
            PlayerCommand::Build { structure, origin } => {
                self.build_structure(player, *structure, *origin)?
            }
            PlayerCommand::TrainWorker { structure_id } => {
                self.train_worker(player, *structure_id)?
            }
            PlayerCommand::TrainTroop { structure_id, kind } => {
                self.train_troop(player, *structure_id, *kind)?
            }
        }

        self.world.resource_mut::<WorldTick>().0 += 1;
        self.player_packet(player)
            .ok_or_else(|| LobbyError::conflict("match has not started"))
    }

    fn from_generated_map(config: MatchConfig, generated: GeneratedMap) -> Self {
        let tile_count = generated.map.tile_count();
        let mut world = World::new();

        world.insert_resource(MapResource(generated.map));
        world.insert_resource(MatchMetadata {
            config,
            spawns: generated.spawns,
        });
        world.insert_resource(WorldTick(0));
        world.insert_resource(NetworkIdCounter { next: 1 });
        world.insert_resource(StoneStockpile { by_player: [3, 3] });
        world.insert_resource(WorkerTrainingCounts { by_player: [0, 0] });
        world.insert_resource(FogOfWar::new(generated.spawns.len(), tile_count));

        for (index, spawn) in generated.spawns.iter().enumerate() {
            let player = PlayerId(index as u8);
            spawn_core(
                &mut world,
                player,
                Position::new(spawn.core.x, spawn.core.y),
            );
            spawn_worker(&mut world, player, spawn.unit_spawn);
        }

        recompute_fog_of_war(&mut world);
        Self { world }
    }

    fn move_owned_unit(
        &mut self,
        player: PlayerId,
        entity_id: u32,
        dx: i32,
        dy: i32,
    ) -> Result<(), LobbyError> {
        if !is_cardinal_step(dx, dy) {
            return Err(LobbyError::bad_request(
                "move must be exactly one cardinal step",
            ));
        }

        let (entity, position, kind) = self.find_owned_unit(player, entity_id)?;
        let target = Position::new(position.x + dx, position.y + dy);
        if let Some(target_entity) = find_entity_at_position(&mut self.world, target, Some(entity))
        {
            if let Some((target_owner, _target_kind)) =
                entity_owner_kind(&mut self.world, target_entity)
            {
                if target_owner != player {
                    if kind == UnitKind::Worker {
                        return Err(LobbyError::conflict("workers cannot attack"));
                    }
                    return self.attack_entity(entity, kind, target_entity);
                }
            }
        }
        if !self.is_walkable_for_units(target, Some(entity)) {
            return Err(LobbyError::conflict("target tile is blocked"));
        }

        if let Ok(mut unit) = self.world.get_entity_mut(entity) {
            unit.insert(target);
        }
        Ok(())
    }

    fn attack_move_owned_unit(
        &mut self,
        player: PlayerId,
        entity_id: u32,
        dx: i32,
        dy: i32,
    ) -> Result<(), LobbyError> {
        if !is_cardinal_step(dx, dy) {
            return Err(LobbyError::bad_request(
                "attack-move must be exactly one cardinal step",
            ));
        }

        let (entity, position, kind) = self.find_owned_unit(player, entity_id)?;
        if kind == UnitKind::Worker {
            return Err(LobbyError::conflict("workers cannot attack-move"));
        }

        self.set_unit_order_mode(entity, UnitOrderMode::Aggressive);
        if let Some((target_entity, _distance)) =
            nearest_enemy_in_range(&mut self.world, player, position, kind.attack_range())
        {
            return self.attack_entity(entity, kind, target_entity);
        }

        self.move_owned_unit(player, entity_id, dx, dy)
    }

    fn toggle_hold_position(&mut self, player: PlayerId, entity_id: u32) -> Result<(), LobbyError> {
        let (entity, _position, _kind) = self.find_owned_unit(player, entity_id)?;
        let next_mode = self
            .world
            .get::<UnitOrders>(entity)
            .map(|orders| match orders.mode {
                UnitOrderMode::Aggressive => UnitOrderMode::HoldPosition,
                UnitOrderMode::HoldPosition => UnitOrderMode::Aggressive,
            })
            .unwrap_or(UnitOrderMode::HoldPosition);
        self.set_unit_order_mode(entity, next_mode);
        Ok(())
    }

    fn mine_with_worker(
        &mut self,
        player: PlayerId,
        entity_id: u32,
        target: Position,
    ) -> Result<(), LobbyError> {
        let (_entity, worker_position, worker_kind) = self.find_owned_unit(player, entity_id)?;
        if worker_kind != UnitKind::Worker {
            return Err(LobbyError::conflict("only workers can mine"));
        }
        if !is_adjacent(worker_position, target) {
            return Err(LobbyError::conflict(
                "worker must stand adjacent to mine stone",
            ));
        }

        let tile = self
            .world
            .resource::<MapResource>()
            .0
            .tile_at(target)
            .ok_or_else(|| LobbyError::bad_request("target is out of bounds"))?;
        if tile != TileKind::Stone {
            return Err(LobbyError::conflict("target tile is not stone"));
        }

        self.world
            .resource_mut::<MapResource>()
            .0
            .set_tile(target, TileKind::Floor);
        self.world.resource_mut::<StoneStockpile>().by_player[player.index()] += 1;
        Ok(())
    }

    fn build_structure(
        &mut self,
        player: PlayerId,
        structure: StructureKind,
        origin: Position,
    ) -> Result<(), LobbyError> {
        if structure == StructureKind::Core {
            return Err(LobbyError::bad_request("core cannot be built"));
        }

        let cost = structure.stone_cost();
        if self.world.resource::<StoneStockpile>().by_player[player.index()] < cost {
            return Err(LobbyError::conflict("not enough stone"));
        }

        let footprint = Footprint::new(structure.width(), structure.height());
        if !self.can_place_structure(origin, footprint) {
            return Err(LobbyError::conflict("build area is blocked"));
        }

        self.world.resource_mut::<StoneStockpile>().by_player[player.index()] -= cost;
        let network_id = allocate_network_id(&mut self.world);
        self.world.spawn((
            NetworkId(network_id),
            Owner(player),
            origin,
            VisionRadius(7),
            FootprintComponent(footprint),
            Health {
                current: structure_max_health(structure),
                max: structure_max_health(structure),
            },
            Structure { kind: structure },
        ));
        Ok(())
    }

    fn train_worker(&mut self, player: PlayerId, structure_id: u32) -> Result<(), LobbyError> {
        let (origin, structure_kind, footprint) =
            self.find_owned_structure(player, structure_id)?;
        if structure_kind != StructureKind::Core {
            return Err(LobbyError::conflict("only the core can train workers"));
        }

        let cost = next_worker_cost(
            self.world.resource::<WorkerTrainingCounts>().by_player[player.index()],
        );
        if self.world.resource::<StoneStockpile>().by_player[player.index()] < cost {
            return Err(LobbyError::conflict("not enough stone"));
        }

        let spawn = ring_positions(origin, footprint)
            .into_iter()
            .find(|position| self.is_walkable_for_units(*position, None))
            .ok_or_else(|| LobbyError::conflict("no open tile near the core"))?;

        self.world.resource_mut::<StoneStockpile>().by_player[player.index()] -= cost;
        self.world.resource_mut::<WorkerTrainingCounts>().by_player[player.index()] += 1;
        spawn_worker(&mut self.world, player, spawn);
        Ok(())
    }

    fn train_troop(
        &mut self,
        player: PlayerId,
        structure_id: u32,
        kind: UnitKind,
    ) -> Result<(), LobbyError> {
        if kind == UnitKind::Worker {
            return Err(LobbyError::bad_request(
                "use core training for workers, not barracks troop training",
            ));
        }

        let (origin, structure_kind, footprint) =
            self.find_owned_structure(player, structure_id)?;
        if structure_kind != StructureKind::Barracks {
            return Err(LobbyError::conflict(
                "only a barracks can train combat troops",
            ));
        }

        let cost = kind.stone_cost();
        if self.world.resource::<StoneStockpile>().by_player[player.index()] < cost {
            return Err(LobbyError::conflict("not enough stone"));
        }
        let troop_cap = troop_cap_for_player(&mut self.world, player);
        let troop_count = troop_count_for_player(&mut self.world, player);
        if troop_count >= troop_cap {
            return Err(LobbyError::conflict("troop cap reached"));
        }

        let spawn = ring_positions(origin, footprint)
            .into_iter()
            .find(|position| self.is_walkable_for_units(*position, None))
            .ok_or_else(|| LobbyError::conflict("no open tile near the barracks"))?;

        self.world.resource_mut::<StoneStockpile>().by_player[player.index()] -= cost;
        spawn_unit(&mut self.world, player, spawn, kind);
        Ok(())
    }

    fn find_owned_unit(
        &mut self,
        player: PlayerId,
        entity_id: u32,
    ) -> Result<(Entity, Position, UnitKind), LobbyError> {
        let mut query = self
            .world
            .query::<(Entity, &NetworkId, &Owner, &Position, &Unit)>();
        query
            .iter(&self.world)
            .find(|(_, network_id, owner, _, _)| network_id.0 == entity_id && owner.0 == player)
            .map(|(entity, _, _, position, unit)| (entity, *position, unit.kind))
            .ok_or_else(|| LobbyError::unauthorized("unit is not owned by this player"))
    }

    fn find_owned_structure(
        &mut self,
        player: PlayerId,
        entity_id: u32,
    ) -> Result<(Position, StructureKind, Footprint), LobbyError> {
        let mut query = self.world.query::<(
            &NetworkId,
            &Owner,
            &Position,
            &Structure,
            Option<&FootprintComponent>,
        )>();
        query
            .iter(&self.world)
            .find(|(network_id, owner, _, _, _)| network_id.0 == entity_id && owner.0 == player)
            .map(|(_, _, position, structure, footprint)| {
                (
                    *position,
                    structure.kind,
                    footprint
                        .map(|footprint| footprint.0)
                        .unwrap_or(Footprint::new(1, 1)),
                )
            })
            .ok_or_else(|| LobbyError::unauthorized("structure is not owned by this player"))
    }

    fn can_place_structure(&mut self, origin: Position, footprint: Footprint) -> bool {
        let map = self.world.resource::<MapResource>().0.clone();
        let occupied = occupied_tiles(&mut self.world, None);
        structure_tiles(origin, footprint)
            .into_iter()
            .all(|position| {
                map.tile_at(position) == Some(TileKind::Floor) && !occupied.contains(&position)
            })
    }

    fn is_walkable_for_units(&mut self, position: Position, ignore_entity: Option<Entity>) -> bool {
        let map = self.world.resource::<MapResource>().0.clone();
        if map.tile_at(position) != Some(TileKind::Floor) {
            return false;
        }

        let occupied = occupied_tiles(&mut self.world, ignore_entity);
        !occupied.contains(&position)
    }

    fn attack_entity(
        &mut self,
        _attacker_entity: Entity,
        attacker_kind: UnitKind,
        target_entity: Entity,
    ) -> Result<(), LobbyError> {
        let damage = attacker_kind.attack_damage();
        let Some(mut target) = self.world.get_entity_mut(target_entity).ok() else {
            return Err(LobbyError::conflict("target is no longer available"));
        };
        let Some(mut health) = target.get_mut::<Health>() else {
            return Err(LobbyError::conflict("target cannot be attacked"));
        };
        if damage >= health.current {
            health.current = 0;
        } else {
            health.current -= damage;
        }
        let destroyed = health.current == 0;
        drop(health);
        drop(target);

        if destroyed {
            let _ = self.world.despawn(target_entity);
        }
        Ok(())
    }

    fn run_scheduler_turn(&mut self) {
        self.run_worker_automation();
        self.run_combat_automation();
    }

    fn run_worker_automation(&mut self) {
        let workers = {
            let mut query = self
                .world
                .query::<(Entity, &Owner, &Position, &Unit, Option<&UnitOrders>)>();
            query
                .iter(&self.world)
                .filter(|(_, _, _, unit, _)| unit.kind == UnitKind::Worker)
                .map(|(entity, owner, position, _, orders)| {
                    (
                        entity,
                        owner.0,
                        *position,
                        orders
                            .map(|orders| orders.mode)
                            .unwrap_or(UnitOrderMode::Aggressive),
                    )
                })
                .collect::<Vec<_>>()
        };

        for (entity, owner, position, order_mode) in workers {
            if !self.world.entities().contains(entity) {
                continue;
            }
            if order_mode == UnitOrderMode::HoldPosition {
                continue;
            }

            if let Some(target) = adjacent_positions(position).into_iter().find(|target| {
                self.world.resource::<MapResource>().0.tile_at(*target) == Some(TileKind::Stone)
            }) {
                self.world
                    .resource_mut::<MapResource>()
                    .0
                    .set_tile(target, TileKind::Floor);
                self.world.resource_mut::<StoneStockpile>().by_player[owner.index()] += 1;
                continue;
            }

            let occupied = occupied_tiles(&mut self.world, Some(entity));
            if let Some(step) = bfs_next_step_to_adjacent_stone(
                &self.world.resource::<MapResource>().0,
                position,
                &occupied,
            ) {
                if let Ok(mut worker) = self.world.get_entity_mut(entity) {
                    worker.insert(step);
                }
            }
        }
    }

    fn run_combat_automation(&mut self) {
        let combatants = {
            let mut query = self
                .world
                .query::<(Entity, &Owner, &Position, &Unit, Option<&UnitOrders>)>();
            query
                .iter(&self.world)
                .filter(|(_, _, _, unit, _)| unit.kind != UnitKind::Worker)
                .map(|(entity, owner, position, unit, orders)| {
                    (
                        entity,
                        owner.0,
                        *position,
                        unit.kind,
                        orders
                            .map(|orders| orders.mode)
                            .unwrap_or(UnitOrderMode::Aggressive),
                    )
                })
                .collect::<Vec<_>>()
        };

        let mut attacks = Vec::new();
        let mut moves = Vec::new();
        for (entity, owner, position, kind, order_mode) in combatants {
            if !self.world.entities().contains(entity) {
                continue;
            }

            if let Some((target_entity, _distance)) =
                nearest_enemy_in_range(&mut self.world, owner, position, kind.attack_range())
            {
                attacks.push((entity, kind, target_entity));
                continue;
            }

            if order_mode == UnitOrderMode::HoldPosition {
                continue;
            }

            let occupied = occupied_tiles(&mut self.world, Some(entity));
            if let Some(step) = bfs_next_step_to_enemy_range(
                &mut self.world,
                owner,
                position,
                kind.attack_range(),
                &occupied,
            ) {
                moves.push((entity, step));
            }
        }

        for (attacker, kind, target) in attacks {
            if self.world.entities().contains(attacker) && self.world.entities().contains(target) {
                let _ = self.attack_entity(attacker, kind, target);
            }
        }

        for (entity, step) in moves {
            if let Ok(mut combatant) = self.world.get_entity_mut(entity) {
                combatant.insert(step);
            }
        }
    }

    fn set_unit_order_mode(&mut self, entity: Entity, mode: UnitOrderMode) {
        if let Ok(mut entity_mut) = self.world.get_entity_mut(entity) {
            entity_mut.insert(UnitOrders { mode });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateLobbyRequest {
    pub player_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinLobbyRequest {
    pub player_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionAuth {
    pub player_id: PlayerId,
    pub session_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyPlayer {
    pub player_id: PlayerId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyInfo {
    pub code: String,
    pub capacity: u8,
    pub players: Vec<LobbyPlayer>,
    pub started: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyJoinResponse {
    pub lobby: LobbyInfo,
    pub auth: SessionAuth,
    pub packet: Option<PlayerPacket>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyStatusResponse {
    pub lobby: LobbyInfo,
    pub auth: Option<SessionAuth>,
    pub packet: Option<PlayerPacket>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyError {
    pub status: u16,
    pub message: String,
}

impl LobbyError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: 400,
            message: message.into(),
        }
    }

    fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            status: 401,
            message: message.into(),
        }
    }

    fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: 409,
            message: message.into(),
        }
    }
}

impl fmt::Display for LobbyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LobbyError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct LobbyMember {
    player_id: PlayerId,
    name: String,
    session_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyState {
    pub code: String,
    players: Vec<LobbyMember>,
    match_snapshot: Option<MatchSnapshot>,
}

impl LobbyState {
    pub fn create(
        code: String,
        request: CreateLobbyRequest,
    ) -> Result<(Self, LobbyJoinResponse), LobbyError> {
        validate_lobby_code(&code)?;
        let player_name = normalize_player_name(request.player_name)?;

        let member = LobbyMember {
            player_id: PlayerId(0),
            session_token: make_session_token(&code, &player_name, 0),
            name: player_name,
        };

        let lobby = Self {
            code,
            players: vec![member.clone()],
            match_snapshot: None,
        };

        let response = LobbyJoinResponse {
            lobby: lobby.info(),
            auth: SessionAuth {
                player_id: member.player_id,
                session_token: member.session_token.clone(),
            },
            packet: None,
        };

        Ok((lobby, response))
    }

    pub fn join(&mut self, request: JoinLobbyRequest) -> Result<LobbyJoinResponse, LobbyError> {
        let player_name = normalize_player_name(request.player_name)?;
        if self.players.len() >= 2 {
            return Err(LobbyError::conflict("lobby is full"));
        }
        if self
            .players
            .iter()
            .any(|player| player.name.eq_ignore_ascii_case(&player_name))
        {
            return Err(LobbyError::conflict("player name is already in use"));
        }

        let next_id = self.players.len() as u8;
        let member = LobbyMember {
            player_id: PlayerId(next_id),
            session_token: make_session_token(&self.code, &player_name, next_id),
            name: player_name,
        };
        self.players.push(member.clone());
        self.ensure_match_started();

        let packet = self.player_packet_for(member.player_id);
        Ok(LobbyJoinResponse {
            lobby: self.info(),
            auth: SessionAuth {
                player_id: member.player_id,
                session_token: member.session_token,
            },
            packet,
        })
    }

    pub fn status(
        &mut self,
        auth: Option<&SessionAuth>,
    ) -> Result<LobbyStatusResponse, LobbyError> {
        let authenticated_member = match auth.cloned() {
            Some(auth) => Some(self.authenticate(&auth)?.clone()),
            None => None,
        };

        self.advance_match_if_started();

        Ok(LobbyStatusResponse {
            lobby: self.info(),
            auth: authenticated_member.as_ref().map(|member| SessionAuth {
                player_id: member.player_id,
                session_token: member.session_token.clone(),
            }),
            packet: authenticated_member
                .and_then(|member| self.player_packet_for(member.player_id)),
        })
    }

    pub fn player_packet(&mut self, auth: &SessionAuth) -> Result<PlayerPacket, LobbyError> {
        let member = self.authenticate(auth)?.clone();
        self.advance_match_if_started();
        self.player_packet_for(member.player_id)
            .ok_or_else(|| LobbyError::conflict("match has not started"))
    }

    pub fn apply_command(
        &mut self,
        auth: &SessionAuth,
        command: &PlayerCommand,
    ) -> Result<CommandResponse, LobbyError> {
        let member = self.authenticate(auth)?;
        let snapshot = self
            .match_snapshot
            .clone()
            .ok_or_else(|| LobbyError::conflict("match has not started"))?;
        let mut server = GameServer::from_snapshot(snapshot);
        let packet = server.apply_command(member.player_id, command)?;
        self.match_snapshot = Some(server.snapshot());

        Ok(CommandResponse {
            lobby: self.info(),
            packet,
            message: command_message(command),
        })
    }

    pub fn info(&self) -> LobbyInfo {
        LobbyInfo {
            code: self.code.clone(),
            capacity: 2,
            players: self
                .players
                .iter()
                .map(|player| LobbyPlayer {
                    player_id: player.player_id,
                    name: player.name.clone(),
                })
                .collect(),
            started: self.match_snapshot.is_some(),
        }
    }

    fn authenticate(&self, auth: &SessionAuth) -> Result<&LobbyMember, LobbyError> {
        self.players
            .iter()
            .find(|player| {
                player.player_id == auth.player_id && player.session_token == auth.session_token
            })
            .ok_or_else(|| LobbyError::unauthorized("invalid lobby session"))
    }

    fn player_packet_for(&self, player_id: PlayerId) -> Option<PlayerPacket> {
        let snapshot = self.match_snapshot.clone()?;
        let mut server = GameServer::from_snapshot(snapshot);
        server.player_packet(player_id)
    }

    fn advance_match_if_started(&mut self) {
        let Some(snapshot) = self.match_snapshot.clone() else {
            return;
        };

        let mut server = GameServer::from_snapshot(snapshot);
        server.run_scheduler_turn();
        server.world.resource_mut::<WorldTick>().0 += 1;
        self.match_snapshot = Some(server.snapshot());
    }

    fn ensure_match_started(&mut self) {
        if self.match_snapshot.is_some() || self.players.len() != 2 {
            return;
        }

        let seed = stable_hash64(&[
            self.code.as_str(),
            self.players[0].name.as_str(),
            self.players[1].name.as_str(),
        ]);
        let mut server = GameServer::new_1v1(MatchConfig::duel(seed));
        self.match_snapshot = Some(server.snapshot());
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyMutation<T> {
    pub lobby_state: LobbyState,
    pub response: T,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyView<T> {
    pub response: T,
}

pub fn create_lobby_mutation(
    code: String,
    request: CreateLobbyRequest,
) -> Result<LobbyMutation<LobbyJoinResponse>, LobbyError> {
    let (lobby_state, response) = LobbyState::create(code, request)?;
    Ok(LobbyMutation {
        lobby_state,
        response,
    })
}

pub fn join_lobby_mutation(
    mut lobby_state: LobbyState,
    request: JoinLobbyRequest,
) -> Result<LobbyMutation<LobbyJoinResponse>, LobbyError> {
    let response = lobby_state.join(request)?;
    Ok(LobbyMutation {
        lobby_state,
        response,
    })
}

pub fn lobby_status_mutation(
    mut lobby_state: LobbyState,
    auth: Option<SessionAuth>,
) -> Result<LobbyMutation<LobbyStatusResponse>, LobbyError> {
    let response = lobby_state.status(auth.as_ref())?;
    Ok(LobbyMutation {
        lobby_state,
        response,
    })
}

pub fn player_packet_mutation(
    mut lobby_state: LobbyState,
    auth: SessionAuth,
) -> Result<LobbyMutation<PlayerPacket>, LobbyError> {
    let response = lobby_state.player_packet(&auth)?;
    Ok(LobbyMutation {
        lobby_state,
        response,
    })
}

pub fn apply_command_mutation(
    mut lobby_state: LobbyState,
    auth: SessionAuth,
    command: PlayerCommand,
) -> Result<LobbyMutation<CommandResponse>, LobbyError> {
    let response = lobby_state.apply_command(&auth, &command)?;
    Ok(LobbyMutation {
        lobby_state,
        response,
    })
}

#[cfg(target_arch = "wasm32")]
mod worker_api {
    use super::*;
    use worker::{
        Context, DurableObject, Env, Method, Request, Response, Result, Router, State,
        durable_object, event,
    };

    const LOBBY_STATE_KEY: &str = "lobby_state";
    const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

    #[event(fetch)]
    async fn fetch(request: Request, env: Env, _ctx: Context) -> Result<Response> {
        Router::new()
            .get_async("/health", |_req, _ctx| async move {
                json_response(&serde_json::json!({ "ok": true }), 200)
            })
            .post_async("/api/lobbies", |mut req, ctx| async move {
                let code = generate_lobby_code();
                let namespace = ctx.env.durable_object("GAME_LOBBY")?;
                let stub = namespace.id_from_name(&code)?.get_stub()?;
                let payload = req.text().await?;
                let mut init = worker::RequestInit::new();
                init.with_method(Method::Post);
                init.with_body(Some(payload.into()));
                let mut internal = Request::new_with_init("https://lobby.internal/create", &init)?;
                internal.headers_mut()?.set("x-lobby-code", &code)?;
                stub.fetch_with_request(internal).await
            })
            .post_async("/api/lobbies/:code/join", |mut req, ctx| async move {
                proxy_to_lobby(
                    ctx.env.durable_object("GAME_LOBBY")?,
                    ctx.param("code").map(String::as_str).unwrap_or(""),
                    "/join",
                    Method::Post,
                    Some(req.text().await?),
                    None,
                )
                .await
            })
            .get_async("/api/lobbies/:code", |req, ctx| async move {
                proxy_to_lobby(
                    ctx.env.durable_object("GAME_LOBBY")?,
                    ctx.param("code").map(String::as_str).unwrap_or(""),
                    "/status",
                    Method::Get,
                    None,
                    req.url()?.query(),
                )
                .await
            })
            .get_async("/api/lobbies/:code/packet", |req, ctx| async move {
                proxy_to_lobby(
                    ctx.env.durable_object("GAME_LOBBY")?,
                    ctx.param("code").map(String::as_str).unwrap_or(""),
                    "/packet",
                    Method::Get,
                    None,
                    req.url()?.query(),
                )
                .await
            })
            .post_async("/api/lobbies/:code/command", |mut req, ctx| async move {
                proxy_to_lobby(
                    ctx.env.durable_object("GAME_LOBBY")?,
                    ctx.param("code").map(String::as_str).unwrap_or(""),
                    "/command",
                    Method::Post,
                    Some(req.text().await?),
                    req.url()?.query(),
                )
                .await
            })
            .run(request, env)
            .await
    }

    #[durable_object]
    pub struct GameLobby {
        state: State,
        _env: Env,
    }

    impl DurableObject for GameLobby {
        fn new(state: State, env: Env) -> Self {
            Self { state, _env: env }
        }

        async fn fetch(&self, request: Request) -> Result<Response> {
            let url = request.url()?;
            match (request.method(), url.path()) {
                (Method::Post, "/create") => self.handle_create(request).await,
                (Method::Post, "/join") => self.handle_join(request).await,
                (Method::Get, "/status") => self.handle_status(url).await,
                (Method::Get, "/packet") => self.handle_packet(url).await,
                (Method::Post, "/command") => self.handle_command(request, url).await,
                _ => json_response(&serde_json::json!({ "message": "not found" }), 404),
            }
        }
    }

    impl GameLobby {
        async fn handle_create(&self, mut request: Request) -> Result<Response> {
            let code = request
                .headers()
                .get("x-lobby-code")?
                .ok_or_else(|| worker::Error::RustError("missing lobby code".to_string()))?;
            if self.read_lobby_state().await?.is_some() {
                return json_response(
                    &serde_json::json!({ "message": "lobby already exists" }),
                    409,
                );
            }

            let payload: CreateLobbyRequest =
                serde_json::from_str(&request.text().await?).map_err(worker::Error::from)?;
            match create_lobby_mutation(code, payload) {
                Ok(mutation) => {
                    self.write_lobby_state(&mutation.lobby_state).await?;
                    json_response(&mutation.response, 201)
                }
                Err(error) => lobby_error_response(error),
            }
        }

        async fn handle_join(&self, mut request: Request) -> Result<Response> {
            let payload: JoinLobbyRequest =
                serde_json::from_str(&request.text().await?).map_err(worker::Error::from)?;
            let Some(lobby_state) = self.read_lobby_state().await? else {
                return lobby_error_response(LobbyError {
                    status: 404,
                    message: "lobby not found".to_string(),
                });
            };

            match join_lobby_mutation(lobby_state, payload) {
                Ok(mutation) => {
                    self.write_lobby_state(&mutation.lobby_state).await?;
                    json_response(&mutation.response, 200)
                }
                Err(error) => lobby_error_response(error),
            }
        }

        async fn handle_status(&self, url: worker::Url) -> Result<Response> {
            let Some(lobby_state) = self.read_lobby_state().await? else {
                return lobby_error_response(LobbyError {
                    status: 404,
                    message: "lobby not found".to_string(),
                });
            };

            match lobby_status_mutation(lobby_state, auth_from_url(&url)) {
                Ok(mutation) => {
                    self.write_lobby_state(&mutation.lobby_state).await?;
                    json_response(&mutation.response, 200)
                }
                Err(error) => lobby_error_response(error),
            }
        }

        async fn handle_packet(&self, url: worker::Url) -> Result<Response> {
            let Some(lobby_state) = self.read_lobby_state().await? else {
                return lobby_error_response(LobbyError {
                    status: 404,
                    message: "lobby not found".to_string(),
                });
            };
            let Some(auth) = auth_from_url(&url) else {
                return json_response(
                    &serde_json::json!({ "message": "player_id and token are required" }),
                    400,
                );
            };

            match player_packet_mutation(lobby_state, auth) {
                Ok(mutation) => {
                    self.write_lobby_state(&mutation.lobby_state).await?;
                    json_response(&mutation.response, 200)
                }
                Err(error) => lobby_error_response(error),
            }
        }

        async fn handle_command(&self, mut request: Request, url: worker::Url) -> Result<Response> {
            let Some(lobby_state) = self.read_lobby_state().await? else {
                return lobby_error_response(LobbyError {
                    status: 404,
                    message: "lobby not found".to_string(),
                });
            };
            let Some(auth) = auth_from_url(&url) else {
                return json_response(
                    &serde_json::json!({ "message": "player_id and token are required" }),
                    400,
                );
            };
            let command: PlayerCommand =
                serde_json::from_str(&request.text().await?).map_err(worker::Error::from)?;

            match apply_command_mutation(lobby_state, auth, command) {
                Ok(mutation) => {
                    self.write_lobby_state(&mutation.lobby_state).await?;
                    json_response(&mutation.response, 200)
                }
                Err(error) => lobby_error_response(error),
            }
        }

        async fn read_lobby_state(&self) -> Result<Option<LobbyState>> {
            let stored = self.state.storage().get::<String>(LOBBY_STATE_KEY).await?;
            stored
                .map(|json| serde_json::from_str(&json).map_err(worker::Error::from))
                .transpose()
        }

        async fn write_lobby_state(&self, lobby_state: &LobbyState) -> Result<()> {
            let json = serde_json::to_string(lobby_state).map_err(worker::Error::from)?;
            self.state.storage().put(LOBBY_STATE_KEY, json).await
        }
    }

    async fn proxy_to_lobby(
        namespace: worker::ObjectNamespace,
        code: &str,
        path: &str,
        method: Method,
        body: Option<String>,
        query: Option<&str>,
    ) -> Result<Response> {
        let stub = namespace.id_from_name(code)?.get_stub()?;
        let url = match query {
            Some(query) if !query.is_empty() => format!("https://lobby.internal{path}?{query}"),
            _ => format!("https://lobby.internal{path}"),
        };

        let mut init = worker::RequestInit::new();
        init.with_method(method);
        if let Some(body) = body {
            init.with_body(Some(body.into()));
        }
        let request = Request::new_with_init(&url, &init)?;
        stub.fetch_with_request(request).await
    }

    fn auth_from_url(url: &worker::Url) -> Option<SessionAuth> {
        let mut player_id = None;
        let mut session_token = None;

        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "player_id" => player_id = value.parse::<u8>().ok().map(PlayerId),
                "token" => session_token = Some(value.into_owned()),
                _ => {}
            }
        }

        Some(SessionAuth {
            player_id: player_id?,
            session_token: session_token?,
        })
    }

    fn generate_lobby_code() -> String {
        (0..6)
            .map(|_| {
                let index = (worker::js_sys::Math::random() * CODE_ALPHABET.len() as f64) as usize;
                CODE_ALPHABET[index] as char
            })
            .collect()
    }

    fn json_response<T: Serialize>(value: &T, status: u16) -> Result<Response> {
        Ok(Response::from_json(value)?.with_status(status))
    }

    fn lobby_error_response(error: LobbyError) -> Result<Response> {
        json_response(
            &serde_json::json!({ "message": error.message }),
            error.status,
        )
    }
}

fn world_metadata(world: &World) -> &MatchMetadata {
    world.resource::<MatchMetadata>()
}

fn spawn_core(world: &mut World, owner: PlayerId, position: Position) {
    let network_id = allocate_network_id(world);
    world.spawn((
        NetworkId(network_id),
        Owner(owner),
        position,
        VisionRadius(9),
        FootprintComponent(Footprint::new(
            StructureKind::Core.width(),
            StructureKind::Core.height(),
        )),
        Health {
            current: structure_max_health(StructureKind::Core),
            max: structure_max_health(StructureKind::Core),
        },
        Structure {
            kind: StructureKind::Core,
        },
    ));
}

fn spawn_worker(world: &mut World, owner: PlayerId, position: Position) {
    spawn_unit(world, owner, position, UnitKind::Worker);
}

fn spawn_unit(world: &mut World, owner: PlayerId, position: Position, kind: UnitKind) {
    let network_id = allocate_network_id(world);
    world.spawn((
        NetworkId(network_id),
        Owner(owner),
        position,
        VisionRadius(unit_vision_radius(kind)),
        Health {
            current: kind.max_health(),
            max: kind.max_health(),
        },
        Unit { kind },
        UnitOrders {
            mode: UnitOrderMode::Aggressive,
        },
    ));
}

fn spawn_snapshot_entity(world: &mut World, snapshot: EntitySnapshot) {
    let mut entity = world.spawn((
        NetworkId(snapshot.network_id),
        Owner(snapshot.owner),
        snapshot.position,
        VisionRadius(snapshot.vision_radius),
    ));

    if let Some(unit) = snapshot.unit {
        entity.insert(Unit { kind: unit });
        entity.insert(UnitOrders {
            mode: snapshot.order_mode.unwrap_or(UnitOrderMode::Aggressive),
        });
    }
    if let Some(structure) = snapshot.structure {
        entity.insert(Structure { kind: structure });
    }
    if let Some(footprint) = snapshot.footprint {
        entity.insert(FootprintComponent(footprint));
    }
    if let Some(health) = snapshot.health {
        entity.insert(Health {
            current: health.current,
            max: health.max,
        });
    }
}

fn allocate_network_id(world: &mut World) -> u32 {
    let mut counter = world.resource_mut::<NetworkIdCounter>();
    let current = counter.next;
    counter.next += 1;
    current
}

fn recompute_fog_of_war(world: &mut World) {
    let map = world.resource::<MapResource>().0.clone();
    let player_count = world.resource::<MatchMetadata>().spawns.len();
    let tile_count = map.tile_count();
    let viewers = {
        let mut query = world.query::<(&Position, &Owner, &VisionRadius)>();
        query
            .iter(world)
            .map(|(position, owner, radius)| (*position, *owner, *radius))
            .collect::<Vec<_>>()
    };

    let mut fog = FogOfWar::new(player_count, tile_count);
    for (position, owner, radius) in viewers {
        reveal_circle(
            &map,
            &mut fog.by_player[owner.0.index()],
            position,
            radius.0,
        );
    }

    *world.resource_mut::<FogOfWar>() = fog;
}

fn reveal_circle(map: &WorldMap, fog: &mut PlayerFog, center: Position, radius: u16) {
    let radius = i32::from(radius);
    let radius_squared = radius * radius;

    for y in center.y - radius..=center.y + radius {
        for x in center.x - radius..=center.x + radius {
            let position = Position::new(x, y);
            if !map.in_bounds(position) {
                continue;
            }

            let dx = position.x - center.x;
            let dy = position.y - center.y;
            if dx * dx + dy * dy <= radius_squared {
                if let Some(index) = map.index(position) {
                    fog.reveal(index);
                }
            }
        }
    }
}

fn collect_entity_snapshots(world: &mut World) -> Vec<EntitySnapshot> {
    let mut query = world.query::<(
        &NetworkId,
        &Owner,
        &Position,
        &VisionRadius,
        Option<&Unit>,
        Option<&UnitOrders>,
        Option<&Structure>,
        Option<&FootprintComponent>,
        Option<&Health>,
    )>();
    let mut entities = query
        .iter(world)
        .map(
            |(
                network_id,
                owner,
                position,
                vision_radius,
                maybe_unit,
                maybe_orders,
                maybe_structure,
                maybe_footprint,
                maybe_health,
            )| {
                EntitySnapshot {
                    network_id: network_id.0,
                    owner: owner.0,
                    position: *position,
                    vision_radius: vision_radius.0,
                    unit: maybe_unit.map(|unit| unit.kind),
                    order_mode: maybe_orders.map(|orders| orders.mode),
                    structure: maybe_structure.map(|structure| structure.kind),
                    footprint: maybe_footprint.map(|footprint| footprint.0),
                    health: maybe_health.map(|health| HealthSnapshot {
                        current: health.current,
                        max: health.max,
                    }),
                }
            },
        )
        .collect::<Vec<_>>();
    entities.sort_by_key(|entity| entity.network_id);
    entities
}

fn collect_entity_views(
    world: &mut World,
    player: PlayerId,
    map: &WorldMap,
    fog: &PlayerFog,
) -> Vec<EntityView> {
    let mut query = world.query::<(
        &NetworkId,
        &Owner,
        &Position,
        Option<&Unit>,
        Option<&UnitOrders>,
        Option<&Structure>,
        Option<&FootprintComponent>,
        Option<&Health>,
    )>();
    query
        .iter(world)
        .filter_map(
            |(
                network_id,
                owner,
                position,
                maybe_unit,
                maybe_orders,
                maybe_structure,
                maybe_footprint,
                maybe_health,
            )| {
                let visible_to_player = owner.0 == player
                    || map
                        .index(*position)
                        .map(|index| fog.is_visible(index))
                        .unwrap_or(false);
                if !visible_to_player {
                    return None;
                }

                Some(EntityView {
                    network_id: network_id.0,
                    owner: owner.0,
                    position: *position,
                    unit: maybe_unit.map(|unit| unit.kind),
                    order_mode: maybe_orders.map(|orders| orders.mode),
                    structure: maybe_structure.map(|structure| structure.kind),
                    footprint: maybe_footprint.map(|footprint| footprint.0),
                    health: maybe_health.map(|health| HealthSnapshot {
                        current: health.current,
                        max: health.max,
                    }),
                })
            },
        )
        .collect()
}

fn fogged_map(map: &WorldMap, fog: &PlayerFog) -> FoggedMap {
    let tiles = map
        .tiles()
        .iter()
        .enumerate()
        .map(|(index, tile)| {
            if fog.is_visible(index) {
                FoggedTile::Visible(*tile)
            } else if fog.is_explored(index) {
                FoggedTile::Explored(*tile)
            } else {
                FoggedTile::Hidden
            }
        })
        .collect();

    FoggedMap {
        width: map.width(),
        height: map.height(),
        tiles,
    }
}

fn occupied_tiles(
    world: &mut World,
    ignore_entity: Option<Entity>,
) -> std::collections::HashSet<Position> {
    let mut occupied = std::collections::HashSet::new();

    let mut structures =
        world.query::<(Entity, &Position, Option<&FootprintComponent>, &Structure)>();
    for (entity, position, footprint, _structure) in structures.iter(world) {
        if Some(entity) == ignore_entity {
            continue;
        }
        let footprint = footprint
            .map(|footprint| footprint.0)
            .unwrap_or(Footprint::new(1, 1));
        occupied.extend(structure_tiles(*position, footprint));
    }

    let mut units = world.query::<(Entity, &Position, &Unit)>();
    for (entity, position, _unit) in units.iter(world) {
        if Some(entity) == ignore_entity {
            continue;
        }
        occupied.insert(*position);
    }

    occupied
}

fn structure_tiles(origin: Position, footprint: Footprint) -> Vec<Position> {
    let mut tiles =
        Vec::with_capacity(usize::from(footprint.width) * usize::from(footprint.height));
    for y in origin.y..origin.y + i32::from(footprint.height) {
        for x in origin.x..origin.x + i32::from(footprint.width) {
            tiles.push(Position::new(x, y));
        }
    }
    tiles
}

fn ring_positions(origin: Position, footprint: Footprint) -> Vec<Position> {
    let left = origin.x - 1;
    let right = origin.x + i32::from(footprint.width);
    let top = origin.y - 1;
    let bottom = origin.y + i32::from(footprint.height);
    let mut ring = Vec::new();

    for x in left..=right {
        ring.push(Position::new(x, top));
        ring.push(Position::new(x, bottom));
    }
    for y in origin.y..origin.y + i32::from(footprint.height) {
        ring.push(Position::new(left, y));
        ring.push(Position::new(right, y));
    }

    ring
}

fn is_cardinal_step(dx: i32, dy: i32) -> bool {
    (dx.abs() == 1 && dy == 0) || (dx == 0 && dy.abs() == 1)
}

fn is_adjacent(a: Position, b: Position) -> bool {
    (a.x - b.x).abs() + (a.y - b.y).abs() == 1
}

fn adjacent_positions(position: Position) -> [Position; 4] {
    [
        Position::new(position.x, position.y - 1),
        Position::new(position.x + 1, position.y),
        Position::new(position.x, position.y + 1),
        Position::new(position.x - 1, position.y),
    ]
}

fn structure_max_health(kind: StructureKind) -> u16 {
    match kind {
        StructureKind::Core => 12,
        StructureKind::Barracks => 8,
        StructureKind::SupplyDepot => 5,
    }
}

fn next_worker_cost(workers_trained: u32) -> u32 {
    match workers_trained {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => {
            let mut prev = 2;
            let mut current = 3;
            for _ in 3..=workers_trained {
                let next = prev + current;
                prev = current;
                current = next;
            }
            current
        }
    }
}

fn troop_count_for_player(world: &mut World, player: PlayerId) -> u32 {
    let mut query = world.query::<(&Owner, &Unit)>();
    query
        .iter(world)
        .filter(|(owner, unit)| owner.0 == player && unit.kind != UnitKind::Worker)
        .count() as u32
}

fn troop_cap_for_player(world: &mut World, player: PlayerId) -> u32 {
    let mut supply_depots = 0u32;
    let mut query = world.query::<(&Owner, &Structure)>();
    for (owner, structure) in query.iter(world) {
        if owner.0 == player && structure.kind == StructureKind::SupplyDepot {
            supply_depots += 1;
        }
    }

    4 + supply_depots * 4
}

fn unit_vision_radius(kind: UnitKind) -> u16 {
    match kind {
        UnitKind::Worker => 7,
        UnitKind::Militia => 6,
        UnitKind::Archer => 7,
    }
}

fn find_entity_at_position(
    world: &mut World,
    position: Position,
    ignore_entity: Option<Entity>,
) -> Option<Entity> {
    let mut query = world.query::<(Entity, &Position, Option<&FootprintComponent>)>();
    query.iter(world).find_map(|(entity, origin, footprint)| {
        if Some(entity) == ignore_entity {
            return None;
        }
        let footprint = footprint
            .map(|footprint| footprint.0)
            .unwrap_or(Footprint::new(1, 1));
        if structure_tiles(*origin, footprint).contains(&position) {
            Some(entity)
        } else {
            None
        }
    })
}

fn entity_owner_kind(world: &mut World, entity: Entity) -> Option<(PlayerId, Option<UnitKind>)> {
    let entity_ref = world.get_entity(entity).ok()?;
    let owner = *entity_ref.get::<Owner>()?;
    let unit_kind = entity_ref.get::<Unit>().map(|unit| unit.kind);
    Some((owner.0, unit_kind))
}

fn bfs_next_step_to_adjacent_stone(
    map: &WorldMap,
    start: Position,
    occupied: &std::collections::HashSet<Position>,
) -> Option<Position> {
    use std::collections::{HashMap, HashSet, VecDeque};

    if adjacent_positions(start)
        .into_iter()
        .any(|position| map.tile_at(position) == Some(TileKind::Stone))
    {
        return None;
    }

    let mut visited = HashSet::from([start]);
    let mut parents = HashMap::<Position, Position>::new();
    let mut queue = VecDeque::from([start]);
    let mut goal = None;

    while let Some(current) = queue.pop_front() {
        for next in adjacent_positions(current) {
            if visited.contains(&next)
                || map.tile_at(next) != Some(TileKind::Floor)
                || occupied.contains(&next)
            {
                continue;
            }

            visited.insert(next);
            parents.insert(next, current);
            if adjacent_positions(next)
                .into_iter()
                .any(|target| map.tile_at(target) == Some(TileKind::Stone))
            {
                goal = Some(next);
                break;
            }

            queue.push_back(next);
        }

        if goal.is_some() {
            break;
        }
    }

    let mut step = goal?;
    while let Some(parent) = parents.get(&step).copied() {
        if parent == start {
            return Some(step);
        }
        step = parent;
    }

    None
}

fn bfs_next_step_to_enemy_range(
    world: &mut World,
    owner: PlayerId,
    start: Position,
    range: u16,
    occupied: &std::collections::HashSet<Position>,
) -> Option<Position> {
    use std::collections::{HashMap, HashSet, VecDeque};

    let map = world.resource::<MapResource>().0.clone();
    let enemy_tiles = enemy_target_tiles(world, owner);
    if enemy_tiles.is_empty() {
        return None;
    }

    let range = i32::from(range);
    if enemy_tiles.iter().any(|tile| {
        let distance = (start.x - tile.x).abs() + (start.y - tile.y).abs();
        distance <= range
    }) {
        return None;
    }

    let mut visited = HashSet::from([start]);
    let mut parents = HashMap::<Position, Position>::new();
    let mut queue = VecDeque::from([start]);
    let mut goal = None;

    while let Some(current) = queue.pop_front() {
        for next in adjacent_positions(current) {
            if visited.contains(&next)
                || map.tile_at(next) != Some(TileKind::Floor)
                || occupied.contains(&next)
            {
                continue;
            }

            visited.insert(next);
            parents.insert(next, current);
            if enemy_tiles.iter().any(|tile| {
                let distance = (next.x - tile.x).abs() + (next.y - tile.y).abs();
                distance <= range
            }) {
                goal = Some(next);
                break;
            }

            queue.push_back(next);
        }

        if goal.is_some() {
            break;
        }
    }

    let mut step = goal?;
    while let Some(parent) = parents.get(&step).copied() {
        if parent == start {
            return Some(step);
        }
        step = parent;
    }

    None
}

fn enemy_target_tiles(world: &mut World, owner: PlayerId) -> Vec<Position> {
    let mut query = world.query::<(
        &Owner,
        &Position,
        Option<&FootprintComponent>,
        Option<&Health>,
    )>();
    query
        .iter(world)
        .filter_map(|(target_owner, position, footprint, health)| {
            if target_owner.0 == owner || health.map(|health| health.current == 0).unwrap_or(false)
            {
                return None;
            }

            let footprint = footprint
                .map(|footprint| footprint.0)
                .unwrap_or(Footprint::new(1, 1));
            Some(structure_tiles(*position, footprint))
        })
        .flatten()
        .collect()
}

fn nearest_enemy_in_range(
    world: &mut World,
    owner: PlayerId,
    position: Position,
    range: u16,
) -> Option<(Entity, u16)> {
    let max_distance = i32::from(range);
    let mut query = world.query::<(
        Entity,
        &Owner,
        &Position,
        Option<&FootprintComponent>,
        Option<&Health>,
    )>();
    query
        .iter(world)
        .filter_map(
            |(entity, target_owner, target_position, footprint, health)| {
                if target_owner.0 == owner
                    || health.map(|health| health.current == 0).unwrap_or(false)
                {
                    return None;
                }

                let footprint = footprint
                    .map(|footprint| footprint.0)
                    .unwrap_or(Footprint::new(1, 1));
                structure_tiles(*target_position, footprint)
                    .into_iter()
                    .map(|tile| {
                        let distance = (position.x - tile.x).abs() + (position.y - tile.y).abs();
                        (entity, distance as u16)
                    })
                    .filter(|(_, distance)| i32::from(*distance) <= max_distance)
                    .min_by_key(|(_, distance)| *distance)
            },
        )
        .min_by_key(|(_, distance)| *distance)
}

fn validate_lobby_code(code: &str) -> Result<(), LobbyError> {
    let normalized = code.trim();
    if normalized.len() < 4 || normalized.len() > 8 {
        return Err(LobbyError::bad_request(
            "lobby code must be 4 to 8 characters",
        ));
    }
    if !normalized
        .chars()
        .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
    {
        return Err(LobbyError::bad_request(
            "lobby code must use uppercase letters and digits",
        ));
    }
    Ok(())
}

fn normalize_player_name(player_name: String) -> Result<String, LobbyError> {
    let normalized = player_name.trim().to_string();
    if normalized.is_empty() {
        return Err(LobbyError::bad_request("player name cannot be empty"));
    }
    if normalized.len() > 24 {
        return Err(LobbyError::bad_request("player name is too long"));
    }
    Ok(normalized)
}

fn make_session_token(code: &str, player_name: &str, slot: u8) -> String {
    let hash = stable_hash64(&[code, player_name, &slot.to_string(), "session"]);
    format!("{hash:016x}")
}

fn stable_hash64(parts: &[&str]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for part in parts {
        for byte in part.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x1000_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

fn command_message(command: &PlayerCommand) -> String {
    match command {
        PlayerCommand::MoveUnit { .. } => "Unit moved".to_string(),
        PlayerCommand::AttackMoveUnit { .. } => "Attack-move order issued".to_string(),
        PlayerCommand::ToggleHoldPosition { .. } => "Unit stance changed".to_string(),
        PlayerCommand::Mine { .. } => "Mining action resolved".to_string(),
        PlayerCommand::Build { structure, .. } => {
            format!("{} placed", structure.label())
        }
        PlayerCommand::TrainWorker { .. } => "Worker trained".to_string(),
        PlayerCommand::TrainTroop { kind, .. } => {
            format!("{} trained", kind.label())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn_unit_for_test(
        world: &mut World,
        owner: PlayerId,
        position: Position,
        kind: UnitKind,
    ) -> Entity {
        let network_id = allocate_network_id(world);
        world
            .spawn((
                NetworkId(network_id),
                Owner(owner),
                position,
                VisionRadius(unit_vision_radius(kind)),
                Health {
                    current: kind.max_health(),
                    max: kind.max_health(),
                },
                Unit { kind },
                UnitOrders {
                    mode: UnitOrderMode::Aggressive,
                },
            ))
            .id()
    }

    fn spawn_structure_for_test(
        world: &mut World,
        owner: PlayerId,
        position: Position,
        kind: StructureKind,
    ) -> Entity {
        let network_id = allocate_network_id(world);
        let footprint = Footprint::new(kind.width(), kind.height());
        world
            .spawn((
                NetworkId(network_id),
                Owner(owner),
                position,
                VisionRadius(7),
                FootprintComponent(footprint),
                Health {
                    current: structure_max_health(kind),
                    max: structure_max_health(kind),
                },
                Structure { kind },
            ))
            .id()
    }

    #[test]
    fn spawns_players_far_apart() {
        let server = GameServer::new_1v1(MatchConfig::duel(42));
        let spawns = server.player_spawns();
        let distance_squared = spawns[0]
            .room
            .center()
            .distance_squared(spawns[1].room.center());

        assert!(distance_squared >= 32 * 32);
    }

    #[test]
    fn generates_caves_outside_spawn_rooms() {
        let server = GameServer::new_1v1(MatchConfig::duel(7));
        let map = server.map();
        let spawns = server.player_spawns();

        let mut cave_floor_tiles = 0usize;
        for y in 0..i32::from(map.height()) {
            for x in 0..i32::from(map.width()) {
                let position = Position::new(x, y);
                let in_spawn = spawns.iter().any(|spawn| spawn.room.contains(position));
                if !in_spawn && map.tile_at(position) == Some(TileKind::Floor) {
                    cave_floor_tiles += 1;
                }
            }
        }

        assert!(cave_floor_tiles > 0);
    }

    #[test]
    fn fog_of_war_hides_enemy_starting_entities() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(99));
        let packet = server.player_packet(PlayerId(0)).unwrap();

        assert!(
            packet
                .entities
                .iter()
                .all(|entity| entity.owner == PlayerId(0))
        );
        assert!(
            packet
                .map
                .tiles
                .iter()
                .any(|tile| matches!(tile, FoggedTile::Hidden))
        );
        assert!(
            packet
                .map
                .tiles
                .iter()
                .any(|tile| matches!(tile, FoggedTile::Visible(_)))
        );
    }

    #[test]
    fn snapshot_roundtrip_preserves_world_state() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(1234));
        server.tick();
        server.tick();

        let snapshot = server.snapshot();
        let mut restored = GameServer::from_snapshot(snapshot.clone());

        assert_eq!(snapshot, restored.snapshot());
        assert_eq!(
            server.player_packet(PlayerId(0)).unwrap(),
            restored.player_packet(PlayerId(0)).unwrap()
        );
    }

    #[test]
    fn lobby_join_starts_match_and_returns_fogged_packet() {
        let (mut lobby, host) = LobbyState::create(
            "ABCD12".to_string(),
            CreateLobbyRequest {
                player_name: "Host".to_string(),
            },
        )
        .unwrap();
        assert!(!host.lobby.started);

        let guest = lobby
            .join(JoinLobbyRequest {
                player_name: "Guest".to_string(),
            })
            .unwrap();

        assert!(guest.lobby.started);
        assert!(guest.packet.is_some());
        assert!(
            guest
                .packet
                .unwrap()
                .map
                .tiles
                .iter()
                .any(|tile| matches!(tile, FoggedTile::Hidden))
        );
    }

    #[test]
    fn lobby_status_rejects_bad_token() {
        let (mut lobby, _) = LobbyState::create(
            "ABCD12".to_string(),
            CreateLobbyRequest {
                player_name: "Host".to_string(),
            },
        )
        .unwrap();

        let error = lobby
            .status(Some(&SessionAuth {
                player_id: PlayerId(0),
                session_token: "wrong".to_string(),
            }))
            .unwrap_err();

        assert_eq!(error.status, 401);
    }

    #[test]
    fn authoritative_commands_move_and_mine_worker() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(5));
        let room = server.player_spawns()[0].room;
        let worker_start = Position::new(room.x + 1, room.y + 1);
        let move_target = Position::new(room.x + 2, room.y + 1);
        let mine_target = Position::new(room.x + 3, room.y + 1);
        let (worker_entity, worker_id) = {
            let mut query = server.world.query::<(Entity, &NetworkId, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, _, owner, unit)| owner.0 == PlayerId(0) && unit.kind == UnitKind::Worker)
                .map(|(entity, network_id, _, _)| (entity, network_id.0))
                .unwrap()
        };

        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(worker_start, TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(move_target, TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(mine_target, TileKind::Stone);
        if let Ok(mut worker) = server.world.get_entity_mut(worker_entity) {
            worker.insert(worker_start);
        }

        let _packet = server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::MoveUnit {
                    entity_id: worker_id,
                    dx: 1,
                    dy: 0,
                },
            )
            .unwrap();
        let mined = server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::Mine {
                    entity_id: worker_id,
                    target: mine_target,
                },
            )
            .unwrap();

        assert_eq!(mined.stone, 4);
        assert!(matches!(
            tile_at_packet(&mined, mine_target),
            Some(FoggedTile::Visible(TileKind::Floor))
        ));
    }

    #[test]
    fn authoritative_commands_build_and_train_from_core() {
        let (mut lobby, host) = LobbyState::create(
            "ABCD12".to_string(),
            CreateLobbyRequest {
                player_name: "Host".to_string(),
            },
        )
        .unwrap();
        let _guest = lobby
            .join(JoinLobbyRequest {
                player_name: "Guest".to_string(),
            })
            .unwrap();

        let packet = lobby.player_packet(&host.auth).unwrap();
        let core = packet
            .entities
            .iter()
            .find(|entity| {
                entity.owner == PlayerId(0) && entity.structure == Some(StructureKind::Core)
            })
            .unwrap()
            .clone();

        let trained = lobby
            .apply_command(
                &host.auth,
                &PlayerCommand::TrainWorker {
                    structure_id: core.network_id,
                },
            )
            .unwrap()
            .packet;
        let worker_count = trained
            .entities
            .iter()
            .filter(|entity| entity.owner == PlayerId(0) && entity.unit == Some(UnitKind::Worker))
            .count();
        assert_eq!(worker_count, 2);
        assert_eq!(trained.stone, 2);

        let built = lobby
            .apply_command(
                &host.auth,
                &PlayerCommand::Build {
                    structure: StructureKind::SupplyDepot,
                    origin: Position::new(core.position.x - 3, core.position.y),
                },
            )
            .unwrap()
            .packet;

        assert_eq!(built.stone, 0);
        assert!(built.entities.iter().any(|entity| {
            entity.owner == PlayerId(0) && entity.structure == Some(StructureKind::SupplyDepot)
        }));
    }

    #[test]
    fn worker_costs_follow_fibonacci_growth_authoritatively() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(21));
        let core = {
            let mut query = server.world.query::<(&NetworkId, &Owner, &Structure)>();
            query
                .iter(&server.world)
                .find(|(_, owner, structure)| {
                    owner.0 == PlayerId(0) && structure.kind == StructureKind::Core
                })
                .map(|(network_id, _, _)| network_id.0)
                .unwrap()
        };

        server.world.resource_mut::<StoneStockpile>().by_player[0] = 32;

        let first = server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::TrainWorker { structure_id: core },
            )
            .unwrap();
        let second = server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::TrainWorker { structure_id: core },
            )
            .unwrap();
        let third = server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::TrainWorker { structure_id: core },
            )
            .unwrap();

        assert_eq!(first.stone, 31);
        assert_eq!(first.next_worker_cost, 2);
        assert_eq!(second.stone, 29);
        assert_eq!(second.next_worker_cost, 3);
        assert_eq!(third.stone, 26);
        assert_eq!(third.next_worker_cost, 5);
    }

    #[test]
    fn barracks_can_train_troops_authoritatively() {
        let (mut lobby, host) = LobbyState::create(
            "ABCD12".to_string(),
            CreateLobbyRequest {
                player_name: "Host".to_string(),
            },
        )
        .unwrap();
        let _guest = lobby
            .join(JoinLobbyRequest {
                player_name: "Guest".to_string(),
            })
            .unwrap();

        let packet = lobby.player_packet(&host.auth).unwrap();
        let core = packet
            .entities
            .iter()
            .find(|entity| {
                entity.owner == PlayerId(0) && entity.structure == Some(StructureKind::Core)
            })
            .unwrap()
            .clone();

        let mut packet = packet;
        for _ in 0..32 {
            if packet.stone >= 7 {
                break;
            }
            packet = lobby.status(Some(&host.auth)).unwrap().packet.unwrap();
        }

        assert!(
            packet.stone >= 7,
            "expected worker automation to mine enough stone for barracks and militia training"
        );

        let packet = lobby
            .apply_command(
                &host.auth,
                &PlayerCommand::Build {
                    structure: StructureKind::Barracks,
                    origin: Position::new(core.position.x - 5, core.position.y),
                },
            )
            .unwrap()
            .packet;

        let barracks = packet
            .entities
            .iter()
            .find(|entity| {
                entity.owner == PlayerId(0) && entity.structure == Some(StructureKind::Barracks)
            })
            .unwrap()
            .clone();

        let trained = lobby
            .apply_command(
                &host.auth,
                &PlayerCommand::TrainTroop {
                    structure_id: barracks.network_id,
                    kind: UnitKind::Militia,
                },
            )
            .unwrap()
            .packet;

        assert!(trained
            .entities
            .iter()
            .any(|entity| entity.owner == PlayerId(0) && entity.unit == Some(UnitKind::Militia)));
    }

    #[test]
    fn troop_cap_is_enforced_authoritatively() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(22));
        let room = server.player_spawns()[0].room;
        let barracks_origin = Position::new(room.x + 8, room.y + 1);

        server.world.resource_mut::<StoneStockpile>().by_player[0] = 64;
        assert!(server.can_place_structure(
            barracks_origin,
            Footprint::new(
                StructureKind::Barracks.width(),
                StructureKind::Barracks.height(),
            ),
        ));
        server
            .build_structure(PlayerId(0), StructureKind::Barracks, barracks_origin)
            .unwrap();

        let barracks = {
            let mut query = server.world.query::<(&NetworkId, &Owner, &Structure)>();
            query
                .iter(&server.world)
                .find(|(_, owner, structure)| {
                    owner.0 == PlayerId(0) && structure.kind == StructureKind::Barracks
                })
                .map(|(network_id, _, _)| network_id.0)
                .unwrap()
        };

        for _ in 0..4 {
            server
                .train_troop(PlayerId(0), barracks, UnitKind::Militia)
                .unwrap();
        }

        let error = server
            .train_troop(PlayerId(0), barracks, UnitKind::Militia)
            .unwrap_err();

        assert_eq!(error.status, 409);
        assert_eq!(error.message, "troop cap reached");
    }

    #[test]
    fn combat_units_attack_enemy_units_authoritatively() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(11));
        let room = server.player_spawns()[0].room;
        let militia_position = Position::new(room.x + 1, room.y + 1);
        let enemy_position = Position::new(room.x + 2, room.y + 1);
        let enemy_mine_target = Position::new(room.x + 3, room.y + 1);
        let enemy_worker = {
            let mut query = server.world.query::<(Entity, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, owner, unit)| owner.0 == PlayerId(1) && unit.kind == UnitKind::Worker)
                .map(|(entity, _, _)| entity)
                .unwrap()
        };

        spawn_unit(
            &mut server.world,
            PlayerId(0),
            militia_position,
            UnitKind::Militia,
        );
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(enemy_mine_target, TileKind::Stone);
        if let Ok(mut enemy) = server.world.get_entity_mut(enemy_worker) {
            enemy.insert(enemy_position);
        }

        server.run_combat_automation();

        assert!(!server.world.entities().contains(enemy_worker));
    }

    #[test]
    fn workers_cannot_attack_by_moving_into_enemy_units() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(31));
        let room = server.player_spawns()[0].room;
        let worker_position = Position::new(room.x + 1, room.y + 1);
        let enemy_position = Position::new(room.x + 2, room.y + 1);

        let (worker_entity, worker_id) = {
            let mut query = server.world.query::<(Entity, &NetworkId, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, _, owner, unit)| owner.0 == PlayerId(0) && unit.kind == UnitKind::Worker)
                .map(|(entity, network_id, _, _)| (entity, network_id.0))
                .unwrap()
        };
        let enemy_worker = {
            let mut query = server.world.query::<(Entity, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, owner, unit)| owner.0 == PlayerId(1) && unit.kind == UnitKind::Worker)
                .map(|(entity, _, _)| entity)
                .unwrap()
        };

        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(worker_position, TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(enemy_position, TileKind::Floor);
        if let Ok(mut worker) = server.world.get_entity_mut(worker_entity) {
            worker.insert(worker_position);
        }
        if let Ok(mut worker) = server.world.get_entity_mut(enemy_worker) {
            worker.insert(enemy_position);
        }

        let error = server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::MoveUnit {
                    entity_id: worker_id,
                    dx: 1,
                    dy: 0,
                },
            )
            .unwrap_err();

        assert_eq!(error.status, 409);
        assert_eq!(error.message, "workers cannot attack");
        assert!(server.world.entities().contains(enemy_worker));
    }

    #[test]
    fn commanded_troops_attack_enemies_without_moving_into_their_tile() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(32));
        let room = server.player_spawns()[0].room;
        let militia_position = Position::new(room.x + 1, room.y + 1);
        let enemy_position = Position::new(room.x + 2, room.y + 1);

        let enemy_worker = {
            let mut query = server.world.query::<(Entity, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, owner, unit)| owner.0 == PlayerId(1) && unit.kind == UnitKind::Worker)
                .map(|(entity, _, _)| entity)
                .unwrap()
        };

        let militia_id = allocate_network_id(&mut server.world);
        let militia = server
            .world
            .spawn((
                NetworkId(militia_id),
                Owner(PlayerId(0)),
                militia_position,
                VisionRadius(unit_vision_radius(UnitKind::Militia)),
                Health {
                    current: UnitKind::Militia.max_health(),
                    max: UnitKind::Militia.max_health(),
                },
                Unit {
                    kind: UnitKind::Militia,
                },
            ))
            .id();

        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(militia_position, TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(enemy_position, TileKind::Floor);
        if let Ok(mut worker) = server.world.get_entity_mut(enemy_worker) {
            worker.insert(enemy_position);
        }

        server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::MoveUnit {
                    entity_id: militia_id,
                    dx: 1,
                    dy: 0,
                },
            )
            .unwrap();

        assert!(!server.world.entities().contains(enemy_worker));
        let militia_position_after = server.world.get::<Position>(militia).copied().unwrap();
        assert_eq!(militia_position_after, militia_position);
    }

    #[test]
    fn workers_on_hold_do_not_auto_mine_or_move() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(35));
        let room = server.player_spawns()[0].room;
        let worker_position = Position::new(room.x + 1, room.y + 1);
        let stone_position = Position::new(room.x + 4, room.y + 1);

        let (worker_entity, worker_id) = {
            let mut query = server.world.query::<(Entity, &NetworkId, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, _, owner, unit)| owner.0 == PlayerId(0) && unit.kind == UnitKind::Worker)
                .map(|(entity, network_id, _, _)| (entity, network_id.0))
                .unwrap()
        };

        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(worker_position, TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(Position::new(room.x + 2, room.y + 1), TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(Position::new(room.x + 3, room.y + 1), TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(stone_position, TileKind::Stone);
        if let Ok(mut worker) = server.world.get_entity_mut(worker_entity) {
            worker.insert(worker_position);
        }

        server.toggle_hold_position(PlayerId(0), worker_id).unwrap();
        server.run_scheduler_turn();

        let position_after = server
            .world
            .get::<Position>(worker_entity)
            .copied()
            .unwrap();
        assert_eq!(position_after, worker_position);
        assert_eq!(server.world.resource::<StoneStockpile>().by_player[0], 3);
    }

    #[test]
    fn aggressive_troops_advance_toward_enemy_structures() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(36));
        let room = server.player_spawns()[0].room;
        let militia_position = Position::new(room.x + 1, room.y + 1);
        let target_origin = Position::new(room.x + 4, room.y + 1);

        let militia = spawn_unit_for_test(
            &mut server.world,
            PlayerId(0),
            militia_position,
            UnitKind::Militia,
        );
        spawn_structure_for_test(
            &mut server.world,
            PlayerId(1),
            target_origin,
            StructureKind::SupplyDepot,
        );
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(militia_position, TileKind::Floor);
        for x in militia_position.x + 1..target_origin.x {
            server
                .world
                .resource_mut::<MapResource>()
                .0
                .set_tile(Position::new(x, militia_position.y), TileKind::Floor);
        }

        server.run_scheduler_turn();

        let position_after = server.world.get::<Position>(militia).copied().unwrap();
        assert_eq!(position_after, Position::new(room.x + 2, room.y + 1));
    }

    #[test]
    fn hold_position_prevents_troops_from_advancing() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(37));
        let room = server.player_spawns()[0].room;
        let militia_position = Position::new(room.x + 1, room.y + 1);
        let target_origin = Position::new(room.x + 4, room.y + 1);

        let militia = spawn_unit_for_test(
            &mut server.world,
            PlayerId(0),
            militia_position,
            UnitKind::Militia,
        );
        let militia_id = server.world.get::<NetworkId>(militia).unwrap().0;
        spawn_structure_for_test(
            &mut server.world,
            PlayerId(1),
            target_origin,
            StructureKind::SupplyDepot,
        );
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(militia_position, TileKind::Floor);
        for x in militia_position.x + 1..target_origin.x {
            server
                .world
                .resource_mut::<MapResource>()
                .0
                .set_tile(Position::new(x, militia_position.y), TileKind::Floor);
        }

        server
            .toggle_hold_position(PlayerId(0), militia_id)
            .unwrap();
        server.run_scheduler_turn();

        let position_after = server.world.get::<Position>(militia).copied().unwrap();
        assert_eq!(position_after, militia_position);
        assert_eq!(
            server.world.get::<UnitOrders>(militia).unwrap().mode,
            UnitOrderMode::HoldPosition
        );
    }

    #[test]
    fn attack_move_clears_hold_and_advances_troops() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(38));
        let room = server.player_spawns()[0].room;
        let militia_position = Position::new(room.x + 1, room.y + 1);
        let target_origin = Position::new(room.x + 4, room.y + 1);

        let militia = spawn_unit_for_test(
            &mut server.world,
            PlayerId(0),
            militia_position,
            UnitKind::Militia,
        );
        let militia_id = server.world.get::<NetworkId>(militia).unwrap().0;
        spawn_structure_for_test(
            &mut server.world,
            PlayerId(1),
            target_origin,
            StructureKind::SupplyDepot,
        );
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(militia_position, TileKind::Floor);
        for x in militia_position.x + 1..target_origin.x {
            server
                .world
                .resource_mut::<MapResource>()
                .0
                .set_tile(Position::new(x, militia_position.y), TileKind::Floor);
        }

        server
            .toggle_hold_position(PlayerId(0), militia_id)
            .unwrap();
        server
            .apply_command(
                PlayerId(0),
                &PlayerCommand::AttackMoveUnit {
                    entity_id: militia_id,
                    dx: 1,
                    dy: 0,
                },
            )
            .unwrap();

        let position_after = server.world.get::<Position>(militia).copied().unwrap();
        assert_eq!(position_after, Position::new(room.x + 2, room.y + 1));
        assert_eq!(
            server.world.get::<UnitOrders>(militia).unwrap().mode,
            UnitOrderMode::Aggressive
        );
    }

    #[test]
    fn workers_do_not_fight_back_when_attacked() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(33));
        let room = server.player_spawns()[0].room;
        let worker_position = Position::new(room.x + 1, room.y + 1);
        let enemy_position = Position::new(room.x + 2, room.y + 1);

        let player_worker = {
            let mut query = server.world.query::<(Entity, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, owner, unit)| owner.0 == PlayerId(0) && unit.kind == UnitKind::Worker)
                .map(|(entity, _, _)| entity)
                .unwrap()
        };
        let enemy_worker = {
            let mut query = server.world.query::<(Entity, &Owner, &Unit)>();
            query
                .iter(&server.world)
                .find(|(_, owner, unit)| owner.0 == PlayerId(1) && unit.kind == UnitKind::Worker)
                .map(|(entity, _, _)| entity)
                .unwrap()
        };
        let militia_id = allocate_network_id(&mut server.world);

        let militia = server
            .world
            .spawn((
                NetworkId(militia_id),
                Owner(PlayerId(1)),
                enemy_position,
                VisionRadius(unit_vision_radius(UnitKind::Militia)),
                Health {
                    current: UnitKind::Militia.max_health(),
                    max: UnitKind::Militia.max_health(),
                },
                Unit {
                    kind: UnitKind::Militia,
                },
            ))
            .id();
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(worker_position, TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(enemy_position, TileKind::Floor);
        if let Ok(mut worker) = server.world.get_entity_mut(player_worker) {
            worker.insert(worker_position);
        }
        let _ = server.world.despawn(enemy_worker);

        server
            .apply_command(
                PlayerId(1),
                &PlayerCommand::MoveUnit {
                    entity_id: militia_id,
                    dx: -1,
                    dy: 0,
                },
            )
            .unwrap();

        assert!(!server.world.entities().contains(player_worker));
        let militia_health = *server.world.get::<Health>(militia).unwrap();
        assert_eq!(militia_health.current, militia_health.max);
    }

    #[test]
    fn combat_troops_trade_hits_when_in_range() {
        let mut server = GameServer::new_1v1(MatchConfig::duel(34));
        let room = server.player_spawns()[0].room;
        let left = Position::new(room.x + 1, room.y + 1);
        let right = Position::new(room.x + 2, room.y + 1);

        spawn_unit(&mut server.world, PlayerId(0), left, UnitKind::Militia);
        spawn_unit(&mut server.world, PlayerId(1), right, UnitKind::Militia);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(left, TileKind::Floor);
        server
            .world
            .resource_mut::<MapResource>()
            .0
            .set_tile(right, TileKind::Floor);

        server.run_scheduler_turn();

        let mut militia_query = server.world.query::<(&Owner, &Unit, &Health)>();
        let player_health = militia_query
            .iter(&server.world)
            .find(|(owner, unit, _)| owner.0 == PlayerId(0) && unit.kind == UnitKind::Militia)
            .map(|(_, _, health)| health.current)
            .unwrap();
        let enemy_health = militia_query
            .iter(&server.world)
            .find(|(owner, unit, _)| owner.0 == PlayerId(1) && unit.kind == UnitKind::Militia)
            .map(|(_, _, health)| health.current)
            .unwrap();

        assert_eq!(player_health, 2);
        assert_eq!(enemy_health, 2);
    }

    #[test]
    fn status_advances_worker_automation() {
        let (mut lobby, host) = LobbyState::create(
            "ABCD12".to_string(),
            CreateLobbyRequest {
                player_name: "Host".to_string(),
            },
        )
        .unwrap();
        let _guest = lobby
            .join(JoinLobbyRequest {
                player_name: "Guest".to_string(),
            })
            .unwrap();

        let before = lobby.player_packet(&host.auth).unwrap();
        let after = lobby.status(Some(&host.auth)).unwrap().packet.unwrap();

        let before_worker = before
            .entities
            .iter()
            .find(|entity| entity.owner == PlayerId(0) && entity.unit == Some(UnitKind::Worker))
            .unwrap();
        let after_worker = after
            .entities
            .iter()
            .find(|entity| entity.network_id == before_worker.network_id)
            .unwrap();

        assert_ne!(before.tick, after.tick);
        assert_ne!(before_worker.position, after_worker.position);
    }

    #[test]
    fn packet_polls_advance_authoritative_scheduler() {
        let (mut lobby, host) = LobbyState::create(
            "ABCD12".to_string(),
            CreateLobbyRequest {
                player_name: "Host".to_string(),
            },
        )
        .unwrap();
        let _guest = lobby
            .join(JoinLobbyRequest {
                player_name: "Guest".to_string(),
            })
            .unwrap();

        let before = lobby.player_packet(&host.auth).unwrap();
        let after = lobby.player_packet(&host.auth).unwrap();

        assert!(after.tick > before.tick);
    }

    fn tile_at_packet(packet: &PlayerPacket, position: Position) -> Option<FoggedTile> {
        if position.x < 0
            || position.y < 0
            || position.x >= i32::from(packet.map.width)
            || position.y >= i32::from(packet.map.height)
        {
            return None;
        }
        let index = position.y as usize * usize::from(packet.map.width) + position.x as usize;
        Some(packet.map.tiles[index])
    }
}
