//! Bratdog — game crate: snake, re-skinned as Frank the bratwurst dachshund.
//!
//! The library owns the whole game (`SnakeGame` + its `Game` impl) so both
//! entry points stay thin: `main.rs` (native window, filesystem saves,
//! optional editor) and `web_entry.rs` (wasm-bindgen start: fetch assets,
//! then the same `run_game`). This split also keeps `editor_integration`
//! behind the `editor` feature in both entry points — `main.rs` for the native
//! window, `web_entry.rs` for the browser's editor bundle.

mod achievements;
mod board;
mod body;
mod constants;
mod drawing;
mod effects;
#[cfg(test)]
mod flow_tests;
mod gameplay;
#[cfg(test)]
mod gameplay_tests;
mod menu;
mod music;
#[cfg(test)]
mod music_tests;
mod party;
mod player_labels;
mod spawning;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod title_screen_tests;
#[cfg(test)]
mod touch_tests;
mod types;
mod wardrobe;

#[cfg(target_arch = "wasm32")]
mod web_entry;

use engine_core::prelude::*;
use constants::*;
use spawning::*;
use types::*;

pub use types::SnakeGame;

/// The shared `GameConfig` for every target. Entry points add their own
/// platform extras on top (native: save paths anchored to the game dir;
/// web: nothing — no save paths means in-memory achievements and default
/// input bindings).
///
/// `asset_base` must be an ANCHORED base: native callers pass an absolute
/// path (`main.rs` derives it from `game_root!()` so the cwd never
/// matters); the web entry passes the deploy URL base. Passing a bare
/// relative path like `"assets"` would silently resolve against the
/// current working directory.
fn load_sheet(assets: &mut AssetManager, spec: &SheetSpec) -> SpriteSheet {
    assets
        .load_sprite_sheet(spec.path)
        .unwrap_or_else(|error| panic!("{} does not load: {error}", spec.path))
}

pub fn game_config(asset_base: &str) -> GameConfig {
    GameConfig::new("Bratdog")
        .with_size(WIN_W as u32, WIN_H as u32)
        .with_clear_color(0.0, 0.0, 0.0, 1.0)
        .with_fps(60)
        .with_pixel_snap(true)
        .with_min_playfield_size()
        .with_startup_splashes(STARTUP_CARDS)
        .with_window_icon(WINDOW_ICON)
        .with_asset_base_path(asset_base)
        .with_touch_controls(
            TouchControls::new(TouchLayout::DpadAction)
                .with_style(TouchStyle::Swipes)
                .with_style_setting(menu::STEERING)
                .with_button(GameAction::Action1, "Start"),
        )
}

/// The config of every build with a file system: the shared one, and where its saves go.
#[cfg(not(target_arch = "wasm32"))]
pub fn native_config(places: &engine_core::native::GamePlaces) -> GameConfig {
    game_config(&places.asset_base())
        .with_achievement_save_path(places.save_path("snake_achievements.json"))
        .with_input_settings_path(places.save_path("input_settings.json"))
        .with_default_studio_settings()
        .with_default_game_settings("bratdog")
        .with_score_save_path(places.save_path("snake_scores.json"))
}

/// Android's way in: its activity loads the library and calls this.
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: engine_core::native::android::AndroidApp) {
    engine_core::native::android::run(app, |places| (SnakeGame::default(), native_config(places)));
}

impl Game for SnakeGame {
    fn board_swipes(&self) -> bool {
        (self.state == GameState::Playing || (self.state == GameState::Party && self.party.is_running()))
            && !self.pause.is_active()
            && !self.wardrobe.as_ref().is_some_and(|wardrobe| wardrobe.is_open())
    }

    fn register_achievements(&self, achievements: &mut AchievementManager, _strings: &Strings) {
        achievements::register_all(achievements);
    }

    fn list_wardrobe(&self) -> engine_core::players_menu::WardrobeListing {
        wardrobe::listing()
    }

    fn init(&mut self, ctx: &mut GameContext) {
        // Resolve against the configured asset base so the same relative
        // path works natively (game dir) and on the web (VFS keys).
        let font_path = std::path::Path::new(ctx.assets.base_path()).join("fonts/font.ttf");
        if let Ok(font) = ctx.ui.load_font_file(&font_path.to_string_lossy()) {
            ctx.ui.set_default_font(font);
        }

        let tex = ctx.assets.create_solid_color(1, 1, [255, 255, 255, 255]).unwrap();
        self.sheets.white = tex.id;
        self.sheets.player_colors = PlayerColor::ALL
            .map(|choice| {
                let color = choice.color();
                let channels = [color.r, color.g, color.b, 1.0].map(|channel| (channel * 255.0).round() as u8);
                (choice, ctx.assets.create_solid_color(1, 1, channels).unwrap().id)
            })
            .to_vec();
        self.title_art = TitleArt::load(ctx.assets, TITLE_ART);

        // Every sheet's path and cell is in `constants.rs`'s sheets block; each PNG and
        // its `.sheet.ron` sidecar is a synced copy under `assets/sprites/`.
        let grill = load_sheet(ctx.assets, &FRANK);
        // The second coat is optional on the web, as every outfit is.
        let second = ctx.assets.load_sprite_sheet(FRANK_PLAYER_TWO.path).unwrap_or_else(|_| grill.clone());
        self.sheets.plain_dogs = [grill.clone(), second].map(wardrobe::DogLook::bare);
        self.sheets.dogs = self.sheets.plain_dogs.clone();
        self.wardrobe = Some(wardrobe::load(ctx, &grill));
        self.sheets.pretzel = load_sheet(ctx.assets, &PRETZEL);
        self.sheets.cheese_bite = load_sheet(ctx.assets, &CHEESE_BITE);
        self.sheets.bacon_bone = load_sheet(ctx.assets, &BACON_BONE);
        self.sheets.kitchen_floor = load_sheet(ctx.assets, &KITCHEN_FLOOR);
        self.sheets.kitchen_wall = load_sheet(ctx.assets, &KITCHEN_WALL);

        // The kitchen and its wall stay up under the menus. The dogs
        // and the snacks spawn fresh on every `start_game()`.
        self.floor = Some(spawn_floor(ctx.world, &self.sheets.kitchen_floor));
        self.wall = Some(spawn_wall(ctx.world, &self.sheets.kitchen_wall));
        self.view = spawn_view(ctx.world);
        self.apply_theme(ctx.world);

        self.music.start(ctx);
        log::info!("bratdog: init complete");
    }

    fn update(&mut self, ctx: &mut GameContext) {
        self.fit_kitchen(ctx);
        self.frame_count = self.frame_count.wrapping_add(1);
        self.music.update(ctx);

        if self.update_players(ctx) {
            if self.pause.is_active() {
                ctx.time_scale = self.pause.time_scale();
            }
            // The last press on the creator starts the match, whose pieces were hidden until now.
            self.update_entity_visibility(ctx);
            self.draw_ui(ctx);
            return;
        }
        match self.state.clone() {
            GameState::TitleScreen { selection } => self.update_title_input(ctx, selection),
            GameState::ModeSelect { selection } => self.update_mode_select_input(ctx, selection),
            GameState::Achievements => self.update_achievements_input(ctx),
            GameState::Party => self.update_party(ctx),
            _ => self.update_gameplay(ctx),
        }

        self.update_entity_visibility(ctx);
        self.draw_ui(ctx);
    }

    fn on_play_stopped(&mut self, ctx: &mut GameContext) {
        self.pause.close();
        self.settings_menu.close();
        if let Some(wardrobe) = &mut self.wardrobe {
            wardrobe.close(ctx);
        }
        self.party.forget_match();
        self.snakes.clear();
        self.foods.clear();
        self.meatballs.clear();
        self.collects.clear();
        self.tick_timer = 0.0;
        self.play_time = 0.0;
        self.state = GameState::TitleScreen { selection: 0 };
    }
}
