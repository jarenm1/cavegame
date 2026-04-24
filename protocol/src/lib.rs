#![forbid(unsafe_code)]

use bevy_ecs::prelude::Component;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

impl Position {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn distance_squared(self, other: Self) -> i32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileKind {
    Bedrock,
    Stone,
    Floor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

impl PlayerId {
    pub fn index(self) -> usize {
        usize::from(self.0)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthSnapshot {
    pub current: u16,
    pub max: u16,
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
pub struct CreateLobbyRequest {
    pub player_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinLobbyRequest {
    pub player_name: String,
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
pub struct CommandResponse {
    pub lobby: LobbyInfo,
    pub packet: PlayerPacket,
    pub message: String,
}
