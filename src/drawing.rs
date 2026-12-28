use engine_core::prelude::*;
use crate::achievements::DISPLAY_SECTIONS;
use crate::menu::{achievements_panel, mode_hint, mode_select_panel, title_label, TITLE_ITEMS};
use crate::types::*;

impl SnakeGame {
    pub(crate) fn menu_style(&self) -> MenuStyle {
        MenuStyle::from_theme(&ChaosTheme::for_mode(self.chaos_mode))
    }

    pub(crate) fn draw_ui(&self, ctx: &mut GameContext) {
        if let Some(players) = self.wardrobe.as_ref().filter(|players| players.is_open()) {
            players.draw(ctx, crate::wardrobe::preview);
        } else {
            self.draw_current_screen(ctx);
        }
        #[cfg(not(feature = "editor"))]
        {
            use engine_core::players_menu::{route_page_tab, TabUse};
            let controls = match self.state {
                GameState::Playing | GameState::GameOver { .. } => {
                    TabUse::Actions(&[PlayerId::P1, PlayerId::P2])
                }
                GameState::Party => TabUse::Actions(self.party.seats.local_players()),
                GameState::ModeSelect { .. } if self.mode == GameMode::Party => {
                    self.party.seats.lobby_tab_use(ctx.players)
                }
                _ => TabUse::Menu,
            };
            route_page_tab(ctx, &self.settings_menu, &self.pause, controls);
        }
    }

    fn draw_current_screen(&self, ctx: &mut GameContext) {
        match &self.state {
            GameState::TitleScreen { selection } => self.draw_title(ctx, *selection),
            GameState::ModeSelect { selection } => self.draw_mode_select(ctx, *selection),
            GameState::Achievements => self.draw_achievements(ctx),
            GameState::Party => self.draw_party(ctx),
            _ => self.draw_gameplay(ctx),
        }
    }

    fn draw_title(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let layout = title_layout("BRATDOG", ctx.window_size, self.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale());
        draw_title_art(ctx.ui, ctx.window_size, &layout, self.title_art.as_ref());
        let panel = layout.panel;
        let mut y = panel.begin(ctx.ui, &style);
        for (i, &item) in TITLE_ITEMS.iter().enumerate() {
            let label = if item == crate::menu::TitleItem::TwoPlayerVersus {
                ctx.touch.wording(title_label(item), "Versus (2nd on pad or keys)")
            } else {
                title_label(item)
            };
            y = panel.item(ctx.ui, y, label, i as u8 == selection, &style);
        }
        panel.hint(ctx.ui, ctx.touch.wording("W/S or D-Pad navigate - SPACE/ENTER, (A), or click confirm", ""), &style);
        if self.settings_menu.is_open() {
            self.settings_menu.draw_in_context(ctx, &style);
        }
    }

    fn draw_mode_select(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let panel = mode_select_panel("SELECT CHAOS MODE", self.mode_menu_window(ctx), ctx.touch.menu_scale());
        let mut y = panel.begin(ctx.ui, &style);
        for (i, &mode) in ChaosMode::ALL.iter().enumerate() {
            // Each entry glows in its chaos mode's banner color.
            let c = ChaosTheme::for_mode(mode).banner_color;
            y = panel.item_colored(ctx.ui, y, mode.label(), c, i as u8 == selection, &style);
        }
        panel.hint(
            ctx.ui,
            mode_hint(ChaosMode::ALL[selection as usize % ChaosMode::ALL.len()]),
            &style,
        );
        if self.mode == GameMode::Party {
            self.draw_party_lobby(ctx);
        }
    }

    fn draw_achievements(&self, ctx: &mut GameContext) {
        let style = self.menu_style();
        let cx = ctx.window_size.x / 2.0;
        let total = ctx.achievements.total();
        let unlocked = ctx.achievements.unlocked_count();

        // Tall window; the section list draws left-aligned inside it.
        let panel = achievements_panel("ACHIEVEMENTS", ctx.window_size);
        let first_y = panel.begin(ctx.ui, &style);
        let rect = panel.panel_rect();
        ctx.ui.label_centered(
            &format!("{unlocked} / {total} unlocked"),
            Vec2::new(cx, first_y - 8.0),
        );

        let left = rect.x + 28.0;
        let mut y = first_y + 18.0;

        let locked_color = Color::new(0.45, 0.45, 0.5, 1.0);
        let unlocked_color = Color::new(1.0, 0.85, 0.25, 1.0);
        let desc_color = Color::new(0.75, 0.75, 0.8, 1.0);
        let header_color = Color::new(0.6, 0.75, 1.0, 1.0);

        for (section, ids) in DISPLAY_SECTIONS {
            ctx.ui.label_styled(section, Vec2::new(left, y), header_color, 16.0);
            y += 22.0;
            for id in *ids {
                let is_unlocked = ctx.achievements.is_unlocked(id);
                // Registry always has entries for these ids (registered in `register_achievements`).
                let Some(ach) = ctx.achievements.get(id) else { continue };

                let (marker, name_color) = if is_unlocked {
                    ("[X]", unlocked_color)
                } else {
                    ("[ ]", locked_color)
                };

                ctx.ui.label_styled(
                    &format!("{marker} {}", ach.name),
                    Vec2::new(left + 8.0, y),
                    name_color,
                    14.0,
                );
                ctx.ui.label_styled(&ach.description, Vec2::new(left + 52.0, y + 16.0), desc_color, 12.0);
                y += 36.0;
            }
            y += 6.0;
        }

        panel.hint(ctx.ui, ctx.touch.wording("ESC, SPACE, or click to go back", "Tap to go back"), &style);
    }

    fn draw_gameplay(&self, ctx: &mut GameContext) {
        let cx = ctx.window_size.x / 2.0;
        let cy = ctx.window_size.y / 2.0;

        self.draw_hud(ctx);

        let theme = ChaosTheme::for_mode(self.chaos_mode);
        if let Some(banner) = theme.banner_text {
            let color = Color::new(theme.banner_color.x, theme.banner_color.y, theme.banner_color.z, theme.banner_color.w);
            ctx.ui.label_centered_styled(banner, Vec2::new(cx, ctx.window_size.y - 24.0), color, 16.0);
        }

        if let GameState::GameOver { result } = &self.state {
            self.draw_game_over(ctx, cx, cy, result);
        }

        if self.pause.is_active() {
            self.pause.draw_with_settings(ctx, &self.menu_style());
        }
    }

    fn draw_game_over(&self, ctx: &mut GameContext, cx: f32, cy: f32, result: &GameResult) {
        let title: String = match result {
            GameResult::Solo(cause) => match cause {
                DeathCause::Wall => "THE WALL WON".into(),
                DeathCause::SelfBite => "YOU BIT YOUR OWN TAIL".into(),
                DeathCause::Meatball => "ROLLED BY A MEATBALL".into(),
                DeathCause::OtherSnake | DeathCause::HeadOn => "GAME OVER".into(),
            },
            GameResult::Winner { player, .. } => format!("{} WINS", ctx.identities.label(PlayerId(player - 1))),
            GameResult::Draw => "DRAW".into(),
        };
        let detail = match self.mode {
            GameMode::SinglePlayer => {
                let (score, length) = self.snakes.first()
                    .map(|s| (s.score, s.cells.len()))
                    .unwrap_or((0, 0));
                format!("Final score: {score}  -  length {length}")
            }
            GameMode::TwoPlayerVersus | GameMode::Party => {
                let p1 = self.snakes.first().map(|s| s.score).unwrap_or(0);
                let p2 = self.snakes.get(1).map(|s| s.score).unwrap_or(0);
                let [first, second] = [PlayerId::P1, PlayerId::P2].map(|player| ctx.identities.label(player));
                format!("{first} {p1}    -    {second} {p2}")
            }
        };
        let style = self.menu_style();
        let panel = MenuPanel::new(&title, Vec2::new(cx, cy), 360.0, 2).scaled(ctx.touch.menu_scale());
        let mut y = panel.begin(ctx.ui, &style);
        y = panel.line(ctx.ui, y, &detail, &style);
        let players = ctx.players.for_match(self.mode == GameMode::SinglePlayer);
        let fire = |player| players.prompt_label(player, GameAction::Action1);
        let again = match ctx.touch.label(GameAction::Action1) {
                Some(button) => format!("{button} to play again"),
                None => format!("{} or {} to play again", fire(PlayerId::P1), fire(PlayerId::P2)),
            };
        panel.line(ctx.ui, y, &again, &style);
        panel.hint(ctx.ui, ctx.touch.wording("ESC for title screen", "Menu for title screen"), &style);
    }
}
