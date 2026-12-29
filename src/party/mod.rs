//! The party: two to eight dogs, one to a seat, and the last one running wins.
//!
//! - [`rules`] — the match, with no engine in it
//! - [`view`] — the dogs' maps, the snacks, the badges and the panels
//! - here — who is in the room, what each seat asks for, and what an event sounds like
//!
//! A guest who leaves is out once the seat's grace has passed, and one who arrives during a match
//! waits for the next. No achievement and no score comes out of it.

pub(crate) mod rules;
#[cfg(test)]
mod tests;
mod view;

use engine_core::prelude::*;

use crate::constants::*;
use crate::effects;
use crate::types::*;
use rules::{Party, PartyEvent, BOARD};
use view::{PartyArt, PartyCast};

const PARTY_MIN_PLAYERS: usize = 2;
/// How long a result stays up before a press may start the next match, so a turn meant for the
/// last corner does not skip it.
const RESULT_SECONDS: f32 = 1.0;

/// Who is in the party, from the lobby on, and the match while there is one.
pub(crate) struct PartyMode {
    pub(crate) seats: PartySeats,
    /// Matches begun, which turns who starts where.
    match_number: u32,
    playing: Option<PartyMatch>,
}

struct PartyMatch {
    rules: Party,
    cast: PartyCast,
    /// Each dog's badge, in the rules' order. One that is out keeps its last, whoever sits there now.
    badges: Vec<SeatBadge>,
    /// Who won and what they were called, once the match is over.
    result: Option<PartyResult>,
    seconds_since_result: f32,
}

impl Default for PartyMode {
    fn default() -> Self {
        Self { seats: PartySeats::new(MAX_PARTY_SEATS), match_number: 0, playing: None }
    }
}

impl PartyMode {
    pub(crate) fn is_running(&self) -> bool {
        self.playing.as_ref().is_some_and(|playing| playing.result.is_none())
    }

    /// Drop the match after the editor's Stop, and let the local partner go. The restore has
    /// already taken the match's entities, so there is nothing to despawn.
    pub(crate) fn forget_match(&mut self) {
        self.playing = None;
        self.seats.forget_local_partner();
    }

    pub(crate) fn can_start(&self) -> bool {
        self.seats.count() >= PARTY_MIN_PLAYERS
    }
}

fn player(seat: usize) -> PlayerId {
    PlayerId(seat as u8)
}

/// What a phone that arrives, returns or is known by something new is told: its dog, that it waits,
/// or how the match it missed ended.
fn arrival_cue(identities: &SeatIdentities, guest: PlayerId, playing: &PartyMatch, has_lapsed: bool) -> RoomCue {
    if let Some(result) = &playing.result {
        return result.cue(identities, guest);
    }
    let is_running = !has_lapsed && playing.rules.dogs.iter().any(|dog| dog.seat == guest.index() && dog.is_running());
    identities.room_cue(guest, if is_running { "Bratdog" } else { "You're in the next match" })
}

impl SnakeGame {
    pub(crate) fn start_party(&mut self, ctx: &mut GameContext) {
        self.leave_party_match(ctx.world);
        // The creator may have stood over the lobby while people came and went.
        self.party.seats.update(ctx.input, ctx.players, false);
        if !self.party.can_start() {
            // A room that emptied after the last match fills up again in the lobby.
            self.state = GameState::ModeSelect { selection: 0 };
            return;
        }
        self.seat_players(ctx);
        let seats: Vec<usize> = self.party.seats.present().map(PlayerId::index).collect();
        let rules = Party::new(&seats, self.chaos_mode, self.party.match_number);
        self.party.match_number = self.party.match_number.wrapping_add(1);
        let badges = rules.dogs.iter().map(|dog| ctx.identities.badge(player(dog.seat))).collect();
        let cast = PartyCast::spawn(ctx.world, &self.sheets, &rules);
        self.party.playing = Some(PartyMatch { rules, cast, badges, result: None, seconds_since_result: 0.0 });
        self.play_time = 0.0;
        self.show_party(ctx);
        self.apply_theme(ctx.world);
        self.state = GameState::Party;
        self.party.seats.clear_lapses();
        self.music.restart(ctx);
        for guest in self.party.seats.tell_everyone(ctx.identities) {
            ctx.emit_room_cue(&ctx.identities.room_cue(guest, "Bratdog"));
        }
    }

    /// Draw the match as the rules have it, everyone in what they wear. Nothing with no match on.
    pub(crate) fn show_party(&mut self, ctx: &mut GameContext) {
        let Some(playing) = &mut self.party.playing else { return };
        let identities = PartyResult::shown(&playing.result, ctx.identities);
        for (dog, badge) in playing.rules.dogs.iter().zip(&mut playing.badges) {
            if dog.is_running() && !self.party.seats.has_lapsed(player(dog.seat)) {
                *badge = identities.badge(player(dog.seat));
            }
        }
        let dressed = PartyArt { sheets: &self.sheets, wardrobe: self.wardrobe.as_ref(), identities };
        playing.cast.follow(ctx.world, &dressed, &playing.rules, self.play_time);
    }

    /// Put the party away and let its local partner go. Safe with no match on.
    pub(crate) fn leave_party(&mut self, world: &mut World) {
        self.leave_party_match(world);
        self.party.seats.forget_local_partner();
    }

    fn leave_party_match(&mut self, world: &mut World) {
        if let Some(played) = self.party.playing.take() {
            played.cast.despawn(world);
        }
    }

    pub(crate) fn update_party(&mut self, ctx: &mut GameContext) {
        self.party.seats.update(ctx.input, ctx.players, false);
        let Some(playing) = &self.party.playing else {
            self.reset_to_title(ctx.world);
            return;
        };
        for guest in self.party.seats.to_tell(ctx.identities) {
            ctx.emit_room_cue(&arrival_cue(ctx.identities, guest, playing, self.party.seats.has_lapsed(guest)));
        }
        if playing.result.is_some() {
            self.update_party_result(ctx);
            return;
        }
        if self.pause_holds(ctx, MAX_PARTY_SEATS) {
            self.show_party(ctx);
            return;
        }
        self.play_time += ctx.delta_time;

        let Some(playing) = &mut self.party.playing else { return };
        let seats = &self.party.seats;
        for dog in &mut playing.rules.dogs {
            let seat = player(dog.seat);
            for direction in crate::gameplay::ordered_turns(|action| {
                if !seats.just_activated(seat, action, ctx.input, ctx.players) {
                    return None;
                }
                if seats.is_local(seat) {
                    ctx.players.direction_activation_serial(seat, action, ctx.input)
                } else {
                    ctx.input.remote_players().player(seat)?.first_action_activation_serial(action)
                }
            }) {
                dog.buffer(direction);
            }
        }
        let gone: Vec<usize> = playing.rules.dogs.iter().map(|dog| dog.seat).filter(|&seat| seats.has_lapsed(player(seat))).collect();
        let events = playing.rules.step(ctx.delta_time, &gone);
        self.party.seats.clear_lapses();
        self.show_party(ctx);
        for event in events {
            self.show_party_event(ctx, event);
        }
        let Some(playing) = &mut self.party.playing else { return };
        if let Some(winners) = &playing.rules.winners {
            let result = PartyResult::new(ctx.identities, winners.iter().copied().map(player));
            for cue in result.cues(ctx.identities, &self.party.seats) {
                ctx.emit_room_cue(&cue);
            }
            playing.result = Some(result);
        }
    }

    fn update_party_result(&mut self, ctx: &mut GameContext) {
        let input = MenuInput::read_local(ctx.input);
        // The dogs stand still, but the winner wags on and swallows its last bite.
        self.play_time += ctx.delta_time;
        self.show_party(ctx);
        let Some(playing) = &mut self.party.playing else { return };
        playing.seconds_since_result += ctx.delta_time;
        if playing.seconds_since_result < RESULT_SECONDS {
            return;
        }
        if input.back || ctx.players.just_activated_locally(GameAction::Menu, ctx.input) {
            self.reset_to_title(ctx.world);
        } else if ctx.players.just_activated_locally(GameAction::Action1, ctx.input) {
            self.start_party(ctx);
        }
    }

    /// The burst, the note and the phones' buzz each event has.
    fn show_party_event(&mut self, ctx: &mut GameContext, event: PartyEvent) {
        let theme = ChaosTheme::for_mode(self.chaos_mode);
        let Some(playing) = &self.party.playing else { return };
        let (PartyEvent::Turned { dog } | PartyEvent::Ate { dog, .. } | PartyEvent::Out { dog, .. }) = event;
        let (seat, map) = (playing.rules.dogs[dog].seat, playing.cast.dogs[dog]);
        match event {
            PartyEvent::Turned { .. } => self.music.turn(ctx, map),
            PartyEvent::Ate { snack, .. } => {
                let at = BOARD.cell_to_world(snack.cell);
                let burst = effects::food_burst(&theme, self.sheets.white, snack_art(snack.snack).burst_color);
                ctx.particles.spawn_burst(at, &burst);
                self.music.snack(ctx, seat, map);
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "score"));
            }
            PartyEvent::Out { head, .. } => {
                let at = BOARD.cell_to_world(head);
                let color = playing.badges[dog].color.color();
                let color = Vec4::new(color.r, color.g, color.b, 1.0);
                ctx.particles.spawn_burst(at, &effects::death_burst(&theme, self.sheets.white, color));
                self.music.death(ctx);
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "eliminate"));
            }
        }
    }
}
