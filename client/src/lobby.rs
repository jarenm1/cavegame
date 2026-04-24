use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use protocol::{
    CommandResponse, CreateLobbyRequest, EntityView, FoggedTile, Footprint, JoinLobbyRequest,
    LobbyJoinResponse, LobbyStatusResponse, PlayerCommand, PlayerPacket, Position, SessionAuth,
    StructureKind, TileKind, UnitKind, UnitOrderMode,
};
use ratatui::{layout::Rect, style::Color};

use crate::game::{GameplaySnapshot, StyledCell};

const LOBBY_POLL_INTERVAL: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditField {
    PlayerName,
    LobbyCode,
    ServerUrl,
}

impl EditField {
    fn label(self) -> &'static str {
        match self {
            Self::PlayerName => "player name",
            Self::LobbyCode => "lobby code",
            Self::ServerUrl => "server url",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LobbyEditor {
    field: EditField,
    buffer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LobbySession {
    code: String,
    auth: SessionAuth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RemoteCamera {
    width: u16,
    height: u16,
    origin_x: i32,
    origin_y: i32,
    follow_anchor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BuildPreview {
    structure: StructureKind,
    origin: Position,
}

pub struct LobbyState {
    server_url: String,
    player_name: String,
    lobby_code: String,
    session: Option<LobbySession>,
    status: Option<LobbyStatusResponse>,
    editor: Option<LobbyEditor>,
    message: String,
    last_poll_at: Instant,
    camera: RemoteCamera,
    selected_entity_id: Option<u32>,
    build_menu_open: bool,
    build_preview: Option<BuildPreview>,
    attack_move_armed: bool,
}

impl LobbyState {
    pub fn new() -> Self {
        Self {
            server_url: "http://127.0.0.1:8787".to_string(),
            player_name: "Player".to_string(),
            lobby_code: String::new(),
            session: None,
            status: None,
            editor: None,
            message: "Set a name, then create or join a lobby.".to_string(),
            last_poll_at: Instant::now(),
            camera: RemoteCamera {
                width: 48,
                height: 24,
                origin_x: 0,
                origin_y: 0,
                follow_anchor: true,
            },
            selected_entity_id: None,
            build_menu_open: false,
            build_preview: None,
            attack_move_armed: false,
        }
    }

    pub fn tick(&mut self) {
        if self.session.is_none() || self.last_poll_at.elapsed() < LOBBY_POLL_INTERVAL {
            return;
        }

        if let Err(error) = self.refresh_status() {
            self.message = format!("Lobby refresh failed: {error}");
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }

        if self.editor.is_some() {
            match key.code {
                KeyCode::Esc => {
                    let label = self
                        .editor
                        .as_ref()
                        .map(|editor| editor.field.label())
                        .unwrap_or("field");
                    self.editor = None;
                    self.message = format!("Canceled editing {}", label);
                }
                KeyCode::Enter => {
                    self.commit_editor();
                }
                KeyCode::Backspace => {
                    if let Some(editor) = &mut self.editor {
                        editor.buffer.pop();
                    }
                }
                KeyCode::Char(ch) => {
                    if let Some(editor) = &mut self.editor {
                        editor.buffer.push(ch);
                    }
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char('n') => self.start_edit(EditField::PlayerName),
            KeyCode::Char('k') => self.start_edit(EditField::LobbyCode),
            KeyCode::Char('u') => self.start_edit(EditField::ServerUrl),
            KeyCode::Char('c') => {
                if let Err(error) = self.create_lobby() {
                    self.message = format!("Create lobby failed: {error}");
                }
            }
            KeyCode::Char('j') => {
                if let Err(error) = self.join_lobby() {
                    self.message = format!("Join lobby failed: {error}");
                }
            }
            KeyCode::Char('r') => {
                if let Err(error) = self.refresh_status() {
                    self.message = format!("Lobby refresh failed: {error}");
                }
            }
            _ => {}
        }
    }

    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![
            "Lobby".to_string(),
            String::new(),
            format!("Server: {}", self.server_url),
            format!("Name: {}", self.player_name),
            format!(
                "Code: {}",
                if self.lobby_code.is_empty() {
                    "<unset>"
                } else {
                    &self.lobby_code
                }
            ),
            String::new(),
            format!("Status: {}", self.message),
        ];

        if let Some(editor) = &self.editor {
            lines.push(String::new());
            lines.push(format!(
                "Editing {}: {}",
                editor.field.label(),
                editor.buffer
            ));
            lines.push("Type to edit, Enter to save, Esc to cancel.".to_string());
        }

        if let Some(status) = &self.status {
            lines.push(String::new());
            lines.push(format!(
                "Lobby {} {}",
                status.lobby.code,
                if status.lobby.started {
                    "(match started)"
                } else {
                    "(waiting for players)"
                }
            ));
            for player in &status.lobby.players {
                lines.push(format!("P{} {}", player.player_id.0 + 1, player.name));
            }

            if let Some(packet) = &status.packet {
                let visible_tiles = packet
                    .map
                    .tiles
                    .iter()
                    .filter(|tile| matches!(tile, FoggedTile::Visible(_)))
                    .count();
                let explored_tiles = packet
                    .map
                    .tiles
                    .iter()
                    .filter(|tile| matches!(tile, FoggedTile::Explored(_) | FoggedTile::Visible(_)))
                    .count();
                lines.push(String::new());
                lines.push("Server Packet".to_string());
                lines.push(format!("Tick: {}", packet.tick));
                lines.push(format!("Visible entities: {}", packet.entities.len()));
                lines.push(format!("Visible tiles: {}", visible_tiles));
                lines.push(format!("Explored tiles: {}", explored_tiles));
            }
        }

        lines.push(String::new());
        lines.push("Actions".to_string());
        lines.push("n Edit name".to_string());
        lines.push("k Edit lobby code".to_string());
        lines.push("u Edit server url".to_string());
        lines.push("c Create lobby".to_string());
        lines.push("j Join typed code".to_string());
        lines.push("r Refresh lobby".to_string());
        lines.push("g Gameplay page after match starts".to_string());
        lines.push("Tab Switch pages".to_string());
        lines.push("q Quit".to_string());
        lines
    }

    pub fn can_enter_match(&self) -> bool {
        self.status
            .as_ref()
            .map(|status| status.lobby.started)
            .unwrap_or(false)
    }

    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = message.into();
    }

    pub fn is_editing(&self) -> bool {
        self.editor.is_some()
    }

    fn move_selected_or_pan(&mut self, dx: i32, dy: i32) {
        if let Some(entity_id) = self.selected_controllable_unit_id() {
            let command = if self.attack_move_armed {
                PlayerCommand::AttackMoveUnit { entity_id, dx, dy }
            } else {
                PlayerCommand::MoveUnit { entity_id, dx, dy }
            };
            self.attack_move_armed = false;
            if let Err(error) = self.issue_command(command) {
                self.message = format!("Move failed: {error}");
            }
        } else {
            self.attack_move_armed = false;
            self.pan_camera(dx, dy);
        }
    }

    fn mine_with_selected_worker(&mut self) -> Result<()> {
        let entity_id = self
            .selected_worker_id()
            .context("select one of your workers first")?;
        let packet = self
            .current_packet()
            .context("no server packet available")?;
        let worker = packet
            .entities
            .iter()
            .find(|entity| entity.network_id == entity_id)
            .context("selected worker is no longer available")?;

        let target = adjacent_positions(worker.position)
            .into_iter()
            .find(|position| {
                tile_at(packet, *position)
                    .map(|tile| matches!(tile, FoggedTile::Visible(TileKind::Stone)))
                    .unwrap_or(false)
            })
            .context("no visible adjacent stone next to the selected worker")?;

        self.issue_command(PlayerCommand::Mine { entity_id, target })
    }

    fn train_selected_core_worker(&mut self) -> Result<()> {
        let entity = self.selected_entity().context("select your core first")?;
        if entity.structure != Some(StructureKind::Core) {
            anyhow::bail!("selected entity is not your core");
        }

        self.issue_command(PlayerCommand::TrainWorker {
            structure_id: entity.network_id,
        })
    }

    fn train_selected_troop(&mut self, kind: UnitKind) -> Result<()> {
        let entity = self
            .selected_entity()
            .context("select your barracks first")?;
        if entity.structure != Some(StructureKind::Barracks) {
            anyhow::bail!("selected entity is not a barracks");
        }

        self.issue_command(PlayerCommand::TrainTroop {
            structure_id: entity.network_id,
            kind,
        })
    }

    fn train_selected_slot(&mut self, slot: u8) -> Result<()> {
        let entity = self.selected_entity().context("select a structure first")?;
        match (entity.structure, slot) {
            (Some(StructureKind::Core), 1) => self.train_selected_core_worker(),
            (Some(StructureKind::Barracks), 1) => self.train_selected_troop(UnitKind::Militia),
            (Some(StructureKind::Barracks), 2) => self.train_selected_troop(UnitKind::Archer),
            _ => anyhow::bail!("no action is bound to that slot for the current selection"),
        }
    }

    fn start_build_preview(&mut self, structure: StructureKind) {
        self.build_menu_open = false;
        self.attack_move_armed = false;
        self.build_preview = Some(BuildPreview {
            structure,
            origin: Position {
                x: self.camera.origin_x + i32::from(self.camera.width) / 2,
                y: self.camera.origin_y + i32::from(self.camera.height) / 2,
            },
        });
        self.clamp_build_preview();
        self.message = format!("{} preview active.", structure.label());
    }

    fn move_build_preview(&mut self, dx: i32, dy: i32) {
        if let Some(preview) = &mut self.build_preview {
            preview.origin.x += dx;
            preview.origin.y += dy;
            self.clamp_build_preview();
        }
    }

    fn clamp_build_preview(&mut self) {
        let packet = self.current_packet().cloned();
        let Some(packet) = packet else {
            return;
        };
        let Some(preview) = &mut self.build_preview else {
            return;
        };
        let max_x = i32::from(packet.map.width) - i32::from(preview.structure.width());
        let max_y = i32::from(packet.map.height) - i32::from(preview.structure.height());
        preview.origin.x = preview.origin.x.clamp(0, max_x.max(0));
        preview.origin.y = preview.origin.y.clamp(0, max_y.max(0));
    }

    fn confirm_build_preview(&mut self) -> Result<()> {
        let preview = self
            .build_preview
            .take()
            .context("no build preview active")?;
        self.issue_command(PlayerCommand::Build {
            structure: preview.structure,
            origin: preview.origin,
        })
    }

    fn select_next_owned_worker(&mut self) {
        let Some(packet) = self.current_packet() else {
            self.message = "No server packet available.".to_string();
            return;
        };

        let mut workers = packet
            .entities
            .iter()
            .filter(|entity| entity.owner == packet.player && entity.unit == Some(UnitKind::Worker))
            .map(|entity| entity.network_id)
            .collect::<Vec<_>>();
        workers.sort_unstable();
        if workers.is_empty() {
            self.message = "No owned workers are visible.".to_string();
            return;
        }

        let next = self
            .selected_entity_id
            .and_then(|selected| workers.iter().position(|entity_id| *entity_id == selected))
            .map(|index| workers[(index + 1) % workers.len()])
            .unwrap_or(workers[0]);

        self.attack_move_armed = false;
        self.selected_entity_id = Some(next);
        self.focus_selected_entity();
        self.message = format!("Selected worker {}", next);
    }

    fn select_next_owned_troop(&mut self) {
        self.select_next_owned_matching(
            |entity, player| {
                entity.owner == player
                    && matches!(entity.unit, Some(UnitKind::Militia | UnitKind::Archer))
            },
            "troop",
        );
    }

    fn select_next_owned_barracks(&mut self) {
        self.select_next_owned_matching(
            |entity, player| {
                entity.owner == player && entity.structure == Some(StructureKind::Barracks)
            },
            "barracks",
        );
    }

    fn select_next_owned_matching(
        &mut self,
        predicate: impl Fn(&EntityView, protocol::PlayerId) -> bool,
        label: &str,
    ) {
        let Some(packet) = self.current_packet() else {
            self.message = "No server packet available.".to_string();
            return;
        };

        let mut ids = packet
            .entities
            .iter()
            .filter(|entity| predicate(entity, packet.player))
            .map(|entity| entity.network_id)
            .collect::<Vec<_>>();
        ids.sort_unstable();
        if ids.is_empty() {
            self.message = format!("No owned {} are visible.", label);
            return;
        }

        let next = self
            .selected_entity_id
            .and_then(|selected| ids.iter().position(|entity_id| *entity_id == selected))
            .map(|index| ids[(index + 1) % ids.len()])
            .unwrap_or(ids[0]);

        self.attack_move_armed = false;
        self.selected_entity_id = Some(next);
        self.focus_selected_entity();
        self.message = format!("Selected {} {}", label, next);
    }

    fn select_core(&mut self) {
        let Some(packet) = self.current_packet() else {
            return;
        };
        let core_id = packet
            .entities
            .iter()
            .find(|entity| {
                entity.owner == packet.player && entity.structure == Some(StructureKind::Core)
            })
            .map(|core| core.network_id);
        if let Some(core_id) = core_id {
            self.attack_move_armed = false;
            self.selected_entity_id = Some(core_id);
        }
    }

    fn focus_selected_entity(&mut self) {
        let packet = self.current_packet().cloned();
        let Some(packet) = packet else {
            return;
        };
        if let Some(entity) = self.selected_entity_from_packet(&packet) {
            self.camera.follow_anchor = false;
            self.camera.origin_x = entity.position.x - i32::from(self.camera.width) / 2;
            self.camera.origin_y = entity.position.y - i32::from(self.camera.height) / 2;
            self.clamp_camera(&packet);
        }
    }

    fn selected_worker_id(&self) -> Option<u32> {
        let entity = self.selected_entity()?;
        if entity.unit == Some(UnitKind::Worker) {
            Some(entity.network_id)
        } else {
            None
        }
    }

    fn selected_controllable_unit_id(&self) -> Option<u32> {
        let entity = self.selected_entity()?;
        if entity.unit.is_some() {
            Some(entity.network_id)
        } else {
            None
        }
    }

    fn selected_combat_unit_id(&self) -> Option<u32> {
        let entity = self.selected_entity()?;
        if matches!(entity.unit, Some(UnitKind::Militia | UnitKind::Archer)) {
            Some(entity.network_id)
        } else {
            None
        }
    }

    fn toggle_selected_hold_position(&mut self) -> Result<()> {
        let entity_id = self
            .selected_controllable_unit_id()
            .context("select one of your units first")?;
        self.attack_move_armed = false;
        self.issue_command(PlayerCommand::ToggleHoldPosition { entity_id })
    }

    fn arm_attack_move(&mut self) -> Result<()> {
        let _ = self
            .selected_combat_unit_id()
            .context("select one of your troops first")?;
        self.attack_move_armed = true;
        self.message = "Attack-move armed. Choose a direction.".to_string();
        Ok(())
    }

    fn selected_entity(&self) -> Option<&EntityView> {
        let packet = self.current_packet()?;
        self.selected_entity_from_packet(packet)
    }

    fn selected_entity_from_packet<'a>(&self, packet: &'a PlayerPacket) -> Option<&'a EntityView> {
        let selected_entity_id = self.selected_entity_id?;
        packet
            .entities
            .iter()
            .find(|entity| entity.network_id == selected_entity_id)
    }

    fn current_packet(&self) -> Option<&PlayerPacket> {
        self.status.as_ref()?.packet.as_ref()
    }

    fn issue_command(&mut self, command: PlayerCommand) -> Result<()> {
        let session = self.session.as_ref().context("join a lobby first")?;
        let response: CommandResponse = reqwest::blocking::Client::new()
            .post(format!(
                "{}/api/lobbies/{}/command?player_id={}&token={}",
                self.server_url.trim_end_matches('/'),
                session.code,
                session.auth.player_id.0,
                session.auth.session_token
            ))
            .json(&command)
            .send()
            .context("request failed")?
            .error_for_status()
            .context("server rejected command")?
            .json()
            .context("invalid command response")?;

        self.status = Some(LobbyStatusResponse {
            lobby: response.lobby.clone(),
            auth: Some(session.auth.clone()),
            packet: Some(response.packet),
        });
        self.last_poll_at = Instant::now();
        self.message = response.message;
        self.focus_selected_entity();
        Ok(())
    }

    pub fn handle_gameplay_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }

        if self.build_preview.is_some() {
            match key.code {
                KeyCode::Esc => {
                    self.build_preview = None;
                    self.message = "Build preview canceled.".to_string();
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    if let Err(error) = self.confirm_build_preview() {
                        self.message = format!("Build failed: {error}");
                    }
                }
                KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('w') => {
                    self.move_build_preview(0, -1)
                }
                KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('s') => {
                    self.move_build_preview(0, 1)
                }
                KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => {
                    self.move_build_preview(-1, 0)
                }
                KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => {
                    self.move_build_preview(1, 0)
                }
                _ => {}
            }
            return;
        }

        if self.build_menu_open {
            match key.code {
                KeyCode::Esc => {
                    self.build_menu_open = false;
                    self.message = "Build menu closed.".to_string();
                }
                KeyCode::Char('1') => self.start_build_preview(StructureKind::Barracks),
                KeyCode::Char('2') => self.start_build_preview(StructureKind::SupplyDepot),
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Esc => {
                self.attack_move_armed = false;
                self.selected_entity_id = None;
                self.message = "Selection cleared.".to_string();
            }
            KeyCode::Char('r') => {
                if let Err(error) = self.refresh_status() {
                    self.message = format!("Gameplay refresh failed: {error}");
                }
            }
            KeyCode::Char('c') => {
                self.select_core();
                self.camera.follow_anchor = true;
                self.recenter_camera();
                self.message = "Camera centered on your base.".to_string();
            }
            KeyCode::Char('u') => self.select_next_owned_worker(),
            KeyCode::Char('t') => self.select_next_owned_troop(),
            KeyCode::Char('f') => self.select_next_owned_barracks(),
            KeyCode::Char('b') => {
                self.attack_move_armed = false;
                self.build_menu_open = true;
                self.message = "Build menu opened.".to_string();
            }
            KeyCode::Char('1') => {
                if let Err(error) = self.train_selected_slot(1) {
                    self.message = format!("Train failed: {error}");
                }
            }
            KeyCode::Char('2') => {
                if let Err(error) = self.train_selected_slot(2) {
                    self.message = format!("Train failed: {error}");
                }
            }
            KeyCode::Char('m') => {
                if let Err(error) = self.mine_with_selected_worker() {
                    self.message = format!("Mine failed: {error}");
                }
            }
            KeyCode::Char('x') => {
                if let Err(error) = self.toggle_selected_hold_position() {
                    self.message = format!("Order failed: {error}");
                }
            }
            KeyCode::Char('g') => {
                if let Err(error) = self.arm_attack_move() {
                    self.message = format!("Order failed: {error}");
                }
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('w') => {
                self.move_selected_or_pan(0, -1)
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('s') => {
                self.move_selected_or_pan(0, 1)
            }
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('a') => {
                self.move_selected_or_pan(-1, 0)
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('d') => {
                self.move_selected_or_pan(1, 0)
            }
            _ => {}
        }
    }

    pub fn gameplay_snapshot(&mut self, map_area: Rect) -> GameplaySnapshot {
        self.camera.width = map_area.width.max(1);
        self.camera.height = map_area.height.max(1);

        let status = self.status.clone();
        let Some(status) = status else {
            return placeholder_snapshot(
                "Gameplay",
                "Waiting for Lobby",
                vec![
                    "No lobby session is active.".to_string(),
                    "Go back to the lobby page and create or join a lobby.".to_string(),
                ],
                vec![self.message.clone()],
            );
        };

        let Some(packet) = status.packet.clone() else {
            return placeholder_snapshot(
                "Gameplay",
                "Waiting for Match",
                vec![
                    format!("Lobby {}", status.lobby.code),
                    "Match has not started yet.".to_string(),
                    "Waiting for another player.".to_string(),
                ],
                vec![self.message.clone()],
            );
        };

        if self.camera.follow_anchor {
            self.recenter_camera_with_packet(&packet);
        }
        self.clamp_camera(&packet);

        let mut map_rows = vec![
            vec![
                StyledCell {
                    ch: ' ',
                    fg: Color::Reset,
                    bg: Color::Reset,
                };
                usize::from(self.camera.width)
            ];
            usize::from(self.camera.height)
        ];

        for screen_y in 0..self.camera.height {
            for screen_x in 0..self.camera.width {
                let world_x = self.camera.origin_x + i32::from(screen_x);
                let world_y = self.camera.origin_y + i32::from(screen_y);
                map_rows[usize::from(screen_y)][usize::from(screen_x)] = self.fogged_tile_cell(
                    &packet,
                    Position {
                        x: world_x,
                        y: world_y,
                    },
                );
            }
        }

        for entity in &packet.entities {
            overlay_entity(
                &mut map_rows,
                self.camera,
                packet.player,
                entity,
                self.selected_entity_id == Some(entity.network_id),
            );
        }

        if let Some(preview) = self.build_preview {
            overlay_build_preview(&mut map_rows, self.camera, preview);
        }

        let visible_tiles = packet
            .map
            .tiles
            .iter()
            .filter(|tile| matches!(tile, FoggedTile::Visible(_)))
            .count();
        let explored_tiles = packet
            .map
            .tiles
            .iter()
            .filter(|tile| matches!(tile, FoggedTile::Explored(_) | FoggedTile::Visible(_)))
            .count();
        let own_entities = packet
            .entities
            .iter()
            .filter(|entity| entity.owner == packet.player)
            .count();
        let enemy_entities = packet.entities.len().saturating_sub(own_entities);
        let selected = self.selected_entity_from_packet(&packet);

        let (panel_title, mut panel_lines) = if let Some(preview) = self.build_preview {
            (
                "Build".to_string(),
                vec![
                    format!("{} preview", preview.structure.label()),
                    format!("Cost: {} stone", preview.structure.stone_cost()),
                    format!(
                        "Footprint: {}x{}",
                        preview.structure.width(),
                        preview.structure.height()
                    ),
                    String::new(),
                    "Controls".to_string(),
                    "Move ghost: arrows / hjkl / wasd".to_string(),
                    "Place: Enter or Space".to_string(),
                    "Cancel: Esc".to_string(),
                ],
            )
        } else if self.build_menu_open {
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
        } else if let Some(entity) = selected {
            if entity.unit == Some(UnitKind::Worker) {
                (
                    "Worker".to_string(),
                    vec![
                        format!("Worker {}", entity.network_id),
                        format!("Position: {}, {}", entity.position.x, entity.position.y),
                        format!(
                            "Order: {}",
                            entity
                                .order_mode
                                .unwrap_or(UnitOrderMode::Aggressive)
                                .label()
                        ),
                        format!(
                            "Health: {}/{}",
                            entity.health.map(|health| health.current).unwrap_or(0),
                            entity.health.map(|health| health.max).unwrap_or(0)
                        ),
                        String::new(),
                        "Actions".to_string(),
                        "Move: arrows / hjkl / wasd".to_string(),
                        "m Mine adjacent stone".to_string(),
                        "x Toggle hold position".to_string(),
                        "u Next worker".to_string(),
                        "Esc Clear selection".to_string(),
                    ],
                )
            } else if matches!(entity.unit, Some(UnitKind::Militia | UnitKind::Archer)) {
                (
                    "Troop".to_string(),
                    vec![
                        format!("{} {}", entity.unit.unwrap().label(), entity.network_id),
                        format!("Position: {}, {}", entity.position.x, entity.position.y),
                        format!(
                            "Order: {}",
                            entity
                                .order_mode
                                .unwrap_or(UnitOrderMode::Aggressive)
                                .label()
                        ),
                        format!(
                            "Health: {}/{}",
                            entity.health.map(|health| health.current).unwrap_or(0),
                            entity.health.map(|health| health.max).unwrap_or(0)
                        ),
                        String::new(),
                        "Actions".to_string(),
                        "Move / attack: arrows / hjkl / wasd".to_string(),
                        if self.attack_move_armed {
                            "Attack-move: choose direction".to_string()
                        } else {
                            "g Attack-move next direction".to_string()
                        },
                        "x Toggle hold position".to_string(),
                        "t Next troop".to_string(),
                        "Esc Clear selection".to_string(),
                    ],
                )
            } else if entity.structure == Some(StructureKind::Core) {
                (
                    "Core".to_string(),
                    vec![
                        "Core selected".to_string(),
                        String::new(),
                        "Actions".to_string(),
                        format!("1 Train worker ({} stone)", packet.next_worker_cost),
                        "b Build menu".to_string(),
                        "c Recenter camera".to_string(),
                        "Esc Clear selection".to_string(),
                    ],
                )
            } else if entity.structure == Some(StructureKind::Barracks) {
                (
                    "Barracks".to_string(),
                    vec![
                        "Barracks selected".to_string(),
                        format!(
                            "Health: {}/{}",
                            entity.health.map(|health| health.current).unwrap_or(0),
                            entity.health.map(|health| health.max).unwrap_or(0)
                        ),
                        String::new(),
                        "Actions".to_string(),
                        format!("1 Train militia ({} stone)", UnitKind::Militia.stone_cost()),
                        format!("2 Train archer ({} stone)", UnitKind::Archer.stone_cost()),
                        "f Next barracks".to_string(),
                        "Esc Clear selection".to_string(),
                    ],
                )
            } else {
                (
                    "Selection".to_string(),
                    vec![
                        format!("Entity {}", entity.network_id),
                        "Selected structure".to_string(),
                        "c Recenter camera".to_string(),
                        "Esc Clear selection".to_string(),
                    ],
                )
            }
        } else {
            (
                "Remote View".to_string(),
                vec![
                    "Server-authoritative gameplay".to_string(),
                    String::new(),
                    "Controls".to_string(),
                    "u Select next worker".to_string(),
                    "t Select next troop".to_string(),
                    "f Select next barracks".to_string(),
                    "c Select core / center camera".to_string(),
                    "b Build menu".to_string(),
                    "g Arm attack-move for selected troop".to_string(),
                    "x Toggle hold position on selected unit".to_string(),
                    "Move camera: arrows / hjkl / wasd".to_string(),
                    "r Refresh from server".to_string(),
                ],
            )
        };

        panel_lines.push(String::new());
        panel_lines.push("Economy".to_string());
        panel_lines.push(format!("Stone: {}", packet.stone));
        panel_lines.push(format!("Next worker: {}", packet.next_worker_cost));
        panel_lines.push(format!(
            "Troops: {}/{}",
            packet.troop_count, packet.troop_cap
        ));
        panel_lines.push(format!("Visible entities: {}", packet.entities.len()));
        panel_lines.push(format!("Owned entities: {}", own_entities));
        panel_lines.push(format!("Visible enemies: {}", enemy_entities));
        panel_lines.push(format!("Visible tiles: {}", visible_tiles));
        panel_lines.push(format!("Explored tiles: {}", explored_tiles));
        panel_lines.push(format!("Tick: {}", packet.tick));
        panel_lines.push(format!(
            "Camera: {}, {}",
            self.camera.origin_x, self.camera.origin_y
        ));

        GameplaySnapshot {
            title: format!("Match {}", status.lobby.code),
            map_rows,
            panel_title,
            panel_lines,
            chat_lines: vec![
                self.message.clone(),
                format!("Lobby {}", status.lobby.code),
                "Authoritative server packet rendered.".to_string(),
            ],
        }
    }

    fn start_edit(&mut self, field: EditField) {
        let buffer = match field {
            EditField::PlayerName => self.player_name.clone(),
            EditField::LobbyCode => self.lobby_code.clone(),
            EditField::ServerUrl => self.server_url.clone(),
        };
        self.editor = Some(LobbyEditor { field, buffer });
        self.message = format!("Editing {}", field.label());
    }

    fn commit_editor(&mut self) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        let value = editor.buffer.trim().to_string();
        match editor.field {
            EditField::PlayerName => self.player_name = value,
            EditField::LobbyCode => self.lobby_code = value.to_ascii_uppercase(),
            EditField::ServerUrl => self.server_url = value,
        }
        self.message = format!("Updated {}", editor.field.label());
    }

    fn create_lobby(&mut self) -> Result<()> {
        let response: LobbyJoinResponse = reqwest::blocking::Client::new()
            .post(format!(
                "{}/api/lobbies",
                self.server_url.trim_end_matches('/')
            ))
            .json(&CreateLobbyRequest {
                player_name: self.player_name.clone(),
            })
            .send()
            .context("request failed")?
            .error_for_status()
            .context("server rejected create request")?
            .json()
            .context("invalid create response")?;

        self.finish_join(response);
        Ok(())
    }

    fn join_lobby(&mut self) -> Result<()> {
        let code = self.lobby_code.trim().to_ascii_uppercase();
        if code.is_empty() {
            anyhow::bail!("lobby code is empty");
        }

        let response: LobbyJoinResponse = reqwest::blocking::Client::new()
            .post(format!(
                "{}/api/lobbies/{}/join",
                self.server_url.trim_end_matches('/'),
                code
            ))
            .json(&JoinLobbyRequest {
                player_name: self.player_name.clone(),
            })
            .send()
            .context("request failed")?
            .error_for_status()
            .context("server rejected join request")?
            .json()
            .context("invalid join response")?;

        self.finish_join(response);
        Ok(())
    }

    fn refresh_status(&mut self) -> Result<()> {
        let Some(session) = &self.session else {
            anyhow::bail!("join or create a lobby first");
        };
        let response: LobbyStatusResponse = reqwest::blocking::Client::new()
            .get(format!(
                "{}/api/lobbies/{}?player_id={}&token={}",
                self.server_url.trim_end_matches('/'),
                session.code,
                session.auth.player_id.0,
                session.auth.session_token
            ))
            .send()
            .context("request failed")?
            .error_for_status()
            .context("server rejected status request")?
            .json()
            .context("invalid lobby status response")?;

        self.status = Some(response.clone());
        self.last_poll_at = Instant::now();
        self.message = if response.lobby.started {
            format!("Lobby {} is ready", response.lobby.code)
        } else {
            format!(
                "Lobby {} waiting for player {}/{}",
                response.lobby.code,
                response.lobby.players.len(),
                response.lobby.capacity
            )
        };
        Ok(())
    }

    fn finish_join(&mut self, response: LobbyJoinResponse) {
        self.lobby_code = response.lobby.code.clone();
        self.session = Some(LobbySession {
            code: response.lobby.code.clone(),
            auth: response.auth.clone(),
        });
        self.status = Some(LobbyStatusResponse {
            lobby: response.lobby.clone(),
            auth: Some(response.auth),
            packet: response.packet,
        });
        self.last_poll_at = Instant::now();
        self.message = if response.lobby.started {
            format!("Joined lobby {} and match is ready", response.lobby.code)
        } else {
            format!(
                "Joined lobby {} as player {}",
                response.lobby.code, self.player_name
            )
        };
        self.camera.follow_anchor = true;
        if let Some(packet) = self
            .status
            .as_ref()
            .and_then(|status| status.packet.as_ref())
            .cloned()
        {
            self.recenter_camera_with_packet(&packet);
        }
    }

    fn pan_camera(&mut self, dx: i32, dy: i32) {
        self.camera.follow_anchor = false;
        self.camera.origin_x += dx;
        self.camera.origin_y += dy;
        if let Some(packet) = self
            .status
            .as_ref()
            .and_then(|status| status.packet.as_ref())
            .cloned()
        {
            self.clamp_camera(&packet);
        }
    }

    fn recenter_camera(&mut self) {
        let packet = self
            .status
            .as_ref()
            .and_then(|status| status.packet.as_ref())
            .cloned();
        if let Some(packet) = packet {
            self.recenter_camera_with_packet(&packet);
        }
    }

    fn recenter_camera_with_packet(&mut self, packet: &PlayerPacket) {
        let anchor = packet_anchor(packet).unwrap_or(Position {
            x: i32::from(packet.map.width / 2),
            y: i32::from(packet.map.height / 2),
        });
        self.camera.origin_x = anchor.x - i32::from(self.camera.width) / 2;
        self.camera.origin_y = anchor.y - i32::from(self.camera.height) / 2;
        self.clamp_camera(packet);
    }

    fn clamp_camera(&mut self, packet: &PlayerPacket) {
        let max_origin_x = (i32::from(packet.map.width) - i32::from(self.camera.width)).max(0);
        let max_origin_y = (i32::from(packet.map.height) - i32::from(self.camera.height)).max(0);
        self.camera.origin_x = self.camera.origin_x.clamp(0, max_origin_x);
        self.camera.origin_y = self.camera.origin_y.clamp(0, max_origin_y);
    }

    fn fogged_tile_cell(&self, packet: &PlayerPacket, position: Position) -> StyledCell {
        let Some(index) = tile_index(packet, position) else {
            return StyledCell {
                ch: ' ',
                fg: Color::Reset,
                bg: Color::Reset,
            };
        };

        match packet.map.tiles[index] {
            FoggedTile::Hidden => StyledCell {
                ch: ' ',
                fg: Color::Reset,
                bg: Color::Black,
            },
            FoggedTile::Explored(tile) => tile_cell(tile, false),
            FoggedTile::Visible(tile) => tile_cell(tile, true),
        }
    }
}

fn packet_anchor(packet: &PlayerPacket) -> Option<Position> {
    packet
        .entities
        .iter()
        .find(|entity| {
            entity.owner == packet.player && entity.structure == Some(StructureKind::Core)
        })
        .or_else(|| {
            packet
                .entities
                .iter()
                .find(|entity| entity.owner == packet.player)
        })
        .map(|entity| entity.position)
}

fn tile_index(packet: &PlayerPacket, position: Position) -> Option<usize> {
    if position.x < 0
        || position.y < 0
        || position.x >= i32::from(packet.map.width)
        || position.y >= i32::from(packet.map.height)
    {
        return None;
    }

    Some(position.y as usize * usize::from(packet.map.width) + position.x as usize)
}

fn tile_at(packet: &PlayerPacket, position: Position) -> Option<FoggedTile> {
    tile_index(packet, position).map(|index| packet.map.tiles[index])
}

fn adjacent_positions(position: Position) -> [Position; 4] {
    [
        Position {
            x: position.x,
            y: position.y - 1,
        },
        Position {
            x: position.x + 1,
            y: position.y,
        },
        Position {
            x: position.x,
            y: position.y + 1,
        },
        Position {
            x: position.x - 1,
            y: position.y,
        },
    ]
}

fn tile_cell(tile: TileKind, visible: bool) -> StyledCell {
    match tile {
        TileKind::Floor => StyledCell {
            ch: '.',
            fg: if visible {
                Color::DarkGray
            } else {
                Color::Rgb(55, 55, 55)
            },
            bg: Color::Reset,
        },
        TileKind::Stone => StyledCell {
            ch: '#',
            fg: if visible {
                Color::Gray
            } else {
                Color::DarkGray
            },
            bg: Color::Reset,
        },
        TileKind::Bedrock => StyledCell {
            ch: '%',
            fg: if visible { Color::White } else { Color::Gray },
            bg: Color::Reset,
        },
    }
}

fn entity_cell(
    local_player: protocol::PlayerId,
    entity: &EntityView,
    selected: bool,
) -> StyledCell {
    match (entity.structure, entity.unit, entity.owner == local_player) {
        (Some(StructureKind::Core), _, true) => StyledCell {
            ch: 'O',
            fg: Color::LightBlue,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (Some(StructureKind::Core), _, false) => StyledCell {
            ch: 'O',
            fg: Color::Red,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (Some(StructureKind::Barracks), _, true) => StyledCell {
            ch: 'B',
            fg: Color::LightCyan,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (Some(StructureKind::Barracks), _, false) => StyledCell {
            ch: 'B',
            fg: Color::LightRed,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (Some(StructureKind::SupplyDepot), _, true) => StyledCell {
            ch: 'D',
            fg: Color::LightGreen,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (Some(StructureKind::SupplyDepot), _, false) => StyledCell {
            ch: 'D',
            fg: Color::LightRed,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (_, Some(UnitKind::Worker), true) => StyledCell {
            ch: '@',
            fg: Color::Yellow,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (_, Some(UnitKind::Worker), false) => StyledCell {
            ch: '@',
            fg: Color::LightRed,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (_, Some(UnitKind::Militia), true) => StyledCell {
            ch: 'M',
            fg: Color::LightYellow,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (_, Some(UnitKind::Militia), false) => StyledCell {
            ch: 'M',
            fg: Color::Red,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (_, Some(UnitKind::Archer), true) => StyledCell {
            ch: 'A',
            fg: Color::LightGreen,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        (_, Some(UnitKind::Archer), false) => StyledCell {
            ch: 'A',
            fg: Color::LightRed,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
        _ => StyledCell {
            ch: '?',
            fg: Color::White,
            bg: if selected {
                Color::DarkGray
            } else {
                Color::Reset
            },
        },
    }
}

fn overlay_entity(
    map_rows: &mut [Vec<StyledCell>],
    camera: RemoteCamera,
    local_player: protocol::PlayerId,
    entity: &EntityView,
    selected: bool,
) {
    let footprint = entity.footprint.unwrap_or(Footprint {
        width: 1,
        height: 1,
    });
    let cell = entity_cell(local_player, entity, selected);

    for y in entity.position.y..entity.position.y + i32::from(footprint.height) {
        for x in entity.position.x..entity.position.x + i32::from(footprint.width) {
            let screen_x = x - camera.origin_x;
            let screen_y = y - camera.origin_y;
            if screen_x < 0
                || screen_y < 0
                || screen_x >= i32::from(camera.width)
                || screen_y >= i32::from(camera.height)
            {
                continue;
            }
            map_rows[screen_y as usize][screen_x as usize] = cell;
        }
    }
}

fn overlay_build_preview(
    map_rows: &mut [Vec<StyledCell>],
    camera: RemoteCamera,
    preview: BuildPreview,
) {
    let cell = StyledCell {
        ch: match preview.structure {
            StructureKind::Core => 'O',
            StructureKind::Barracks => 'B',
            StructureKind::SupplyDepot => 'D',
        },
        fg: Color::Yellow,
        bg: Color::DarkGray,
    };

    for y in preview.origin.y..preview.origin.y + i32::from(preview.structure.height()) {
        for x in preview.origin.x..preview.origin.x + i32::from(preview.structure.width()) {
            let screen_x = x - camera.origin_x;
            let screen_y = y - camera.origin_y;
            if screen_x < 0
                || screen_y < 0
                || screen_x >= i32::from(camera.width)
                || screen_y >= i32::from(camera.height)
            {
                continue;
            }
            map_rows[screen_y as usize][screen_x as usize] = cell;
        }
    }
}

fn placeholder_snapshot(
    title: &str,
    panel_title: &str,
    panel_lines: Vec<String>,
    chat_lines: Vec<String>,
) -> GameplaySnapshot {
    GameplaySnapshot {
        title: title.to_string(),
        map_rows: vec![vec![StyledCell {
            ch: ' ',
            fg: Color::Reset,
            bg: Color::Reset,
        }]],
        panel_title: panel_title.to_string(),
        panel_lines,
        chat_lines,
    }
}
