#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};

use bevy_ecs::prelude::*;
use ratatui::{layout::Rect, style::Color};

const MAP_WIDTH: i32 = 96;
const MAP_HEIGHT: i32 = 48;
const ROOM_SIZE: i32 = 12;
const CORE_SIZE: i32 = 4;
const MINING_TICKS: u16 = 60;
const WORKER_STEP_TICKS: u16 = 6;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderGlyph {
    pub ch: char,
    pub fg: Color,
    pub bg: Color,
    pub z: i32,
}

#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Name(pub String);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worker;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Troop {
    kind: TroopKind,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct PlayerMining {
    target: Position,
    progress_ticks: u16,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct WorkerTask {
    mode: WorkerMode,
    state: WorkerState,
    cargo_stone: u32,
    step_cooldown: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkerMode {
    Closest,
    Scout(ScoutLane),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ScoutLane {
    North,
    East,
    South,
    West,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Structure {
    kind: StructureKind,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct ConstructionSite {
    kind: StructureKind,
    stone_required: u32,
    stone_delivered: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkerState {
    Idle,
    MovingToMine {
        target: Position,
    },
    Mining {
        target: Position,
        progress_ticks: u16,
    },
    ReturningToCore,
    MovingToPickup {
        site: Entity,
    },
    MovingToBuild {
        site: Entity,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TileKind {
    Floor,
    StoneWall,
    BedrockWall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StructureKind {
    Barracks,
    SupplyDepot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TroopKind {
    Militia,
    Archer,
}

#[derive(Resource, Debug, Clone)]
struct MapData {
    width: i32,
    height: i32,
    tiles: Vec<TileKind>,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camera {
    pub width: u16,
    pub height: u16,
    origin_x: i32,
    origin_y: i32,
    mode: CameraMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CameraMode {
    FollowPlayer,
    FocusCore,
    FocusPoint(Position),
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorldClock {
    pub frames: u64,
}

#[derive(Resource, Debug, Clone)]
pub struct ChatLog {
    pub lines: Vec<String>,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct SelectionState {
    target: Option<SelectionTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionTarget {
    Core,
    Structure(Entity),
    Unit(Entity),
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct SpawnCounters {
    next_worker_id: u32,
    workers_built: u32,
    next_troop_id: u32,
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct StoneStockpile {
    stone: u32,
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct BuildState {
    menu_open: bool,
    preview: Option<BuildPreview>,
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct FocusMenuState {
    menu_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BuildPreview {
    kind: StructureKind,
    origin: Position,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct WorldLayout {
    room: Area,
    core: Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Debug, Clone)]
struct NavigationSnapshot {
    map: MapData,
    blocked: HashSet<Position>,
    occupied: HashSet<Position>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SiteSnapshot {
    kind: StructureKind,
    area: Area,
    stone_required: u32,
    stone_delivered: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitSelectionKind {
    Any,
    Worker,
    Troop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyledCell {
    pub ch: char,
    pub fg: Color,
    pub bg: Color,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameplaySnapshot {
    pub title: String,
    pub map_rows: Vec<Vec<StyledCell>>,
    pub panel_title: String,
    pub panel_lines: Vec<String>,
    pub chat_lines: Vec<String>,
}

pub fn bootstrap_world() -> World {
    let mut world = World::new();
    let layout = WorldLayout::new();

    world.insert_resource(MapData::from_layout(layout));
    world.insert_resource(Camera {
        width: 48,
        height: 24,
        origin_x: 0,
        origin_y: 0,
        mode: CameraMode::FollowPlayer,
    });
    world.insert_resource(WorldClock::default());
    world.insert_resource(ChatLog {
        lines: vec![
            "System: gameplay bootstrap ready".to_string(),
            "Guide: mine stone before creating workers and buildings".to_string(),
            "Guide: b opens build slots, f opens focus slots".to_string(),
            "Guide: choose a slot with 1-9, then Enter places the building".to_string(),
        ],
    });
    world.insert_resource(SelectionState { target: None });
    world.insert_resource(SpawnCounters {
        next_worker_id: 1,
        workers_built: 0,
        next_troop_id: 1,
    });
    world.insert_resource(StoneStockpile::default());
    world.insert_resource(BuildState::default());
    world.insert_resource(FocusMenuState::default());
    world.insert_resource(layout);

    world.spawn((
        Player,
        Name("Runner".to_string()),
        Position {
            x: layout.room.x + 1,
            y: layout.room.y + 1,
        },
        RenderGlyph {
            ch: '@',
            fg: Color::Yellow,
            bg: Color::Reset,
            z: 30,
        },
    ));

    world
}

pub fn build_schedule() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems(
        (
            advance_world_clock,
            assign_idle_workers,
            advance_player_mining,
            advance_workers,
            update_camera_origin,
        )
            .chain(),
    );
    schedule
}

pub fn set_viewport(world: &mut World, map_area: Rect) {
    let mut camera = world.resource_mut::<Camera>();
    camera.width = map_area.width.saturating_sub(2).max(1);
    camera.height = map_area.height.saturating_sub(2).max(1);
}

pub fn build_preview_active(world: &World) -> bool {
    world.resource::<BuildState>().preview.is_some()
}

pub fn build_menu_active(world: &World) -> bool {
    world.resource::<BuildState>().menu_open
}

pub fn focus_menu_active(world: &World) -> bool {
    world.resource::<FocusMenuState>().menu_open
}

pub fn open_build_menu(world: &mut World) {
    world.resource_mut::<BuildState>().menu_open = true;
    world.resource_mut::<FocusMenuState>().menu_open = false;
    push_chat_line(world, "System: build menu open".to_string());
}

pub fn open_focus_menu(world: &mut World) {
    world.resource_mut::<FocusMenuState>().menu_open = true;
    world.resource_mut::<BuildState>().menu_open = false;
    push_chat_line(world, "System: focus menu open".to_string());
}

pub fn choose_menu_slot(world: &mut World, slot: u8) {
    if build_menu_active(world) {
        world.resource_mut::<BuildState>().menu_open = false;
        match StructureKind::from_slot(slot) {
            Some(kind) => start_build_preview(world, kind),
            None => push_chat_line(
                world,
                format!("System: no building assigned to slot {}", slot),
            ),
        }
        return;
    }

    if focus_menu_active(world) {
        world.resource_mut::<FocusMenuState>().menu_open = false;
        match StructureKind::from_slot(slot) {
            Some(kind) => focus_structure_kind(world, kind),
            None => push_chat_line(
                world,
                format!("System: no focus target assigned to slot {}", slot),
            ),
        }
    }
}

pub fn move_build_preview(world: &mut World, dx: i32, dy: i32) {
    let Some(preview) = world.resource::<BuildState>().preview else {
        return;
    };

    let area = preview.area().translate(dx, dy);
    let clamped = clamp_area_to_map(area);
    world.resource_mut::<BuildState>().preview = Some(BuildPreview {
        kind: preview.kind,
        origin: Position {
            x: clamped.x,
            y: clamped.y,
        },
    });
}

pub fn confirm_build_preview(world: &mut World) {
    let Some(preview) = world.resource::<BuildState>().preview else {
        return;
    };

    if !can_place_structure(world, preview) {
        push_chat_line(world, "System: invalid building placement".to_string());
        return;
    }

    let area = preview.area();
    let cost = preview.kind.stone_cost();
    world.spawn((
        Position {
            x: area.x,
            y: area.y,
        },
        ConstructionSite {
            kind: preview.kind,
            stone_required: cost,
            stone_delivered: 0,
        },
    ));
    world.resource_mut::<BuildState>().preview = None;

    push_chat_line(
        world,
        format!(
            "System: placed {} construction site for {} stone",
            preview.kind.label(),
            cost
        ),
    );
}

pub fn cancel_build_preview(world: &mut World) {
    if world.resource::<BuildState>().preview.is_none() {
        return;
    }
    world.resource_mut::<BuildState>().preview = None;
    push_chat_line(world, "System: build preview cleared".to_string());
}

pub fn cancel_open_menu(world: &mut World) {
    let build_open = world.resource::<BuildState>().menu_open;
    let focus_open = world.resource::<FocusMenuState>().menu_open;
    if !build_open && !focus_open {
        return;
    }
    world.resource_mut::<BuildState>().menu_open = false;
    world.resource_mut::<FocusMenuState>().menu_open = false;
    push_chat_line(world, "System: menu closed".to_string());
}

pub fn move_player(world: &mut World, dx: i32, dy: i32) {
    let Some((player_entity, player_position)) = player_entity_and_position(world) else {
        return;
    };

    let destination = Position {
        x: player_position.x + dx,
        y: player_position.y + dy,
    };
    let navigation = navigation_snapshot(world, Some(player_entity));
    if !navigation.is_walkable(destination) {
        push_chat_line(world, "System: blocked".to_string());
        return;
    }

    cancel_player_mining(world);

    if let Ok(mut entity) = world.get_entity_mut(player_entity) {
        entity.insert(destination);
    }

    world.resource_mut::<Camera>().mode = CameraMode::FollowPlayer;
    world.resource_mut::<SelectionState>().target = None;

    push_chat_line(
        world,
        format!("System: moved to {}, {}", destination.x, destination.y),
    );
}

pub fn start_player_mining(world: &mut World) {
    let Some((player_entity, player_position)) = player_entity_and_position(world) else {
        return;
    };

    let Some(target) = find_adjacent_mineable_wall(world, player_position) else {
        push_chat_line(world, "System: no adjacent stone wall to mine".to_string());
        return;
    };

    if let Ok(mut entity) = world.get_entity_mut(player_entity) {
        entity.insert(PlayerMining {
            target,
            progress_ticks: 0,
        });
    }

    push_chat_line(
        world,
        format!("System: mining started at {}, {}", target.x, target.y),
    );
}

pub fn focus_core(world: &mut World) {
    world.resource_mut::<Camera>().mode = CameraMode::FocusCore;
    world.resource_mut::<SelectionState>().target = Some(SelectionTarget::Core);
    push_chat_line(world, "System: camera centered on the core".to_string());
}

pub fn clear_selection(world: &mut World) {
    world.resource_mut::<SelectionState>().target = None;
    world.resource_mut::<Camera>().mode = CameraMode::FollowPlayer;
    push_chat_line(world, "System: selection cleared".to_string());
}

pub fn core_is_selected(world: &World) -> bool {
    matches!(
        world.resource::<SelectionState>().target,
        Some(SelectionTarget::Core)
    )
}

pub fn has_selection(world: &World) -> bool {
    world.resource::<SelectionState>().target.is_some()
}

pub fn selected_barracks(world: &mut World) -> Option<Entity> {
    let SelectionTarget::Structure(entity) = world.resource::<SelectionState>().target? else {
        return None;
    };
    let mut query = world.query::<&Structure>();
    match query.get(world, entity) {
        Ok(structure) if structure.kind == StructureKind::Barracks => Some(entity),
        _ => None,
    }
}

pub fn train_selected_barracks_slot(world: &mut World, slot: u8) {
    let Some(entity) = selected_barracks(world) else {
        push_chat_line(world, "System: no barracks selected".to_string());
        return;
    };

    let Some(kind) = TroopKind::from_slot(slot) else {
        push_chat_line(world, format!("System: no troop assigned to slot {}", slot));
        return;
    };

    train_barracks(world, entity, kind);
}

pub fn toggle_selected_worker_mode(world: &mut World) {
    let Some(SelectionTarget::Unit(entity)) = world.resource::<SelectionState>().target else {
        push_chat_line(world, "System: select a worker first".to_string());
        return;
    };

    let next_mode = {
        let mut query = world.query::<&WorkerTask>();
        let Ok(task) = query.get(world, entity) else {
            push_chat_line(world, "System: selected unit is not a worker".to_string());
            return;
        };
        match task.mode {
            WorkerMode::Closest => WorkerMode::Scout(assign_scout_lane(world, Some(entity))),
            WorkerMode::Scout(_) => WorkerMode::Closest,
        }
    };

    if let Ok(mut worker) = world.get_entity_mut(entity) {
        if let Some(mut task) = worker.get_mut::<WorkerTask>() {
            task.mode = next_mode;
            task.state = WorkerState::Idle;
            task.step_cooldown = 0;
        }
    }

    push_chat_line(
        world,
        format!("System: worker mode set to {}", next_mode.label()),
    );
}

pub fn select_next_unit(world: &mut World) {
    select_next_matching_unit(world, UnitSelectionKind::Any);
}

pub fn select_next_worker(world: &mut World) {
    select_next_matching_unit(world, UnitSelectionKind::Worker);
}

pub fn select_next_troop(world: &mut World) {
    select_next_matching_unit(world, UnitSelectionKind::Troop);
}

pub fn create_worker(world: &mut World) {
    if !core_is_selected(world) {
        push_chat_line(world, "System: select the core first".to_string());
        return;
    }

    let cost = next_worker_cost(world.resource::<SpawnCounters>().workers_built);
    if world.resource::<StoneStockpile>().stone < cost {
        push_chat_line(
            world,
            format!("System: need {} stone to create the next worker", cost),
        );
        return;
    }

    let Some(position) = find_worker_spawn(world) else {
        push_chat_line(world, "System: no open tile near the core".to_string());
        return;
    };

    let worker_id = {
        let mut counters = world.resource_mut::<SpawnCounters>();
        let worker_id = counters.next_worker_id;
        counters.next_worker_id += 1;
        counters.workers_built += 1;
        worker_id
    };
    world.resource_mut::<StoneStockpile>().stone -= cost;

    world.spawn((
        Worker,
        Name(format!("Worker {}", worker_id)),
        position,
        RenderGlyph {
            ch: 'w',
            fg: Color::LightGreen,
            bg: Color::Reset,
            z: 25,
        },
        WorkerTask {
            mode: WorkerMode::Closest,
            state: WorkerState::Idle,
            cargo_stone: 0,
            step_cooldown: 0,
        },
    ));

    push_chat_line(
        world,
        format!(
            "System: Worker {} created for {} stone at {}, {}",
            worker_id, cost, position.x, position.y
        ),
    );
}

pub fn snapshot(world: &mut World) -> GameplaySnapshot {
    let map = world.resource::<MapData>().clone();
    let camera = *world.resource::<Camera>();
    let clock = world.resource::<WorldClock>().frames;
    let chat_lines = world.resource::<ChatLog>().lines.clone();
    let layout = *world.resource::<WorldLayout>();
    let stone = world.resource::<StoneStockpile>().stone;
    let workers = count_workers(world);
    let next_worker = next_worker_cost(world.resource::<SpawnCounters>().workers_built);
    let player_position = current_player_position(world);
    let player_mining = current_player_mining(world);
    let carrying_stone = total_worker_cargo(world);
    let build_preview = world.resource::<BuildState>().preview;
    let structures = count_structures(world);
    let pending_sites = count_pending_sites(world);
    let build_menu_open = build_menu_active(world);
    let focus_menu_open = focus_menu_active(world);
    let selected_structure = selected_structure_kind(world);
    let selected_worker = selected_worker_snapshot(world);
    let selected_troop = selected_troop_snapshot(world);
    let troops = count_troops(world);
    let militia = count_troops_of_kind(world, TroopKind::Militia);
    let archers = count_troops_of_kind(world, TroopKind::Archer);

    let mut cells = vec![
        vec![
            StyledCell {
                ch: ' ',
                fg: Color::Reset,
                bg: Color::Reset,
            };
            usize::from(camera.width)
        ];
        usize::from(camera.height)
    ];
    let mut layers = vec![vec![i32::MIN; usize::from(camera.width)]; usize::from(camera.height)];

    for screen_y in 0..camera.height {
        for screen_x in 0..camera.width {
            let world_x = camera.origin_x + i32::from(screen_x);
            let world_y = camera.origin_y + i32::from(screen_y);
            let tile = map.tile_at(world_x, world_y);
            cells[usize::from(screen_y)][usize::from(screen_x)] = tile.to_cell();
            layers[usize::from(screen_y)][usize::from(screen_x)] = -100;
        }
    }

    overlay_core(
        &mut cells,
        &mut layers,
        camera,
        layout.core,
        core_is_selected(world),
    );
    overlay_sites_and_structures(world, &mut cells, &mut layers, camera);
    overlay_build_preview(world, &mut cells, &mut layers, camera);
    overlay_job_targets(world, &mut cells, &mut layers, camera);
    overlay_entities(world, &mut cells, &mut layers, camera);

    let mining_status = player_mining
        .map(|action| {
            format!(
                "Mining {} {}",
                progress_bar(action.progress_ticks, MINING_TICKS, 10),
                progress_percent(action.progress_ticks, MINING_TICKS)
            )
        })
        .unwrap_or_else(|| "Mining [----------] 0%".to_string());

    let (panel_title, mut panel_lines) = if let Some(preview) = build_preview {
        let valid = can_place_structure(world, preview);
        (
            "Build".to_string(),
            vec![
                format!("{} preview", preview.kind.label()),
                format!("Cost: {} stone", preview.kind.stone_cost()),
                format!(
                    "Footprint: {}x{}",
                    preview.kind.width(),
                    preview.kind.height()
                ),
                format!("Placement: {}", if valid { "valid" } else { "blocked" }),
                String::new(),
                "Controls".to_string(),
                "Move ghost: arrows / hjkl / wasd".to_string(),
                "Place: Enter or Space".to_string(),
                "Cancel: Esc".to_string(),
            ],
        )
    } else if build_menu_open {
        (
            "Build Menu".to_string(),
            vec![
                "Select building slot".to_string(),
                String::new(),
                format!("1 {}", StructureKind::Barracks.label()),
                format!("2 {}", StructureKind::SupplyDepot.label()),
                "Esc Cancel".to_string(),
            ],
        )
    } else if focus_menu_open {
        (
            "Focus Menu".to_string(),
            vec![
                "Jump to structure".to_string(),
                String::new(),
                format!("1 {}", StructureKind::Barracks.label()),
                format!("2 {}", StructureKind::SupplyDepot.label()),
                "c Core".to_string(),
                "Esc Cancel".to_string(),
            ],
        )
    } else if let Some((position, task)) = selected_worker {
        (
            "Worker".to_string(),
            vec![
                format!("Worker selected at {}, {}", position.x, position.y),
                String::new(),
                "Status".to_string(),
                format!("Mode: {}", task.mode.label()),
                format!("Task: {}", task.state.label()),
                format!("Cargo stone: {}", task.cargo_stone),
                String::new(),
                "Actions".to_string(),
                "x Toggle mining mode".to_string(),
                "u Next unit".to_string(),
                "r Next worker".to_string(),
                "t Next troop".to_string(),
                "Esc Clear selection".to_string(),
            ],
        )
    } else if let Some((position, troop)) = selected_troop {
        (
            "Troop".to_string(),
            vec![
                format!(
                    "{} selected at {}, {}",
                    troop.kind.label(),
                    position.x,
                    position.y
                ),
                String::new(),
                "Status".to_string(),
                format!("Type: {}", troop.kind.label()),
                format!("Cost: {} stone", troop.kind.stone_cost()),
                "u Next unit".to_string(),
                "r Next worker".to_string(),
                "t Next troop".to_string(),
                "Esc Clear selection".to_string(),
            ],
        )
    } else if selected_structure == Some(StructureKind::Barracks) {
        (
            "Barracks".to_string(),
            vec![
                "Barracks selected".to_string(),
                String::new(),
                "Actions".to_string(),
                format!(
                    "1 Train militia ({} stone)",
                    TroopKind::Militia.stone_cost()
                ),
                format!("2 Train archer ({} stone)", TroopKind::Archer.stone_cost()),
                "f Focus menu".to_string(),
                "Esc Clear selection".to_string(),
            ],
        )
    } else if selected_structure == Some(StructureKind::SupplyDepot) {
        (
            "Supply Depot".to_string(),
            vec![
                "Supply depot selected".to_string(),
                String::new(),
                "Status".to_string(),
                "Storage and logistics structure".to_string(),
                "f Focus menu".to_string(),
                "Esc Clear selection".to_string(),
            ],
        )
    } else if core_is_selected(world) {
        (
            "Core".to_string(),
            vec![
                "Core selected".to_string(),
                String::new(),
                "Actions".to_string(),
                format!("1 Create worker ({} stone)", next_worker),
                "b Build menu".to_string(),
                "f Focus menu".to_string(),
                "m Mine adjacent wall".to_string(),
                "c Recenter camera".to_string(),
                "Esc Clear selection".to_string(),
            ],
        )
    } else {
        (
            "Menu".to_string(),
            vec![
                "Move: arrows / hjkl / wasd".to_string(),
                "m Mine adjacent wall".to_string(),
                "x Toggle selected worker mode".to_string(),
                "u Next unit".to_string(),
                "r Next worker".to_string(),
                "t Next troop".to_string(),
                "b Build menu".to_string(),
                "f Focus menu".to_string(),
                "c Focus core".to_string(),
                "Tab Lobby".to_string(),
                "q Quit".to_string(),
            ],
        )
    };

    panel_lines.push(String::new());
    panel_lines.push("Economy".to_string());
    panel_lines.push(format!("Stone: {}", stone));
    panel_lines.push(format!("Next worker: {}", next_worker));
    panel_lines.push(format!("Worker cargo: {}", carrying_stone));
    panel_lines.push(format!("Sites: {}", pending_sites));
    panel_lines.push(format!("Structures: {}", structures));
    panel_lines.push(format!("Workers: {}", workers));
    panel_lines.push(format!("Troops: {}", troops));
    panel_lines.push(format!("Militia: {}", militia));
    panel_lines.push(format!("Archers: {}", archers));
    panel_lines.push(format!("Tick: {}", clock));
    if let Some(position) = player_position {
        panel_lines.push(format!("Player: {}, {}", position.x, position.y));
    }
    panel_lines.push(mining_status);

    GameplaySnapshot {
        title: "Gameplay".to_string(),
        map_rows: cells,
        panel_title,
        panel_lines,
        chat_lines,
    }
}

fn start_build_preview(world: &mut World, kind: StructureKind) {
    let origin = current_player_position(world).unwrap_or(Position { x: 0, y: 0 });
    let clamped = clamp_area_to_map(Area {
        x: origin.x,
        y: origin.y,
        width: kind.width(),
        height: kind.height(),
    });

    let mut build_state = world.resource_mut::<BuildState>();
    build_state.menu_open = false;
    build_state.preview = Some(BuildPreview {
        kind,
        origin: Position {
            x: clamped.x,
            y: clamped.y,
        },
    });
    push_chat_line(world, format!("System: {} preview active", kind.label()));
}

fn advance_world_clock(world: &mut World) {
    world.resource_mut::<WorldClock>().frames += 1;
}

fn assign_idle_workers(world: &mut World) {
    let pending_sites = pending_site_snapshots(world);
    let mut assigned_deliveries = assigned_site_deliveries(world);
    let current_stone = world.resource::<StoneStockpile>().stone;
    let mut reserved_pickups = assigned_pickups(world);
    let room_center = world.resource::<WorldLayout>().room.center();

    let idle_workers = {
        let mut workers = Vec::new();
        let mut query = world.query_filtered::<(Entity, &Position, &WorkerTask), With<Worker>>();
        for (entity, position, task) in query.iter(world) {
            if matches!(task.state, WorkerState::Idle) {
                workers.push((entity, *position, task.cargo_stone, task.mode));
            }
        }
        workers
    };

    for (entity, position, cargo_stone, mode) in idle_workers {
        if cargo_stone > 0 {
            if let Ok(mut worker) = world.get_entity_mut(entity) {
                worker.insert(WorkerTask {
                    mode,
                    state: WorkerState::ReturningToCore,
                    cargo_stone,
                    step_cooldown: 0,
                });
            }
            continue;
        }

        if reserved_pickups < current_stone {
            if let Some(site) = select_site_for_delivery(&pending_sites, &assigned_deliveries) {
                if let Ok(mut worker) = world.get_entity_mut(entity) {
                    worker.insert(WorkerTask {
                        mode,
                        state: WorkerState::MovingToPickup { site },
                        cargo_stone: 0,
                        step_cooldown: 0,
                    });
                }
                *assigned_deliveries.entry(site).or_default() += 1;
                reserved_pickups += 1;
                continue;
            }
        }

        let navigation = navigation_snapshot(world, Some(entity));
        let reserved_mining = reserved_mining_targets(world);
        let target = match mode {
            WorkerMode::Closest => {
                find_nearest_mineable_wall(&navigation, position, &reserved_mining)
            }
            WorkerMode::Scout(lane) => {
                find_scout_mineable_wall(&navigation, position, room_center, lane, &reserved_mining)
            }
        };
        if let Some(target) = target {
            if let Ok(mut worker) = world.get_entity_mut(entity) {
                worker.insert(WorkerTask {
                    mode,
                    state: WorkerState::MovingToMine { target },
                    cargo_stone: 0,
                    step_cooldown: 0,
                });
            }
        }
    }
}

fn advance_player_mining(world: &mut World) {
    let player_state = {
        let mut query = world.query_filtered::<(Entity, &Position, &PlayerMining), With<Player>>();
        query
            .iter(world)
            .next()
            .map(|(entity, position, mining)| (entity, *position, *mining))
    };

    let Some((entity, position, mut mining)) = player_state else {
        return;
    };

    if !matches!(
        world
            .resource::<MapData>()
            .tile_at(mining.target.x, mining.target.y),
        TileKind::StoneWall
    ) {
        if let Ok(mut player) = world.get_entity_mut(entity) {
            player.remove::<PlayerMining>();
        }
        return;
    }

    if !is_adjacent(position, mining.target) {
        if let Ok(mut player) = world.get_entity_mut(entity) {
            player.remove::<PlayerMining>();
        }
        push_chat_line(world, "System: player mining interrupted".to_string());
        return;
    }

    mining.progress_ticks = mining.progress_ticks.saturating_add(1);
    if mining.progress_ticks >= MINING_TICKS {
        dig_tile(world, mining.target);
        world.resource_mut::<StoneStockpile>().stone += 1;
        if let Ok(mut player) = world.get_entity_mut(entity) {
            player.remove::<PlayerMining>();
        }
        push_chat_line(
            world,
            format!(
                "System: player mined stone at {}, {} and added it to the core",
                mining.target.x, mining.target.y
            ),
        );
        return;
    }

    if let Ok(mut player) = world.get_entity_mut(entity) {
        player.insert(mining);
    }
}

fn advance_workers(world: &mut World) {
    let workers = {
        let mut items = Vec::new();
        let mut query = world.query_filtered::<(Entity, &Position, &WorkerTask), With<Worker>>();
        for (entity, position, task) in query.iter(world) {
            items.push((entity, *position, *task));
        }
        items
    };

    let mut sites = pending_site_snapshots(world);
    let core_goals = core_access_positions(world.resource::<WorldLayout>().core);
    let mut navigation = navigation_snapshot(world, None);
    let mut stock_available = world.resource::<StoneStockpile>().stone;
    let mut position_updates = Vec::new();
    let mut task_updates = Vec::new();
    let mut built_entities = Vec::new();
    let mut mined_tiles = Vec::new();
    let mut chat_lines = Vec::new();

    for (entity, position, mut task) in workers {
        let mut new_position = position;
        navigation.occupied.remove(&position);

        match task.state {
            WorkerState::Idle => {}
            WorkerState::MovingToMine { target } => {
                if !matches!(
                    navigation.map.tile_at(target.x, target.y),
                    TileKind::StoneWall
                ) {
                    task.state = WorkerState::Idle;
                } else {
                    let goals = adjacent_walkable_tiles(&navigation, target);
                    if goals.contains(&position) {
                        task.state = WorkerState::Mining {
                            target,
                            progress_ticks: 0,
                        };
                        task.step_cooldown = 0;
                    } else if task.step_cooldown > 0 {
                        task.step_cooldown -= 1;
                    } else if let Some(step) = bfs_next_step(&navigation, position, &goals) {
                        new_position = step;
                        position_updates.push((entity, step));
                        task.step_cooldown = WORKER_STEP_TICKS;
                    } else {
                        task.state = WorkerState::Idle;
                    }
                }
            }
            WorkerState::Mining {
                target,
                mut progress_ticks,
            } => {
                if !matches!(
                    navigation.map.tile_at(target.x, target.y),
                    TileKind::StoneWall
                ) {
                    task.state = WorkerState::Idle;
                } else if !is_adjacent(position, target) {
                    task.state = WorkerState::MovingToMine { target };
                } else {
                    progress_ticks = progress_ticks.saturating_add(1);
                    if progress_ticks >= MINING_TICKS {
                        mined_tiles.push(target);
                        task.cargo_stone += 1;
                        task.state = WorkerState::ReturningToCore;
                        task.step_cooldown = 0;
                        chat_lines.push(format!(
                            "System: worker mined stone at {}, {}",
                            target.x, target.y
                        ));
                    } else {
                        task.state = WorkerState::Mining {
                            target,
                            progress_ticks,
                        };
                    }
                }
            }
            WorkerState::ReturningToCore => {
                if core_goals.contains(&position) {
                    if task.cargo_stone > 0 {
                        stock_available += task.cargo_stone;
                        chat_lines.push(format!(
                            "System: worker delivered {} stone to the core",
                            task.cargo_stone
                        ));
                        task.cargo_stone = 0;
                    }
                    task.state = WorkerState::Idle;
                    task.step_cooldown = 0;
                } else if task.step_cooldown > 0 {
                    task.step_cooldown -= 1;
                } else if let Some(step) = bfs_next_step(&navigation, position, &core_goals) {
                    new_position = step;
                    position_updates.push((entity, step));
                    task.step_cooldown = WORKER_STEP_TICKS;
                } else {
                    task.state = WorkerState::Idle;
                }
            }
            WorkerState::MovingToPickup { site } => {
                if !sites.contains_key(&site) {
                    task.state = WorkerState::Idle;
                } else if core_goals.contains(&position) {
                    if stock_available > 0 {
                        stock_available -= 1;
                        task.cargo_stone = 1;
                        task.state = WorkerState::MovingToBuild { site };
                        task.step_cooldown = 0;
                    } else {
                        task.state = WorkerState::Idle;
                    }
                } else if task.step_cooldown > 0 {
                    task.step_cooldown -= 1;
                } else if let Some(step) = bfs_next_step(&navigation, position, &core_goals) {
                    new_position = step;
                    position_updates.push((entity, step));
                    task.step_cooldown = WORKER_STEP_TICKS;
                } else {
                    task.state = WorkerState::Idle;
                }
            }
            WorkerState::MovingToBuild { site } => {
                let Some(site_snapshot) = sites.get_mut(&site) else {
                    task.state = if task.cargo_stone > 0 {
                        WorkerState::ReturningToCore
                    } else {
                        WorkerState::Idle
                    };
                    task.step_cooldown = 0;
                    navigation.occupied.insert(new_position);
                    task_updates.push((entity, task));
                    continue;
                };

                let goals = site_snapshot.area.ring();
                if goals.contains(&position) {
                    if task.cargo_stone > 0
                        && site_snapshot.stone_delivered < site_snapshot.stone_required
                    {
                        task.cargo_stone -= 1;
                        site_snapshot.stone_delivered += 1;
                        chat_lines.push(format!(
                            "System: worker delivered stone to a {} site ({}/{})",
                            site_snapshot.kind.label(),
                            site_snapshot.stone_delivered,
                            site_snapshot.stone_required
                        ));
                        if site_snapshot.stone_delivered >= site_snapshot.stone_required {
                            built_entities.push(site);
                        }
                    }
                    task.state = if task.cargo_stone > 0 {
                        WorkerState::ReturningToCore
                    } else {
                        WorkerState::Idle
                    };
                    task.step_cooldown = 0;
                } else if task.step_cooldown > 0 {
                    task.step_cooldown -= 1;
                } else if let Some(step) = bfs_next_step(&navigation, position, &goals) {
                    new_position = step;
                    position_updates.push((entity, step));
                    task.step_cooldown = WORKER_STEP_TICKS;
                } else {
                    task.state = WorkerState::Idle;
                }
            }
        }

        navigation.occupied.insert(new_position);
        task_updates.push((entity, task));
    }

    for (entity, position) in position_updates {
        if let Ok(mut worker) = world.get_entity_mut(entity) {
            worker.insert(position);
        }
    }

    for (entity, task) in task_updates {
        if let Ok(mut worker) = world.get_entity_mut(entity) {
            worker.insert(task);
        }
    }

    for tile in mined_tiles {
        dig_tile(world, tile);
    }

    for (entity, site) in sites {
        if let Ok(mut site_entity) = world.get_entity_mut(entity) {
            if let Some(mut construction) = site_entity.get_mut::<ConstructionSite>() {
                construction.stone_delivered = site.stone_delivered;
            }
        }
    }

    for entity in built_entities {
        if let Ok(mut site_entity) = world.get_entity_mut(entity) {
            let kind = site_entity.get::<ConstructionSite>().map(|site| site.kind);
            if let Some(kind) = kind {
                site_entity.remove::<ConstructionSite>();
                site_entity.insert(Structure { kind });
                push_chat_line(
                    world,
                    format!("System: {} construction completed", kind.label()),
                );
            }
        }
    }

    world.resource_mut::<StoneStockpile>().stone = stock_available;

    for line in chat_lines {
        push_chat_line(world, line);
    }
}

fn update_camera_origin(world: &mut World) {
    let map = world.resource::<MapData>().clone();
    let layout = *world.resource::<WorldLayout>();

    let focus = match world.resource::<Camera>().mode {
        CameraMode::FocusCore => layout.core.center(),
        CameraMode::FocusPoint(position) => position,
        CameraMode::FollowPlayer => {
            let Some(position) = current_player_position(world) else {
                return;
            };
            position
        }
    };

    let mut camera = world.resource_mut::<Camera>();
    let desired_x = focus.x - i32::from(camera.width) / 2;
    let desired_y = focus.y - i32::from(camera.height) / 2;
    let max_origin_x = (map.width - i32::from(camera.width)).max(0);
    let max_origin_y = (map.height - i32::from(camera.height)).max(0);

    camera.origin_x = desired_x.clamp(0, max_origin_x);
    camera.origin_y = desired_y.clamp(0, max_origin_y);
}

fn current_player_position(world: &mut World) -> Option<Position> {
    let mut query = world.query_filtered::<&Position, With<Player>>();
    query.iter(world).next().copied()
}

fn current_player_mining(world: &mut World) -> Option<PlayerMining> {
    let mut query = world.query_filtered::<&PlayerMining, With<Player>>();
    query.iter(world).next().copied()
}

fn player_entity_and_position(world: &mut World) -> Option<(Entity, Position)> {
    let mut query = world.query_filtered::<(Entity, &Position), With<Player>>();
    query
        .iter(world)
        .next()
        .map(|(entity, position)| (entity, *position))
}

fn cancel_player_mining(world: &mut World) {
    let mut query = world.query_filtered::<Entity, (With<Player>, With<PlayerMining>)>();
    let Some(entity) = query.iter(world).next() else {
        return;
    };

    if let Ok(mut player) = world.get_entity_mut(entity) {
        player.remove::<PlayerMining>();
    }
    push_chat_line(world, "System: player mining interrupted".to_string());
}

fn can_place_structure(world: &mut World, preview: BuildPreview) -> bool {
    let navigation = navigation_snapshot(world, None);
    preview
        .area()
        .positions()
        .into_iter()
        .all(|position| navigation.is_walkable(position))
}

fn clamp_area_to_map(area: Area) -> Area {
    let max_x = MAP_WIDTH - area.width - 1;
    let max_y = MAP_HEIGHT - area.height - 1;
    Area {
        x: area.x.clamp(1, max_x),
        y: area.y.clamp(1, max_y),
        width: area.width,
        height: area.height,
    }
}

fn navigation_snapshot(world: &mut World, ignore_entity: Option<Entity>) -> NavigationSnapshot {
    let map = world.resource::<MapData>().clone();
    let mut blocked = HashSet::new();
    blocked.extend(world.resource::<WorldLayout>().core.positions());

    let mut site_query = world.query::<(
        Entity,
        &Position,
        Option<&ConstructionSite>,
        Option<&Structure>,
    )>();
    for (entity, position, maybe_site, maybe_structure) in site_query.iter(world) {
        if Some(entity) == ignore_entity {
            continue;
        }
        if let Some(site) = maybe_site {
            blocked.extend(site.kind.area_at(*position).positions());
        }
        if let Some(structure) = maybe_structure {
            blocked.extend(structure.kind.area_at(*position).positions());
        }
    }

    let mut occupied = HashSet::new();
    let mut unit_query = world.query::<(
        Entity,
        &Position,
        Option<&Player>,
        Option<&Worker>,
        Option<&Troop>,
    )>();
    for (entity, position, maybe_player, maybe_worker, maybe_troop) in unit_query.iter(world) {
        if Some(entity) == ignore_entity {
            continue;
        }
        if maybe_player.is_some() || maybe_worker.is_some() || maybe_troop.is_some() {
            occupied.insert(*position);
        }
    }

    NavigationSnapshot {
        map,
        blocked,
        occupied,
    }
}

fn pending_site_snapshots(world: &mut World) -> HashMap<Entity, SiteSnapshot> {
    let mut snapshots = HashMap::new();
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    for (entity, position, site) in query.iter(world) {
        snapshots.insert(
            entity,
            SiteSnapshot {
                kind: site.kind,
                area: site.kind.area_at(*position),
                stone_required: site.stone_required,
                stone_delivered: site.stone_delivered,
            },
        );
    }
    snapshots
}

fn assigned_site_deliveries(world: &mut World) -> HashMap<Entity, u32> {
    let mut deliveries = HashMap::new();
    let mut query = world.query_filtered::<&WorkerTask, With<Worker>>();
    for task in query.iter(world) {
        match task.state {
            WorkerState::MovingToPickup { site } | WorkerState::MovingToBuild { site } => {
                *deliveries.entry(site).or_default() += 1;
            }
            _ => {}
        }
    }
    deliveries
}

fn assigned_pickups(world: &mut World) -> u32 {
    let mut count = 0;
    let mut query = world.query_filtered::<&WorkerTask, With<Worker>>();
    for task in query.iter(world) {
        if matches!(task.state, WorkerState::MovingToPickup { .. }) {
            count += 1;
        }
    }
    count
}

fn select_site_for_delivery(
    sites: &HashMap<Entity, SiteSnapshot>,
    assigned_deliveries: &HashMap<Entity, u32>,
) -> Option<Entity> {
    let mut best = None;
    for (entity, site) in sites {
        let reserved = assigned_deliveries.get(entity).copied().unwrap_or(0);
        let outstanding = site
            .stone_required
            .saturating_sub(site.stone_delivered.saturating_add(reserved));
        if outstanding == 0 {
            continue;
        }
        let score = (site.stone_required, site.stone_delivered);
        match best {
            Some((best_score, _)) if best_score <= score => {}
            _ => best = Some((score, *entity)),
        }
    }
    best.map(|(_, entity)| entity)
}

fn reserved_mining_targets(world: &mut World) -> HashSet<Position> {
    let mut targets = HashSet::new();

    let mut player_query = world.query_filtered::<&PlayerMining, With<Player>>();
    for mining in player_query.iter(world) {
        targets.insert(mining.target);
    }

    let mut worker_query = world.query_filtered::<&WorkerTask, With<Worker>>();
    for task in worker_query.iter(world) {
        if let Some(target) = task.state.mining_target() {
            targets.insert(target);
        }
    }

    targets
}

fn find_adjacent_mineable_wall(world: &World, position: Position) -> Option<Position> {
    position.neighbors().into_iter().find(|candidate| {
        matches!(
            world
                .resource::<MapData>()
                .tile_at(candidate.x, candidate.y),
            TileKind::StoneWall
        )
    })
}

fn find_nearest_mineable_wall(
    navigation: &NavigationSnapshot,
    origin: Position,
    reserved: &HashSet<Position>,
) -> Option<Position> {
    let mut best = None;

    for y in 0..navigation.map.height {
        for x in 0..navigation.map.width {
            let target = Position { x, y };
            if reserved.contains(&target) {
                continue;
            }
            if !matches!(navigation.map.tile_at(x, y), TileKind::StoneWall) {
                continue;
            }

            let goals = adjacent_walkable_tiles(navigation, target);
            if goals.is_empty() {
                continue;
            }

            let Some(distance) = bfs_distance_to_any(navigation, origin, &goals) else {
                continue;
            };

            match best {
                Some((best_distance, _)) if best_distance <= distance => {}
                _ => best = Some((distance, target)),
            }
        }
    }

    best.map(|(_, target)| target)
}

fn find_scout_mineable_wall(
    navigation: &NavigationSnapshot,
    origin: Position,
    room_center: Position,
    lane: ScoutLane,
    reserved: &HashSet<Position>,
) -> Option<Position> {
    let mut best = None;

    for y in 0..navigation.map.height {
        for x in 0..navigation.map.width {
            let target = Position { x, y };
            if reserved.contains(&target) || !lane.matches(room_center, target) {
                continue;
            }
            if !matches!(navigation.map.tile_at(x, y), TileKind::StoneWall) {
                continue;
            }

            let goals = adjacent_walkable_tiles(navigation, target);
            if goals.is_empty() {
                continue;
            }

            let Some(distance_from_worker) = bfs_distance_to_any(navigation, origin, &goals) else {
                continue;
            };
            let depth = lane.depth(room_center, target);
            let score = (depth, distance_from_worker);

            match best {
                Some((best_score, _)) if best_score >= score => {}
                _ => best = Some((score, target)),
            }
        }
    }

    best.map(|(_, target)| target)
        .or_else(|| find_nearest_mineable_wall(navigation, origin, reserved))
}

fn assign_scout_lane(world: &mut World, ignore_entity: Option<Entity>) -> ScoutLane {
    let mut counts = HashMap::from([
        (ScoutLane::North, 0usize),
        (ScoutLane::East, 0usize),
        (ScoutLane::South, 0usize),
        (ScoutLane::West, 0usize),
    ]);

    let mut query = world.query_filtered::<(Entity, &WorkerTask), With<Worker>>();
    for (entity, task) in query.iter(world) {
        if Some(entity) == ignore_entity {
            continue;
        }
        if let WorkerMode::Scout(lane) = task.mode {
            *counts.entry(lane).or_default() += 1;
        }
    }

    ScoutLane::all()
        .into_iter()
        .min_by_key(|lane| counts.get(lane).copied().unwrap_or(0))
        .unwrap_or(ScoutLane::North)
}

fn total_worker_cargo(world: &mut World) -> u32 {
    let mut query = world.query_filtered::<&WorkerTask, With<Worker>>();
    query.iter(world).map(|task| task.cargo_stone).sum()
}

fn count_troops(world: &mut World) -> usize {
    let mut query = world.query_filtered::<Entity, With<Troop>>();
    query.iter(world).count()
}

fn selected_worker_snapshot(world: &mut World) -> Option<(Position, WorkerTask)> {
    let Some(SelectionTarget::Unit(entity)) = world.resource::<SelectionState>().target else {
        return None;
    };
    let mut query = world.query::<(&Position, &WorkerTask)>();
    query
        .get(world, entity)
        .ok()
        .map(|(position, task)| (*position, *task))
}

fn selected_troop_snapshot(world: &mut World) -> Option<(Position, Troop)> {
    let Some(SelectionTarget::Unit(entity)) = world.resource::<SelectionState>().target else {
        return None;
    };
    let mut query = world.query::<(&Position, &Troop)>();
    query
        .get(world, entity)
        .ok()
        .map(|(position, troop)| (*position, *troop))
}

fn count_troops_of_kind(world: &mut World, kind: TroopKind) -> usize {
    let mut query = world.query_filtered::<&Troop, With<Troop>>();
    query.iter(world).filter(|troop| troop.kind == kind).count()
}

fn count_workers(world: &mut World) -> usize {
    let mut query = world.query_filtered::<Entity, With<Worker>>();
    query.iter(world).count()
}

fn count_structures(world: &mut World) -> usize {
    let mut query = world.query_filtered::<Entity, With<Structure>>();
    query.iter(world).count()
}

fn selected_structure_kind(world: &mut World) -> Option<StructureKind> {
    let SelectionTarget::Structure(entity) = world.resource::<SelectionState>().target? else {
        return None;
    };
    let mut query = world.query::<&Structure>();
    query
        .get(world, entity)
        .ok()
        .map(|structure| structure.kind)
}

fn count_pending_sites(world: &mut World) -> usize {
    let mut query = world.query_filtered::<Entity, With<ConstructionSite>>();
    query.iter(world).count()
}

fn find_worker_spawn(world: &mut World) -> Option<Position> {
    let navigation = navigation_snapshot(world, None);
    core_access_positions(world.resource::<WorldLayout>().core)
        .into_iter()
        .find(|position| navigation.is_walkable(*position))
}

fn find_structure_spawn(world: &mut World, area: Area) -> Option<Position> {
    let navigation = navigation_snapshot(world, None);
    area.ring()
        .into_iter()
        .find(|position| navigation.is_walkable(*position))
}

fn dig_tile(world: &mut World, target: Position) {
    if let Some(index) = world.resource::<MapData>().index(target.x, target.y) {
        world.resource_mut::<MapData>().tiles[index] = TileKind::Floor;
    }
}

fn train_barracks(world: &mut World, entity: Entity, kind: TroopKind) {
    let structure_position = {
        let mut query = world.query::<(&Position, &Structure)>();
        match query.get(world, entity) {
            Ok((position, structure)) if structure.kind == StructureKind::Barracks => *position,
            _ => {
                push_chat_line(
                    world,
                    "System: selected barracks is unavailable".to_string(),
                );
                return;
            }
        }
    };

    let cost = kind.stone_cost();
    if world.resource::<StoneStockpile>().stone < cost {
        push_chat_line(
            world,
            format!("System: need {} stone to train {}", cost, kind.label()),
        );
        return;
    }

    let area = StructureKind::Barracks.area_at(structure_position);
    let Some(spawn_position) = find_structure_spawn(world, area) else {
        push_chat_line(world, "System: no open tile near the barracks".to_string());
        return;
    };

    let troop_id = {
        let mut counters = world.resource_mut::<SpawnCounters>();
        let troop_id = counters.next_troop_id;
        counters.next_troop_id += 1;
        troop_id
    };
    world.resource_mut::<StoneStockpile>().stone -= cost;

    world.spawn((
        Troop { kind },
        Name(format!("{} {}", kind.label(), troop_id)),
        spawn_position,
        RenderGlyph {
            ch: kind.glyph(),
            fg: kind.color(),
            bg: Color::Reset,
            z: 24,
        },
    ));

    push_chat_line(
        world,
        format!(
            "System: trained {} {} for {} stone at {}, {}",
            kind.label(),
            troop_id,
            cost,
            spawn_position.x,
            spawn_position.y
        ),
    );
}

fn select_next_matching_unit(world: &mut World, kind: UnitSelectionKind) {
    let current = match world.resource::<SelectionState>().target {
        Some(SelectionTarget::Unit(entity)) => Some(entity),
        _ => None,
    };

    let mut units = {
        let mut entries = Vec::new();
        let mut query = world.query::<(Entity, &Position, Option<&Worker>, Option<&Troop>)>();
        for (entity, position, maybe_worker, maybe_troop) in query.iter(world) {
            let matches_kind = match kind {
                UnitSelectionKind::Any => maybe_worker.is_some() || maybe_troop.is_some(),
                UnitSelectionKind::Worker => maybe_worker.is_some(),
                UnitSelectionKind::Troop => maybe_troop.is_some(),
            };
            if matches_kind {
                entries.push((entity, *position));
            }
        }
        entries
    };

    units.sort_by_key(|(_, position)| (position.y, position.x));
    if units.is_empty() {
        push_chat_line(world, format!("System: no {} available", kind.label()));
        return;
    }

    let next_index = current
        .and_then(|entity| units.iter().position(|(candidate, _)| *candidate == entity))
        .map(|index| (index + 1) % units.len())
        .unwrap_or(0);
    let (entity, position) = units[next_index];

    world.resource_mut::<SelectionState>().target = Some(SelectionTarget::Unit(entity));
    world.resource_mut::<Camera>().mode = CameraMode::FocusPoint(position);

    let selected_label = {
        let mut query = world.query::<(Option<&Worker>, Option<&Troop>)>();
        match query.get(world, entity) {
            Ok((Some(_), _)) => "worker".to_string(),
            Ok((_, Some(troop))) => troop.kind.label().to_string(),
            _ => "unit".to_string(),
        }
    };
    push_chat_line(world, format!("System: selected {}", selected_label));
}

fn core_access_positions(core: Area) -> Vec<Position> {
    core.ring()
}

fn adjacent_walkable_tiles(navigation: &NavigationSnapshot, target: Position) -> Vec<Position> {
    target
        .neighbors()
        .into_iter()
        .filter(|position| navigation.is_walkable(*position))
        .collect()
}

fn bfs_distance_to_any(
    navigation: &NavigationSnapshot,
    start: Position,
    goals: &[Position],
) -> Option<usize> {
    let goal_set = goals.iter().copied().collect::<HashSet<_>>();
    if goal_set.contains(&start) {
        return Some(0);
    }

    let mut visited = HashSet::from([start]);
    let mut queue = VecDeque::from([(start, 0usize)]);

    while let Some((current, distance)) = queue.pop_front() {
        for neighbor in current.neighbors() {
            if visited.contains(&neighbor) || !navigation.is_walkable(neighbor) {
                continue;
            }
            if goal_set.contains(&neighbor) {
                return Some(distance + 1);
            }
            visited.insert(neighbor);
            queue.push_back((neighbor, distance + 1));
        }
    }

    None
}

fn bfs_next_step(
    navigation: &NavigationSnapshot,
    start: Position,
    goals: &[Position],
) -> Option<Position> {
    let goal_set = goals.iter().copied().collect::<HashSet<_>>();
    if goal_set.contains(&start) {
        return None;
    }

    let mut visited = HashSet::from([start]);
    let mut parents = HashMap::<Position, Position>::new();
    let mut queue = VecDeque::from([start]);
    let mut found_goal = None;

    while let Some(current) = queue.pop_front() {
        for neighbor in current.neighbors() {
            if visited.contains(&neighbor) || !navigation.is_walkable(neighbor) {
                continue;
            }

            visited.insert(neighbor);
            parents.insert(neighbor, current);
            if goal_set.contains(&neighbor) {
                found_goal = Some(neighbor);
                break;
            }

            queue.push_back(neighbor);
        }

        if found_goal.is_some() {
            break;
        }
    }

    let mut step = found_goal?;
    while let Some(parent) = parents.get(&step).copied() {
        if parent == start {
            return Some(step);
        }
        step = parent;
    }

    None
}

fn overlay_core(
    cells: &mut [Vec<StyledCell>],
    layers: &mut [Vec<i32>],
    camera: Camera,
    core: Area,
    selected: bool,
) {
    for position in core.positions() {
        let screen_x = position.x - camera.origin_x;
        let screen_y = position.y - camera.origin_y;

        if screen_x < 0
            || screen_y < 0
            || screen_x >= i32::from(camera.width)
            || screen_y >= i32::from(camera.height)
        {
            continue;
        }

        let edge = position.x == core.x
            || position.y == core.y
            || position.x == core.x + core.width - 1
            || position.y == core.y + core.height - 1;
        let screen_x = screen_x as usize;
        let screen_y = screen_y as usize;

        layers[screen_y][screen_x] = 5;
        cells[screen_y][screen_x] = StyledCell {
            ch: if edge { 'O' } else { '+' },
            fg: if selected {
                Color::Yellow
            } else {
                Color::LightBlue
            },
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        };
    }
}

fn overlay_sites_and_structures(
    world: &mut World,
    cells: &mut [Vec<StyledCell>],
    layers: &mut [Vec<i32>],
    camera: Camera,
) {
    let mut query = world.query::<(&Position, Option<&ConstructionSite>, Option<&Structure>)>();
    for (origin, maybe_site, maybe_structure) in query.iter(world) {
        let Some((kind, delivered, required, is_site)) = maybe_site
            .map(|site| (site.kind, site.stone_delivered, site.stone_required, true))
            .or_else(|| maybe_structure.map(|structure| (structure.kind, 0, 0, false)))
        else {
            continue;
        };

        let area = kind.area_at(*origin);
        for position in area.positions() {
            let screen_x = position.x - camera.origin_x;
            let screen_y = position.y - camera.origin_y;
            if screen_x < 0
                || screen_y < 0
                || screen_x >= i32::from(camera.width)
                || screen_y >= i32::from(camera.height)
            {
                continue;
            }

            let screen_x = screen_x as usize;
            let screen_y = screen_y as usize;
            layers[screen_y][screen_x] = layers[screen_y][screen_x].max(8);
            cells[screen_y][screen_x] = StyledCell {
                ch: if is_site {
                    kind.site_char()
                } else {
                    kind.structure_char()
                },
                fg: if is_site {
                    Color::LightYellow
                } else {
                    kind.color()
                },
                bg: if is_site && required > 0 && delivered < required {
                    Color::DarkGray
                } else {
                    Color::Reset
                },
            };
        }
    }
}

fn overlay_build_preview(
    world: &mut World,
    cells: &mut [Vec<StyledCell>],
    layers: &mut [Vec<i32>],
    camera: Camera,
) {
    let Some(preview) = world.resource::<BuildState>().preview else {
        return;
    };
    let valid = can_place_structure(world, preview);

    for position in preview.area().positions() {
        let screen_x = position.x - camera.origin_x;
        let screen_y = position.y - camera.origin_y;
        if screen_x < 0
            || screen_y < 0
            || screen_x >= i32::from(camera.width)
            || screen_y >= i32::from(camera.height)
        {
            continue;
        }

        let screen_x = screen_x as usize;
        let screen_y = screen_y as usize;
        layers[screen_y][screen_x] = layers[screen_y][screen_x].max(12);
        cells[screen_y][screen_x] = StyledCell {
            ch: preview.kind.preview_char(),
            fg: if valid { Color::Green } else { Color::Red },
            bg: if valid { Color::Reset } else { Color::DarkGray },
        };
    }
}

fn overlay_job_targets(
    world: &mut World,
    cells: &mut [Vec<StyledCell>],
    layers: &mut [Vec<i32>],
    camera: Camera,
) {
    let mut highlights = Vec::new();

    let mut player_query = world.query_filtered::<&PlayerMining, With<Player>>();
    for mining in player_query.iter(world) {
        highlights.push((mining.target, Color::LightYellow));
    }

    let mut worker_query = world.query_filtered::<&WorkerTask, With<Worker>>();
    for task in worker_query.iter(world) {
        if let Some(target) = task.state.mining_target() {
            highlights.push((target, Color::LightGreen));
        }
    }

    for (target, color) in highlights {
        let screen_x = target.x - camera.origin_x;
        let screen_y = target.y - camera.origin_y;
        if screen_x < 0
            || screen_y < 0
            || screen_x >= i32::from(camera.width)
            || screen_y >= i32::from(camera.height)
        {
            continue;
        }

        let screen_x = screen_x as usize;
        let screen_y = screen_y as usize;
        layers[screen_y][screen_x] = layers[screen_y][screen_x].max(4);
        cells[screen_y][screen_x].fg = color;
    }
}

fn overlay_entities(
    world: &mut World,
    cells: &mut [Vec<StyledCell>],
    layers: &mut [Vec<i32>],
    camera: Camera,
) {
    let selected = match world.resource::<SelectionState>().target {
        Some(SelectionTarget::Unit(entity)) => Some(entity),
        _ => None,
    };

    let mut query = world.query::<(Entity, &Position, &RenderGlyph)>();
    for (entity, position, glyph) in query.iter(world) {
        let screen_x = position.x - camera.origin_x;
        let screen_y = position.y - camera.origin_y;

        if screen_x < 0
            || screen_y < 0
            || screen_x >= i32::from(camera.width)
            || screen_y >= i32::from(camera.height)
        {
            continue;
        }

        let screen_x = screen_x as usize;
        let screen_y = screen_y as usize;
        if glyph.z < layers[screen_y][screen_x] {
            continue;
        }

        layers[screen_y][screen_x] = glyph.z;
        cells[screen_y][screen_x] = StyledCell {
            ch: glyph.ch,
            fg: if selected == Some(entity) {
                Color::Black
            } else {
                glyph.fg
            },
            bg: if selected == Some(entity) {
                Color::Yellow
            } else {
                glyph.bg
            },
        };
    }
}

fn push_chat_line(world: &mut World, line: String) {
    let mut chat = world.resource_mut::<ChatLog>();
    chat.lines.push(line);

    const MAX_LINES: usize = 12;
    if chat.lines.len() > MAX_LINES {
        let overflow = chat.lines.len() - MAX_LINES;
        chat.lines.drain(0..overflow);
    }
}

fn next_worker_cost(workers_built: u32) -> u32 {
    match workers_built {
        0 => 1,
        1 => 2,
        _ => {
            let mut previous = 1;
            let mut current = 2;
            for _ in 2..=workers_built {
                let next = previous + current;
                previous = current;
                current = next;
            }
            current
        }
    }
}

fn progress_bar(progress: u16, total: u16, width: usize) -> String {
    let filled = usize::from(progress.min(total)) * width / usize::from(total.max(1));
    let empty = width.saturating_sub(filled);
    format!("[{}{}]", "#".repeat(filled), "-".repeat(empty))
}

fn progress_percent(progress: u16, total: u16) -> String {
    let percent = u32::from(progress.min(total)) * 100 / u32::from(total.max(1));
    format!("{percent}%")
}

fn is_adjacent(a: Position, b: Position) -> bool {
    a.distance_to(b) == 1
}

impl WorkerState {
    fn mining_target(self) -> Option<Position> {
        match self {
            Self::MovingToMine { target } | Self::Mining { target, .. } => Some(target),
            Self::Idle
            | Self::ReturningToCore
            | Self::MovingToPickup { .. }
            | Self::MovingToBuild { .. } => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::MovingToMine { .. } => "Moving to mine",
            Self::Mining { .. } => "Mining",
            Self::ReturningToCore => "Returning to core",
            Self::MovingToPickup { .. } => "Picking up stone",
            Self::MovingToBuild { .. } => "Delivering to site",
        }
    }
}

impl WorkerMode {
    fn label(self) -> String {
        match self {
            Self::Closest => "Closest".to_string(),
            Self::Scout(lane) => format!("Scout {}", lane.label()),
        }
    }
}

impl StructureKind {
    fn from_slot(slot: u8) -> Option<Self> {
        match slot {
            1 => Some(Self::Barracks),
            2 => Some(Self::SupplyDepot),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Barracks => "Barracks",
            Self::SupplyDepot => "Supply Depot",
        }
    }

    fn width(self) -> i32 {
        match self {
            Self::Barracks => 4,
            Self::SupplyDepot => 3,
        }
    }

    fn height(self) -> i32 {
        match self {
            Self::Barracks => 3,
            Self::SupplyDepot => 2,
        }
    }

    fn stone_cost(self) -> u32 {
        match self {
            Self::Barracks => 8,
            Self::SupplyDepot => 5,
        }
    }

    fn structure_char(self) -> char {
        match self {
            Self::Barracks => 'B',
            Self::SupplyDepot => 'D',
        }
    }

    fn site_char(self) -> char {
        match self {
            Self::Barracks => 'b',
            Self::SupplyDepot => 'd',
        }
    }

    fn preview_char(self) -> char {
        match self {
            Self::Barracks => 'B',
            Self::SupplyDepot => 'D',
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Barracks => Color::LightRed,
            Self::SupplyDepot => Color::Cyan,
        }
    }

    fn area_at(self, origin: Position) -> Area {
        Area {
            x: origin.x,
            y: origin.y,
            width: self.width(),
            height: self.height(),
        }
    }
}

impl TroopKind {
    fn from_slot(slot: u8) -> Option<Self> {
        match slot {
            1 => Some(Self::Militia),
            2 => Some(Self::Archer),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Militia => "Militia",
            Self::Archer => "Archer",
        }
    }

    fn stone_cost(self) -> u32 {
        match self {
            Self::Militia => 3,
            Self::Archer => 5,
        }
    }

    fn glyph(self) -> char {
        match self {
            Self::Militia => 'm',
            Self::Archer => 'a',
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Militia => Color::LightRed,
            Self::Archer => Color::Yellow,
        }
    }
}

impl UnitSelectionKind {
    fn label(self) -> &'static str {
        match self {
            Self::Any => "unit",
            Self::Worker => "worker",
            Self::Troop => "troop",
        }
    }
}

impl ScoutLane {
    fn all() -> [Self; 4] {
        [Self::North, Self::East, Self::South, Self::West]
    }

    fn label(self) -> &'static str {
        match self {
            Self::North => "North",
            Self::East => "East",
            Self::South => "South",
            Self::West => "West",
        }
    }

    fn matches(self, center: Position, target: Position) -> bool {
        let dx = target.x - center.x;
        let dy = target.y - center.y;
        match self {
            Self::North => dy < 0 && dy.abs() >= dx.abs(),
            Self::East => dx > 0 && dx.abs() >= dy.abs(),
            Self::South => dy > 0 && dy.abs() >= dx.abs(),
            Self::West => dx < 0 && dx.abs() >= dy.abs(),
        }
    }

    fn depth(self, center: Position, target: Position) -> usize {
        match self {
            Self::North => (center.y - target.y).max(0) as usize,
            Self::East => (target.x - center.x).max(0) as usize,
            Self::South => (target.y - center.y).max(0) as usize,
            Self::West => (center.x - target.x).max(0) as usize,
        }
    }
}

impl BuildPreview {
    fn area(self) -> Area {
        self.kind.area_at(self.origin)
    }
}

impl Position {
    fn neighbors(self) -> [Position; 4] {
        [
            Position {
                x: self.x,
                y: self.y - 1,
            },
            Position {
                x: self.x + 1,
                y: self.y,
            },
            Position {
                x: self.x,
                y: self.y + 1,
            },
            Position {
                x: self.x - 1,
                y: self.y,
            },
        ]
    }

    fn distance_to(self, other: Position) -> i32 {
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }
}

impl Area {
    fn positions(self) -> Vec<Position> {
        let mut positions = Vec::new();
        for y in self.y..self.y + self.height {
            for x in self.x..self.x + self.width {
                positions.push(Position { x, y });
            }
        }
        positions
    }

    fn ring(self) -> Vec<Position> {
        let mut positions = Vec::new();
        let min_x = self.x - 1;
        let max_x = self.x + self.width;
        let min_y = self.y - 1;
        let max_y = self.y + self.height;

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let on_ring = x == min_x || x == max_x || y == min_y || y == max_y;
                if on_ring {
                    positions.push(Position { x, y });
                }
            }
        }

        positions
    }

    fn center(self) -> Position {
        Position {
            x: self.x + self.width / 2,
            y: self.y + self.height / 2,
        }
    }

    fn translate(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            width: self.width,
            height: self.height,
        }
    }
}

impl NavigationSnapshot {
    fn is_walkable(&self, position: Position) -> bool {
        self.map.is_walkable(position.x, position.y)
            && !self.blocked.contains(&position)
            && !self.occupied.contains(&position)
    }
}

impl MapData {
    fn from_layout(layout: WorldLayout) -> Self {
        let mut tiles = vec![TileKind::StoneWall; (MAP_WIDTH * MAP_HEIGHT) as usize];

        for x in 0..MAP_WIDTH {
            for y in 0..MAP_HEIGHT {
                let index = (y * MAP_WIDTH + x) as usize;
                if x == 0 || y == 0 || x == MAP_WIDTH - 1 || y == MAP_HEIGHT - 1 {
                    tiles[index] = TileKind::BedrockWall;
                }
            }
        }

        for y in layout.room.y..layout.room.y + layout.room.height {
            for x in layout.room.x..layout.room.x + layout.room.width {
                let index = (y * MAP_WIDTH + x) as usize;
                tiles[index] = TileKind::Floor;
            }
        }

        Self {
            width: MAP_WIDTH,
            height: MAP_HEIGHT,
            tiles,
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        Some((y * self.width + x) as usize)
    }

    fn tile_at(&self, x: i32, y: i32) -> TileKind {
        self.index(x, y)
            .map(|index| self.tiles[index])
            .unwrap_or(TileKind::BedrockWall)
    }

    fn is_walkable(&self, x: i32, y: i32) -> bool {
        matches!(self.tile_at(x, y), TileKind::Floor)
    }
}

impl TileKind {
    fn to_cell(self) -> StyledCell {
        match self {
            Self::Floor => StyledCell {
                ch: '.',
                fg: Color::DarkGray,
                bg: Color::Reset,
            },
            Self::StoneWall => StyledCell {
                ch: '#',
                fg: Color::Gray,
                bg: Color::Reset,
            },
            Self::BedrockWall => StyledCell {
                ch: '%',
                fg: Color::White,
                bg: Color::Reset,
            },
        }
    }
}

impl WorldLayout {
    fn new() -> Self {
        let room = Area {
            x: (MAP_WIDTH - ROOM_SIZE) / 2,
            y: (MAP_HEIGHT - ROOM_SIZE) / 2,
            width: ROOM_SIZE,
            height: ROOM_SIZE,
        };
        let core = Area {
            x: room.x + (room.width - CORE_SIZE) / 2,
            y: room.y + (room.height - CORE_SIZE) / 2,
            width: CORE_SIZE,
            height: CORE_SIZE,
        };

        Self { room, core }
    }
}

fn focus_structure_kind(world: &mut World, kind: StructureKind) {
    let mut query = world.query::<(Entity, &Position, &Structure)>();
    let target = query.iter(world).find_map(|(entity, position, structure)| {
        if structure.kind == kind {
            Some((entity, kind.area_at(*position).center()))
        } else {
            None
        }
    });

    match target {
        Some((entity, position)) => {
            world.resource_mut::<Camera>().mode = CameraMode::FocusPoint(position);
            world.resource_mut::<SelectionState>().target =
                Some(SelectionTarget::Structure(entity));
            push_chat_line(world, format!("System: camera jumped to {}", kind.label()));
        }
        None => push_chat_line(
            world,
            format!("System: no completed {} found", kind.label()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_ticks(world: &mut World, ticks: usize) {
        let mut schedule = build_schedule();
        for _ in 0..ticks {
            schedule.run(world);
        }
    }

    #[test]
    fn worker_costs_follow_fibonacci_like_growth() {
        assert_eq!(next_worker_cost(0), 1);
        assert_eq!(next_worker_cost(1), 2);
        assert_eq!(next_worker_cost(2), 3);
        assert_eq!(next_worker_cost(3), 5);
        assert_eq!(next_worker_cost(4), 8);
    }

    #[test]
    fn player_mining_adds_stone_to_stockpile() {
        let mut world = bootstrap_world();
        move_player(&mut world, -1, 0);
        start_player_mining(&mut world);
        run_ticks(&mut world, usize::from(MINING_TICKS));

        assert_eq!(world.resource::<StoneStockpile>().stone, 1);
    }

    #[test]
    fn worker_can_path_around_core_and_deposit_stone() {
        let mut world = bootstrap_world();
        world.resource_mut::<StoneStockpile>().stone = 1;
        focus_core(&mut world);
        create_worker(&mut world);

        {
            let layout = *world.resource::<WorldLayout>();
            let mut query =
                world.query_filtered::<(&mut Position, &mut WorkerTask), With<Worker>>();
            let (mut position, mut task) = query.iter_mut(&mut world).next().unwrap();
            *position = Position {
                x: layout.room.x - 1,
                y: layout.room.y + 1,
            };
            *task = WorkerTask {
                mode: WorkerMode::Closest,
                state: WorkerState::MovingToMine {
                    target: Position {
                        x: layout.room.x + layout.room.width,
                        y: layout.room.y + 1,
                    },
                },
                cargo_stone: 0,
                step_cooldown: 0,
            };
        }

        run_ticks(&mut world, 400);

        assert!(world.resource::<StoneStockpile>().stone >= 1);
    }

    #[test]
    fn build_preview_rejects_core_overlap() {
        let mut world = bootstrap_world();
        let core = world.resource::<WorldLayout>().core;
        world.resource_mut::<BuildState>().preview = Some(BuildPreview {
            kind: StructureKind::Barracks,
            origin: Position {
                x: core.x,
                y: core.y,
            },
        });
        let preview = world.resource::<BuildState>().preview.unwrap();

        assert!(!can_place_structure(&mut world, preview));
    }

    #[test]
    fn workers_build_barracks_from_stockpile() {
        let mut world = bootstrap_world();
        world.resource_mut::<StoneStockpile>().stone = 12;
        focus_core(&mut world);
        create_worker(&mut world);
        open_build_menu(&mut world);
        choose_menu_slot(&mut world, 1);
        {
            let layout = world.resource::<WorldLayout>().room;
            world.resource_mut::<BuildState>().preview = Some(BuildPreview {
                kind: StructureKind::Barracks,
                origin: Position {
                    x: layout.x,
                    y: layout.y + layout.height - StructureKind::Barracks.height(),
                },
            });
        }
        confirm_build_preview(&mut world);
        run_ticks(&mut world, 300);

        let mut query = world.query::<&Structure>();
        assert!(
            query
                .iter(&world)
                .any(|structure| structure.kind == StructureKind::Barracks)
        );
    }

    #[test]
    fn selected_barracks_can_train_troops() {
        let mut world = bootstrap_world();
        world.resource_mut::<StoneStockpile>().stone = 20;
        focus_core(&mut world);
        create_worker(&mut world);
        open_build_menu(&mut world);
        choose_menu_slot(&mut world, 1);
        {
            let layout = world.resource::<WorldLayout>().room;
            world.resource_mut::<BuildState>().preview = Some(BuildPreview {
                kind: StructureKind::Barracks,
                origin: Position {
                    x: layout.x,
                    y: layout.y + layout.height - StructureKind::Barracks.height(),
                },
            });
        }
        confirm_build_preview(&mut world);
        run_ticks(&mut world, 300);

        focus_structure_kind(&mut world, StructureKind::Barracks);
        let stone_before_training = world.resource::<StoneStockpile>().stone;
        train_selected_barracks_slot(&mut world, 1);
        train_selected_barracks_slot(&mut world, 2);

        assert_eq!(count_troops_of_kind(&mut world, TroopKind::Militia), 1);
        assert_eq!(count_troops_of_kind(&mut world, TroopKind::Archer), 1);
        assert_eq!(
            world.resource::<StoneStockpile>().stone,
            stone_before_training
                - TroopKind::Militia.stone_cost()
                - TroopKind::Archer.stone_cost()
        );
    }

    #[test]
    fn can_select_workers_and_troops() {
        let mut world = bootstrap_world();
        world.resource_mut::<StoneStockpile>().stone = 20;
        focus_core(&mut world);
        create_worker(&mut world);
        open_build_menu(&mut world);
        choose_menu_slot(&mut world, 1);
        {
            let layout = world.resource::<WorldLayout>().room;
            world.resource_mut::<BuildState>().preview = Some(BuildPreview {
                kind: StructureKind::Barracks,
                origin: Position {
                    x: layout.x,
                    y: layout.y + layout.height - StructureKind::Barracks.height(),
                },
            });
        }
        confirm_build_preview(&mut world);
        run_ticks(&mut world, 300);

        focus_structure_kind(&mut world, StructureKind::Barracks);
        train_selected_barracks_slot(&mut world, 1);

        select_next_worker(&mut world);
        assert!(selected_worker_snapshot(&mut world).is_some());

        select_next_troop(&mut world);
        assert!(selected_troop_snapshot(&mut world).is_some());
    }

    #[test]
    fn scout_workers_spread_across_lanes() {
        let mut world = bootstrap_world();
        world.resource_mut::<StoneStockpile>().stone = 3;
        focus_core(&mut world);
        create_worker(&mut world);
        create_worker(&mut world);

        select_next_worker(&mut world);
        toggle_selected_worker_mode(&mut world);
        select_next_worker(&mut world);
        toggle_selected_worker_mode(&mut world);

        let mut query = world.query_filtered::<&WorkerTask, With<Worker>>();
        let lanes = query
            .iter(&world)
            .filter_map(|task| match task.mode {
                WorkerMode::Scout(lane) => Some(lane),
                WorkerMode::Closest => None,
            })
            .collect::<Vec<_>>();

        assert_eq!(lanes.len(), 2);
        assert_ne!(lanes[0], lanes[1]);
    }

    #[test]
    fn workers_prioritize_construction_when_stone_exists() {
        let mut world = bootstrap_world();
        world.resource_mut::<StoneStockpile>().stone = 6;
        focus_core(&mut world);
        create_worker(&mut world);
        open_build_menu(&mut world);
        choose_menu_slot(&mut world, 2);
        {
            let layout = world.resource::<WorldLayout>().room;
            world.resource_mut::<BuildState>().preview = Some(BuildPreview {
                kind: StructureKind::SupplyDepot,
                origin: Position {
                    x: layout.x + layout.width - StructureKind::SupplyDepot.width(),
                    y: layout.y + layout.height - StructureKind::SupplyDepot.height(),
                },
            });
        }
        confirm_build_preview(&mut world);
        run_ticks(&mut world, 120);

        let mut site_query = world.query::<&ConstructionSite>();
        let delivered = site_query
            .iter(&world)
            .next()
            .map(|site| site.stone_delivered)
            .unwrap_or(0);
        assert!(delivered > 0 || count_structures(&mut world) > 0);
    }
}
