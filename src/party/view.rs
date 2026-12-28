//! The party on screen: each dog's maps, the snacks, and the badges and panels over them.

use engine_core::prelude::*;
use glam::IVec2;

use super::{player, PartyMatch};
use super::rules::*;
use crate::body::{dress, retile_dog};
use crate::spawning::{grid_map, spawn_dog_map, spawn_snack, spawn_worn_maps};
use crate::types::*;
use crate::wardrobe::{DogLook, WORN_LAYERS};

/// The colored ground under a dog: over the floor and the wall, under every dog.
const GROUND_DEPTH: f32 = -1.0;
/// Each ground has a texture of its own, and one depth to a texture is what keeps their order.
const GROUND_DEPTH_STEP: f32 = 0.05;
const BADGE_TEXT: f32 = 12.0;
/// How far over its head a dog's badge floats, clear of the cell it is about to enter.
const BADGE_LIFT: f32 = 24.0;
const FADED: Color = Color::new(0.5, 0.48, 0.55, 1.0);
const CREAM: Color = Color::new(1.0, 0.96, 0.82, 1.0);
const PANEL: Color = Color::new(0.075, 0.06, 0.12, 0.94);

/// What everyone in the match is drawn with.
pub(super) struct PartyArt<'a> {
    pub(super) sheets: &'a Sheets,
    pub(super) wardrobe: Option<&'a engine_core::players_menu::Wardrobe<DogLook>>,
    pub(super) identities: &'a SeatIdentities,
}

impl PartyArt<'_> {
    /// What the dog wears: its player's outfit, or one of the two coats as they come, turn about.
    fn look(&self, dog: &PartyDog) -> &DogLook {
        let own = self.wardrobe.and_then(|wardrobe| wardrobe.worn_by(player(dog.seat), self.identities));
        own.unwrap_or(&self.sheets.plain_dogs[dog.seat % 2])
    }

    fn ground(&self, dog: &PartyDog) -> u32 {
        self.sheets.player_color(self.identities.color(player(dog.seat)))
    }
}

/// The entities of one match.
pub(super) struct PartyCast {
    /// Each dog's body, in the rules' order.
    pub(super) dogs: Vec<EntityId>,
    /// What each dog wears over it.
    pub(super) worn: Vec<[EntityId; WORN_LAYERS]>,
    pub(super) grounds: Vec<EntityId>,
    snacks: Vec<(PartySnack, EntityId)>,
}

impl PartyCast {
    /// The entities, empty until [`follow`](Self::follow) draws the match on them.
    pub(super) fn spawn(world: &mut World, sheets: &Sheets, rules: &Party) -> Self {
        let laid_out = &sheets.plain_dogs[0].coat;
        let dogs = rules.dogs.iter().map(|dog| spawn_dog_map(world, BOARD, laid_out, art(dog))).collect();
        let worn = rules.dogs.iter().map(|dog| spawn_worn_maps(world, BOARD, laid_out, art(dog))).collect();
        let grounds = rules.dogs.iter().map(|dog| spawn_ground(world, dog.seat)).collect();
        Self { dogs, worn, grounds, snacks: Vec::new() }
    }

    pub(super) fn despawn(self, world: &mut World) {
        let snacks = self.snacks.into_iter().map(|(_, entity)| entity);
        for entity in self.dogs.into_iter().chain(self.worn.into_iter().flatten()).chain(self.grounds).chain(snacks) {
            world.remove_entity(&entity).ok();
        }
    }

    /// Draw every dog and snack where the rules say it is.
    pub(super) fn follow(&mut self, world: &mut World, art: &PartyArt<'_>, rules: &Party, play_time: f32) {
        for (index, dog) in rules.dogs.iter().enumerate() {
            let look = art.look(dog);
            if let Some(map) = world.get_mut::<Tilemap>(self.dogs[index]) {
                map.tileset = look.coat.texture.id;
                retile_dog(BOARD, map, &look.coat, &dog.cells, play_time, None, &dog.gulps);
            }
            dress(world, self.dogs[index], &self.worn[index], look);
            if let Some(map) = world.get_mut::<Tilemap>(self.grounds[index]) {
                map.tileset = art.ground(dog);
                map.tiles.fill(0);
                for &cell in &dog.cells {
                    map.tiles[BOARD.tile_slot(cell)] = 1;
                }
            }
        }
        self.snacks.retain(|(snack, entity)| {
            let stays = rules.snacks.contains(snack);
            if !stays {
                world.remove_entity(entity).ok();
            }
            stays
        });
        for &snack in &rules.snacks {
            if !self.snacks.iter().any(|(drawn, _)| *drawn == snack) {
                self.snacks.push((snack, spawn_snack(world, BOARD, art.sheets.snack(snack.snack), snack.snack, snack.cell)));
            }
        }
    }
}

/// Which of the two dogs a seat's maps are named and laid as.
fn art(dog: &PartyDog) -> Dog {
    if dog.seat.is_multiple_of(2) { Dog::Frank } else { Dog::PlayerTwo }
}

fn spawn_ground(world: &mut World, seat: usize) -> EntityId {
    let mut map = grid_map(BOARD, &SpriteSheet::placeholder(), GROUND_DEPTH + seat as f32 * GROUND_DEPTH_STEP);
    map.tile_uv_size = Vec2::ONE;
    world
        .spawn()
        .with(Name::new(format!("Ground {}", seat + 1)))
        .with(Transform2D::new(BOARD.cell_to_world(IVec2::new(0, BOARD.rows - 1))))
        .with(map)
        .id()
}

impl SnakeGame {
    /// Who is in, how to join, and what the match still waits for.
    pub(crate) fn draw_party_lobby(&self, ctx: &mut GameContext) {
        let binding = |action| ctx.players.prompt_label(PlayerId::P2, action);
        let (left, right) = (binding(GameAction::MoveLeft), binding(GameAction::MoveRight));
        let join = match ctx.touch.is_shown() {
            true => "Friends join from the party room.".to_string(),
            false => format!("Friends join from the party room. Player 2 here: press {left} or {right}."),
        };
        let wait = if self.party.can_start() { "Last dog running wins." } else { "It takes two dogs to start." };
        draw_party_lobby(ctx.ui, ctx.window_size, ctx.touch.menu_scale(), &self.party.seats, ctx.identities, [&join, wait], None);
    }

    pub(crate) fn draw_party(&self, ctx: &mut GameContext) {
        let Some(playing) = &self.party.playing else { return };
        let rules = &playing.rules;
        let view = ctx.game_ui_bounds();
        let camera = ctx.game_ui_camera();
        self.draw_party_hud(ctx, view, camera.zoom, playing);
        for (dog, shown) in rules.dogs.iter().zip(&playing.badges) {
            if let Some(&head) = dog.cells.front() {
                let at = BOARD.cell_to_world(head);
                let badge = camera.world_to_screen(at + Vec2::new(0.0, BADGE_LIFT));
                draw_seat_badge(ctx.ui, badge, shown, BADGE_TEXT * camera.zoom, None);
            }
        }
        if let (Some(winners), Some(result)) = (&rules.winners, &playing.result) {
            self.draw_party_result(ctx, winners, result);
        } else if let Some(seconds) = rules.ready_in() {
            let row = Rect::new(view.center().x - 190.0, view.bottom() - 41.0, 380.0, 34.0);
            ctx.ui.rect_rounded(row, PANEL, 8.0);
            let line = format!("Find your dog! Off in {}", seconds.ceil());
            ctx.ui.label_in_bounds_styled(&line, row, TextAlign::Center, CREAM, 18.0, 0.0);
        }
        if self.pause.is_active() {
            self.pause.draw_with_settings(ctx, &self.menu_style());
        }
    }

    /// Everyone's badge and length along the top, struck out for a dog that is out. The row shrinks
    /// with the kitchen, so it never covers the first cells.
    fn draw_party_hud(&self, ctx: &mut GameContext, view: Rect, zoom: f32, playing: &PartyMatch) {
        let dogs = &playing.rules.dogs;
        let step = view.width / dogs.len().max(4) as f32;
        for (index, (dog, shown)) in dogs.iter().zip(&playing.badges).enumerate() {
            let center = Vec2::new(view.x + step * (index as f32 + 0.5), view.y + 22.0 * zoom);
            let running = dog.is_running();
            let badge = draw_seat_badge(ctx.ui, center - Vec2::new(18.0 * zoom, 0.0), shown, 16.0 * zoom, None);
            let beside = Rect::new(badge.x + badge.width + 6.0 * zoom, badge.y, 44.0 * zoom, badge.height);
            let ink = if running { CREAM } else { FADED };
            ctx.ui.label_in_bounds_styled(&dog.length.to_string(), beside, TextAlign::Left, ink, 16.0 * zoom, 0.0);
            if !running {
                ctx.ui.rect(badge, Color::new(0.0, 0.0, 0.0, 0.6));
                ctx.ui.line(Vec2::new(badge.x - 3.0, center.y), Vec2::new(beside.x + 26.0 * zoom, center.y), CREAM, 2.0);
            }
        }
    }

    fn draw_party_result(&self, ctx: &mut GameContext, winners: &[usize], result: &PartyResult) {
        let title = match winners {
            &[seat] => format!("{} WINS", result.label(player(seat))),
            _ => "DRAW".to_string(),
        };
        let again = match ctx.touch.label(GameAction::Action1) {
            Some(button) => format!("{button} to play again"),
            None => format!("{} to play again", ctx.players.prompt_label(PlayerId::P1, GameAction::Action1)),
        };
        let style = self.menu_style();
        let panel = MenuPanel::new(&title, ctx.game_ui_bounds().center(), 360.0, 1).scaled(ctx.touch.menu_scale());
        let y = panel.begin(ctx.ui, &style);
        panel.line(ctx.ui, y, &again, &style);
        panel.hint(ctx.ui, ctx.touch.wording("ESC for title screen", "Menu for title screen"), &style);
    }
}
