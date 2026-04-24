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
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
}

impl Area {
    pub const fn new(x: i32, y: i32, width: u16, height: u16) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn center(self) -> Position {
        Position::new(
            self.x + i32::from(self.width / 2),
            self.y + i32::from(self.height / 2),
        )
    }

    pub fn contains(self, position: Position) -> bool {
        position.x >= self.x
            && position.y >= self.y
            && position.x < self.x + i32::from(self.width)
            && position.y < self.y + i32::from(self.height)
    }

    pub fn positions(self) -> Vec<Position> {
        let mut positions = Vec::with_capacity(usize::from(self.width) * usize::from(self.height));
        for y in self.y..self.y + i32::from(self.height) {
            for x in self.x..self.x + i32::from(self.width) {
                positions.push(Position::new(x, y));
            }
        }
        positions
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileKind {
    Bedrock,
    Stone,
    Floor,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldMap {
    width: u16,
    height: u16,
    tiles: Vec<TileKind>,
}

impl WorldMap {
    pub fn new_filled(width: u16, height: u16, fill: TileKind) -> Self {
        Self {
            width,
            height,
            tiles: vec![fill; usize::from(width) * usize::from(height)],
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub fn tiles(&self) -> &[TileKind] {
        &self.tiles
    }

    pub fn in_bounds(&self, position: Position) -> bool {
        position.x >= 0
            && position.y >= 0
            && position.x < i32::from(self.width)
            && position.y < i32::from(self.height)
    }

    pub fn index(&self, position: Position) -> Option<usize> {
        if !self.in_bounds(position) {
            return None;
        }

        Some(position.y as usize * usize::from(self.width) + position.x as usize)
    }

    pub fn tile_at(&self, position: Position) -> Option<TileKind> {
        self.index(position).map(|index| self.tiles[index])
    }

    pub fn set_tile(&mut self, position: Position, tile: TileKind) {
        if let Some(index) = self.index(position) {
            self.tiles[index] = tile;
        }
    }

    pub fn carve_area(&mut self, area: Area, tile: TileKind) {
        for position in area.positions() {
            self.set_tile(position, tile);
        }
    }

    pub fn count_tiles(&self, kind: TileKind) -> usize {
        self.tiles.iter().filter(|tile| **tile == kind).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSpec {
    pub width: u16,
    pub height: u16,
    pub seed: u64,
}

impl Default for MapSpec {
    fn default() -> Self {
        Self {
            width: 96,
            height: 64,
            seed: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSpawn {
    pub room: Area,
    pub core: Area,
    pub unit_spawn: Position,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedMap {
    pub map: WorldMap,
    pub spawns: [PlayerSpawn; 2],
}

pub fn generate_1v1_map(spec: MapSpec) -> GeneratedMap {
    const ROOM_SIZE: u16 = 12;
    const CORE_SIZE: u16 = 4;

    let mut map = WorldMap::new_filled(spec.width, spec.height, TileKind::Stone);
    carve_bedrock_border(&mut map);
    carve_noise_caves(&mut map, spec.seed);

    let left_room = sample_room(spec, ROOM_SIZE, 0);
    let right_room = sample_separated_room(spec, ROOM_SIZE, left_room);
    let spawns = [left_room, right_room].map(|room| {
        let core = centered_area(room, CORE_SIZE, CORE_SIZE);
        let unit_spawn = Position::new(room.x + 2, room.y + i32::from(room.height / 2));
        PlayerSpawn {
            room,
            core,
            unit_spawn,
        }
    });

    for spawn in spawns {
        map.carve_area(spawn.room, TileKind::Floor);
    }

    GeneratedMap { map, spawns }
}

fn carve_bedrock_border(map: &mut WorldMap) {
    let width = i32::from(map.width());
    let height = i32::from(map.height());

    for x in 0..width {
        map.set_tile(Position::new(x, 0), TileKind::Bedrock);
        map.set_tile(Position::new(x, height - 1), TileKind::Bedrock);
    }

    for y in 0..height {
        map.set_tile(Position::new(0, y), TileKind::Bedrock);
        map.set_tile(Position::new(width - 1, y), TileKind::Bedrock);
    }
}

fn carve_noise_caves(map: &mut WorldMap, seed: u64) {
    let width = i32::from(map.width());
    let height = i32::from(map.height());

    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let position = Position::new(x, y);
            if tunnel_noise(seed, position) {
                map.set_tile(position, TileKind::Floor);
            }
        }
    }
}

fn tunnel_noise(seed: u64, position: Position) -> bool {
    let x = position.x as f32;
    let y = position.y as f32;
    let width_bias = smooth_value_noise(seed ^ 0x9E37_79B9_7F4A_7C15, x * 0.045, y * 0.045);
    let threshold = 0.017 + width_bias * 0.02;
    let vertical = (smooth_value_noise(seed ^ 0xA5A5_A5A5_A5A5_A5A5, x * 0.09, y * 0.028) - 0.5)
        .abs()
        < threshold;
    let horizontal = (smooth_value_noise(seed ^ 0x5A5A_5A5A_5A5A_5A5A, x * 0.028, y * 0.09) - 0.5)
        .abs()
        < threshold;
    vertical || horizontal
}

fn sample_room(spec: MapSpec, room_size: u16, salt: u64) -> Area {
    let min_margin = 3i32;
    let max_x = i32::from(spec.width) - i32::from(room_size) - min_margin - 1;
    let max_y = i32::from(spec.height) - i32::from(room_size) - min_margin - 1;

    let x_span = (max_x - min_margin + 1).max(1) as u64;
    let y_span = (max_y - min_margin + 1).max(1) as u64;

    let x = min_margin + (mix64(spec.seed ^ salt) % x_span) as i32;
    let y = min_margin
        + (mix64(spec.seed ^ salt.rotate_left(17) ^ 0xC0DE_0000_0000_0001) % y_span) as i32;
    Area::new(x, y, room_size, room_size)
}

fn sample_separated_room(spec: MapSpec, room_size: u16, first_room: Area) -> Area {
    let first_center = first_room.center();
    let min_distance = i32::from(spec.width.min(spec.height) / 2);
    let min_distance_squared = min_distance * min_distance;

    for attempt in 1..=128u64 {
        let candidate = sample_room(spec, room_size, 0xBEEF_0000_0000_0000 ^ attempt);
        if candidate.center().distance_squared(first_center) >= min_distance_squared {
            return candidate;
        }
    }

    let mirrored_x = i32::from(spec.width) - first_room.x - i32::from(room_size) - 1;
    let mirrored_y = i32::from(spec.height) - first_room.y - i32::from(room_size) - 1;
    Area::new(mirrored_x.max(2), mirrored_y.max(2), room_size, room_size)
}

fn centered_area(container: Area, width: u16, height: u16) -> Area {
    let x = container.x + (i32::from(container.width) - i32::from(width)) / 2;
    let y = container.y + (i32::from(container.height) - i32::from(height)) / 2;
    Area::new(x, y, width, height)
}

fn smooth_value_noise(seed: u64, x: f32, y: f32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let sx = smoothstep(x - x0 as f32);
    let sy = smoothstep(y - y0 as f32);

    let n00 = lattice_value(seed, x0, y0);
    let n10 = lattice_value(seed, x1, y0);
    let n01 = lattice_value(seed, x0, y1);
    let n11 = lattice_value(seed, x1, y1);

    let nx0 = lerp(n00, n10, sx);
    let nx1 = lerp(n01, n11, sx);
    lerp(nx0, nx1, sy)
}

fn lattice_value(seed: u64, x: i32, y: i32) -> f32 {
    let mixed = mix64(
        seed ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F),
    );
    let unit = (mixed >> 40) as u32;
    unit as f32 / ((1u32 << 24) - 1) as f32
}

fn smoothstep(value: f32) -> f32 {
    value * value * (3.0 - 2.0 * value)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}
