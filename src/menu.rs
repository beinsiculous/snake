//! Menu screens: navigation and selection. Match lifecycle lives in
//! `gameplay`.

use engine_core::prelude::*;
use crate::types::*;

/// Title-menu rows, in display order via `TITLE_ITEMS`. Both menu halves
/// (input hit-testing and drawing) derive row count, labels, and dispatch
/// from the one list so keyboard and mouse can never desync.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TitleItem {
    OnePlayer,
    TwoPlayerVersus,
    Party,
    Achievements,
    Players,
    Settings,
    Exit,
}

/// The web build drops Achievements: the site's game page shows the board
/// read from the shared localStorage save keys instead.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const TITLE_ITEMS: &[TitleItem] = &[
    TitleItem::OnePlayer,
    TitleItem::TwoPlayerVersus,
    TitleItem::Party,
    TitleItem::Achievements,
    TitleItem::Players,
    TitleItem::Settings,
    TitleItem::Exit,
];
#[cfg(target_arch = "wasm32")]
pub(crate) const TITLE_ITEMS: &[TitleItem] =
    &[TitleItem::OnePlayer, TitleItem::TwoPlayerVersus, TitleItem::Party, TitleItem::Players, TitleItem::Settings, TitleItem::Exit];

pub(crate) fn title_label(item: TitleItem) -> &'static str {
    match item {
        TitleItem::OnePlayer => "1 Player",
        TitleItem::TwoPlayerVersus => "2 Player Versus",
        TitleItem::Party => "Party (2-8 Dogs)",
        TitleItem::Achievements => "Achievements",
        TitleItem::Players => "Profile",
        TitleItem::Settings => "Settings",
        TitleItem::Exit => "Exit",
    }
}

/// Row index of `item` on the current build's title menu (0 if absent).
pub(crate) fn title_index(item: TitleItem) -> u8 {
    TITLE_ITEMS.iter().position(|i| *i == item).unwrap_or(0) as u8
}

/// Panel layouts shared by the input half (mouse hit-testing here) and the
/// drawing half (`drawing.rs`) — the geometry must match or clicks land beside
/// the drawn rows. Titles only affect the label, never the layout. The title
/// screen's own layout is the engine's `title_layout`, shared the same way.
pub(crate) fn mode_select_panel(title: &str, window_size: Vec2, menu_scale: f32) -> MenuPanel {
    MenuPanel::new(title, window_size / 2.0, 400.0, 4).scaled(menu_scale)
}
pub(crate) fn achievements_panel(title: &str, window_size: Vec2) -> MenuPanel {
    MenuPanel::new(title, window_size / 2.0, window_size.x - 120.0, 15)
}

/// One-line description of what each chaos mode means in this game.
pub(crate) fn mode_hint(mode: ChaosMode) -> &'static str {
    match mode {
        ChaosMode::Normal => "The classic kitchen. The counter bites back.",
        ChaosMode::Insane => "Faster trot - and every snack makes it worse.",
        ChaosMode::Ridiculous => "The walls open up - two snacks on the floor.",
        ChaosMode::Insiculous => "Open walls, double snacks, ever-faster trot.",
    }
}

pub(crate) const STEERING: &str = "bratdog_steering";

/// What the shared Settings menu shows for Bratdog, from the title and from the pause menu.
pub(crate) fn settings_descriptor() -> SettingsDescriptor {
    SettingsDescriptor::new().with_player_count(2).with_actions([
        ActionLabel::new(GameAction::MoveUp, "settings.action.move_up", "Trot Up"),
        ActionLabel::new(GameAction::MoveDown, "settings.action.move_down", "Trot Down"),
        ActionLabel::new(GameAction::MoveLeft, "settings.action.move_left", "Trot Left"),
        ActionLabel::new(GameAction::MoveRight, "settings.action.move_right", "Trot Right"),
        ActionLabel::new(GameAction::Action1, "settings.action.play_again", "Play Again"),
    ]).with_custom_setting(CustomSettingSpec::cycle(
        STEERING,
        "settings.steering",
        "Touch Steering",
        vec![
            CustomSettingOption::new("swipes", "settings.steering.swipes", "Swipe"),
            CustomSettingOption::new("dpads", "settings.steering.dpads", "D-pad"),
        ],
        "swipes",
    ))
}

impl SnakeGame {
    pub(crate) fn update_title_input(&mut self, ctx: &mut GameContext, selection: u8) {
        if self.settings_menu.is_open() {
            self.settings_menu.update(ctx);
            return;
        }
        let input = MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS);
        let mouse = title_layout("", ctx.window_size, self.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale())
            .panel
            .mouse_select(ctx.input);
        let selection = mouse.hovered.unwrap_or(selection);
        // An out-of-range stored selection (e.g. the shorter wasm menu)
        // clamps instead of panicking at the dispatch index below.
        let selection = selection.min(TITLE_ITEMS.len() as u8 - 1);
        let mut selection = input.navigate(selection, TITLE_ITEMS.len() as u8);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::TitleScreen { selection };

        if input.confirm || mouse.clicked.is_some() {
            // A Party Room guest steers these menus too, but the host's own preferences
            // answer to the devices on this machine only.
            let local_confirm = MenuInput::read_local_title_confirm(ctx.input) || mouse.clicked.is_some();
            match TITLE_ITEMS[selection as usize] {
                TitleItem::OnePlayer => {
                    self.mode = GameMode::SinglePlayer;
                    self.state = GameState::ModeSelect { selection: 0 };
                }
                TitleItem::TwoPlayerVersus => {
                    self.mode = GameMode::TwoPlayerVersus;
                    self.state = GameState::ModeSelect { selection: 0 };
                }
                TitleItem::Party => {
                    self.mode = GameMode::Party;
                    self.state = GameState::ModeSelect { selection: 0 };
                }
                TitleItem::Achievements => self.state = GameState::Achievements,
                TitleItem::Players if local_confirm => {
                    self.open_players(ctx, engine_core::players_menu::Entry::Title);
                }
                TitleItem::Players => {}
                TitleItem::Settings if local_confirm => {
                    self.settings_menu.open();
                    // From this frame on, so the editor's own shortcuts never act behind it.
                    ctx.request_modal_input_capture();
                }
                TitleItem::Settings => {}
                TitleItem::Exit => ctx.request_exit(),
            }
        }
    }

    pub(crate) fn update_achievements_input(&mut self, ctx: &mut GameContext) {
        let input = MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS);
        // The page is one big non-selectable list: any click on it dismisses,
        // same as confirm/back.
        // Whole-window dismiss: clicks on headers/margins count too, not
        // just the row bands (the page is one big info sheet).
        let click_dismiss = achievements_panel("", ctx.window_size).clicked_inside(ctx.input);
        if input.back || input.confirm || click_dismiss {
            self.state = GameState::TitleScreen {
                selection: title_index(TitleItem::Achievements),
            };
        }
    }

    /// The window the mode menu is laid out in: all of it, or what the party's lobby leaves.
    pub(crate) fn mode_menu_window(&self, ctx: &GameContext) -> Vec2 {
        match self.mode {
            GameMode::Party => window_above_party_lobby(ctx.window_size, ctx.touch.menu_scale()),
            _ => ctx.window_size,
        }
    }

    pub(crate) fn update_mode_select_input(&mut self, ctx: &mut GameContext, selection: u8) {
        let is_lobby = self.mode == GameMode::Party;
        if is_lobby {
            self.party.seats.update(ctx.input, ctx.players, true);
        }
        // A party's room is filling here, so one guest's early press must not start or leave it.
        let input = if is_lobby { MenuInput::read_local(ctx.input) } else { MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS) };
        let mouse = mode_select_panel("", self.mode_menu_window(ctx), ctx.touch.menu_scale()).mouse_select(ctx.input);
        let count = ChaosMode::ALL.len() as u8;
        let selection = mouse.hovered.unwrap_or(selection);
        let mut selection = input.navigate(selection, count);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::ModeSelect { selection };

        if input.back {
            self.party.seats.forget_local_partner();
            self.state = GameState::TitleScreen { selection: 0 };
        } else if is_lobby && !self.party.can_start() {
            // The lobby says what it waits for.
        } else if input.confirm || mouse.clicked.is_some() {
            self.chaos_mode = ChaosMode::ALL[selection as usize];
            // Mirror the runtime selection into the engine context so any
            // code reading ctx.chaos_mode agrees with self.chaos_mode.
            ctx.chaos_mode = self.chaos_mode;
            self.start_when_players_are_ready(ctx);
        }
    }
}
