use super::*;
use std::collections::BTreeSet;

const FRAME: f32 = 1.0 / 60.0;

fn seats(count: usize) -> Vec<usize> {
    (0..count).collect()
}

/// A match past its countdown with no snacks laid where a test puts dogs.
fn running(count: usize) -> Party {
    let mut party = Party::new(&seats(count), ChaosMode::Normal, 0);
    party.seconds = READY_SECONDS;
    party.snacks = vec![PartySnack { cell: IVec2::new(0, 0), snack: Snack::Pretzel }, PartySnack { cell: IVec2::new(1, 0), snack: Snack::Pretzel }];
    party
}

fn place(party: &mut Party, dog: usize, head: (i32, i32), direction: Direction, length: usize) {
    party.dogs[dog].cells = starting_body(IVec2::new(head.0, head.1), direction, length).into();
    party.dogs[dog].direction = direction;
}

/// One tick, whatever the clock says.
fn tick(party: &mut Party) -> Vec<PartyEvent> {
    party.until_step = 0.0;
    party.step(FRAME, &[])
}

fn out(events: &[PartyEvent]) -> Vec<usize> {
    events.iter().filter_map(|event| if let PartyEvent::Out { dog, .. } = event { Some(*dog) } else { None }).collect()
}

#[test]
fn every_party_size_starts_apart_with_room_ahead_and_nobody_facing_anybody() {
    for count in 2..=MAX_PARTY_SEATS {
        for match_number in 0..3 * MAX_PARTY_SEATS as u32 {
            let party = Party::new(&seats(count), ChaosMode::Normal, match_number);
            let cells: BTreeSet<(i32, i32)> = party.dogs.iter().flat_map(|dog| dog.cells.iter().map(|cell| (cell.x, cell.y))).collect();
            assert_eq!(cells.len(), count * START_LENGTH, "no two dogs touch");
            assert!(party.dogs.iter().all(|dog| dog.cells.iter().all(|&cell| BOARD.contains(cell))));
            let rows: BTreeSet<i32> = party.dogs.iter().map(|dog| dog.cells[0].y).collect();
            assert_eq!(rows.len(), count, "each dog has a row of its own");
            assert_eq!(party.snacks.len(), (count / 2).max(2));
        }
    }
}

#[test]
fn starts_come_in_half_turn_pairs_and_go_round_the_seats() {
    for pair in 0..MAX_PARTY_SEATS / 2 {
        let ((left, right), (one, other)) = ((start(2 * pair).0, start(2 * pair + 1).0), (start(2 * pair).1, start(2 * pair + 1).1));
        assert_eq!(left + right, IVec2::new(BOARD.cols - 1, BOARD.rows - 1));
        assert_eq!(one, other.opposite());
    }
    let first_seat: BTreeSet<(i32, i32)> = (0..8)
        .map(|number| Party::new(&seats(8), ChaosMode::Normal, number).dogs[0].cells[0])
        .map(|cell| (cell.x, cell.y))
        .collect();
    assert_eq!(first_seat.len(), 8, "over eight matches a seat starts everywhere");
    for count in 2..=MAX_PARTY_SEATS {
        let used: BTreeSet<usize> = (0..8).flat_map(|number| (0..count).map(move |index| start_slot(index, count, number))).collect();
        assert_eq!(used.len(), MAX_PARTY_SEATS, "{count} dogs see every start");
    }
    for number in 0..8 {
        assert_eq!(start_slot(0, 2, number) / 2, start_slot(1, 2, number) / 2, "two dogs share a pair");
    }
}

#[test]
fn all_dogs_step_together_and_each_turns_on_its_own() {
    let mut party = running(8);
    let before: Vec<IVec2> = party.dogs.iter().map(|dog| dog.cells[0]).collect();
    for (index, dog) in party.dogs.iter_mut().enumerate() {
        dog.buffer(if index % 4 < 2 { Direction::Up } else { Direction::Down });
    }
    let events = tick(&mut party);
    assert_eq!(events.iter().filter(|event| matches!(event, PartyEvent::Turned { .. })).count(), 8);
    for (index, dog) in party.dogs.iter().enumerate() {
        let expected = if index % 4 < 2 { IVec2::Y } else { -IVec2::Y };
        assert_eq!(dog.cells[0] - before[index], expected, "dog {index}");
    }
}

#[test]
fn a_dead_dog_leaves_the_board_and_the_rest_run_on() {
    let mut party = running(3);
    place(&mut party, 0, (31, 10), Direction::Right, 3);
    let events = tick(&mut party);
    assert_eq!(out(&events), [0]);
    assert_eq!(party.winners, None);
    assert!(party.dogs[0].cells.is_empty());

    place(&mut party, 1, (28, 10), Direction::Right, 3);
    let events = tick(&mut party);
    assert!(out(&events).is_empty(), "nothing is left where the dead dog lay");
}

#[test]
fn three_heads_into_one_cell_all_die_and_the_bystander_wins() {
    let mut party = running(4);
    place(&mut party, 0, (9, 10), Direction::Right, 3);
    place(&mut party, 1, (11, 10), Direction::Left, 3);
    place(&mut party, 2, (10, 9), Direction::Up, 3);
    assert_eq!(out(&tick(&mut party)), [0, 1, 2]);
    assert_eq!(party.winners, Some(vec![3]));
}

#[test]
fn the_last_dogs_falling_in_one_tick_share_a_draw() {
    let mut party = running(3);
    party.dogs[2].cells.clear();
    place(&mut party, 0, (31, 10), Direction::Right, 3);
    place(&mut party, 1, (0, 4), Direction::Left, 3);
    assert_eq!(out(&tick(&mut party)), [0, 1]);
    assert_eq!(party.winners, Some(vec![]));
}

#[test]
fn a_bite_kills_whichever_dog_is_which() {
    for (biter, bitten) in [(0, 1), (1, 0)] {
        let mut party = running(3);
        place(&mut party, bitten, (12, 10), Direction::Right, 5);
        place(&mut party, biter, (10, 9), Direction::Up, 3);
        assert_eq!(out(&tick(&mut party)), [biter]);
    }
}

#[test]
fn a_vacated_tail_is_safe_until_the_dogs_grow() {
    for (seconds, dies) in [(READY_SECONDS, false), (READY_SECONDS + PARTY_GROWTH_AFTER_SECONDS, true)] {
        let mut party = running(3);
        party.seconds = seconds;
        party.steps = STEPS_PER_GROWTH - 1;
        place(&mut party, 0, (12, 10), Direction::Right, 3);
        place(&mut party, 1, (10, 9), Direction::Up, 3);
        assert_eq!(out(&tick(&mut party)) == [1], dies, "at {seconds} s");
        assert_eq!(party.dogs[0].cells.len(), if dies { 4 } else { 3 });

        // A dog chasing its own tail in a square of four.
        let mut party = running(3);
        party.seconds = seconds;
        party.steps = STEPS_PER_GROWTH - 1;
        party.dogs[0].cells = [(5, 5), (6, 5), (6, 6), (5, 6)].map(|(x, y)| IVec2::new(x, y)).into();
        party.dogs[0].direction = Direction::Up;
        assert_eq!(out(&tick(&mut party)) == [0], dies, "its own tail at {seconds} s");
    }
}

#[test]
fn two_heads_reaching_one_snack_die_and_it_stays() {
    let mut party = running(3);
    party.snacks[0].cell = IVec2::new(10, 10);
    place(&mut party, 0, (9, 10), Direction::Right, 3);
    place(&mut party, 1, (11, 10), Direction::Left, 3);
    let events = tick(&mut party);
    assert_eq!(out(&events), [0, 1]);
    assert!(party.snacks.iter().any(|snack| snack.cell == IVec2::new(10, 10)));
}

#[test]
fn a_snack_grows_the_dog_that_eats_it_and_another_is_laid() {
    let mut party = running(2);
    let ahead = party.dogs[0].cells[0] + party.dogs[0].direction.delta();
    party.snacks[0].cell = ahead;
    let events = tick(&mut party);
    assert!(events.iter().any(|event| matches!(event, PartyEvent::Ate { dog: 0, .. })));
    assert_eq!(party.dogs[0].length, START_LENGTH + 1);
    assert_eq!(party.snacks.len(), 2);
}

#[test]
fn a_seat_that_empties_goes_out_and_can_hand_over_the_win() {
    let mut party = running(3);
    let events = party.step(FRAME, &[1]);
    assert_eq!(out(&events), [1]);
    assert_eq!(party.winners, None);
    party.step(FRAME, &[1, 2]);
    assert_eq!(party.winners, Some(vec![0]));

    let mut everyone_else_left = running(8);
    everyone_else_left.step(FRAME, &[0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(everyone_else_left.winners, Some(vec![7]));
}

#[test]
fn a_match_nobody_plays_still_ends_in_every_mode_and_size() {
    for chaos in ChaosMode::ALL {
        for count in 2..=MAX_PARTY_SEATS {
            let mut party = Party::new(&seats(count), chaos, count as u32);
            let mut seconds = 0.0;
            while party.winners.is_none() {
                party.step(FRAME, &[]);
                seconds += FRAME;
                assert!(seconds < 240.0, "{count} idle dogs in {chaos:?} never finish");
            }
        }
    }
}

#[test]
fn nobody_runs_during_the_countdown_but_a_turn_is_kept() {
    let mut party = Party::new(&seats(2), ChaosMode::Normal, 0);
    party.dogs[0].buffer(Direction::Up);
    let before = party.dogs[0].cells.clone();
    while party.ready_in().is_some() {
        party.step(FRAME, &[]);
        assert_eq!(party.dogs[0].cells, before);
    }
    party.step(FRAME, &[]);
    assert_eq!(party.dogs[0].direction, Direction::Up);
}
