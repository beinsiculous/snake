# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository. (`AGENTS.md` is a symlink to this file.)

## Commands

```bash
cargo run                     # play the game
cargo run --features editor   # run the game inside the engine's scene editor
cargo build                   # compile check
cargo test                    # run the headless suite
cargo test <test_name>        # run a single test
```

The game depends on the `insiculous_2d` engine by relative path (`../../insiculous_2d`); both checkouts must sit side by side or nothing builds. Engine crates used: `engine_core` (always) and `editor_integration` (only behind the `editor` feature). The `deion_assets` symlink at the repo root (`-> ../deion_assets`) makes the same assumption.

## Local players

Each dog wears up to three pieces over its coat: a costume on the body, a collar
and something on the head. Every piece is its own sheet with the coat's grid and
clips, so a new one is a sheet per coat, a line in `GEAR` and its slot. On the
floor each is a `Tilemap` just over the dog's own, and `body::dress` copies the
dog's tiles into it. A change of clothes preserves the cells, buffered turns and
next tick. The preview and HUD use the same head, corner and tail clips as the board. Check
the joins as a dog turns and the still tail when the head is hurt.
`player_labels.rs` keeps each player's letters beside the heads and off the snacks.

The engine's creator (`players_menu::Wardrobe`, `with_codes`) asks for letters, a color, a look
and gear before a profile's first match: `start_when_players_are_ready` stands between the menu and
the match, and `update.begin` starts it once everybody is ready. Pause changes the looks of local
players in the current mode, and a new code waits for the next match (`begin_match`). The engine
filters out remote seats. Run the wardrobe update before handling game input and keep the pause
clock stopped while editing. Call a player by `ctx.identities.label` and `.color`, never by a seat
number. `Wardrobe::label` is the longer name beside it, hidden while a Party Room shares the
screen. The editor uses a temporary roster. On the site players live on the site's profile, and
those saved before that in `beinsiculous.games.bratdog.players` are only read. A native build keeps
`bratdog.players.json`. `list_wardrobe` lists the same looks for the site's player page. Scores and
achievements stay in the existing device slots.

## Architecture

This is a single-crate game (`insiculous_snake`), shipped as **Bratdog** — snake re-skinned into the Deion world: Frank the bratwurst dachshund in a kitchen, built on the in-house `insiculous_2d` ECS engine. `SnakeGame` (in `src/types.rs`) implements the engine's `Game` trait in `src/main.rs` — `init()` loads the sheets and spawns the kitchen floor, its wall and the camera on them; achievements register in `register_achievements()`, which the engine calls before the window opens; `cargo run -- --achievements-manifest <path>` exports the list; `update()` runs once per frame. With `--features editor` the identical game runs inside the engine's scene editor via `editor_integration::run_game_with_editor`, and at `/playground/bratdog/` in the browser (the same feature, built by the engine's `build_wasm.sh --kind editor` and served from the site); no game code changes between the modes.

**State machine drives everything.** `GameState` (types.rs) is matched at the top of `update()` in main.rs: `TitleScreen` / `ModeSelect` / `Achievements` dispatch to handlers in `menu.rs`; everything else (`Playing`, `GameOver`) falls through to `update_gameplay()` in `gameplay/mod.rs`. Flow is Title (1 Player / 2 Player Versus / Achievements / Exit) → ModeSelect (which is the **chaos-mode** select — the player-count choice already happened on the title) → Playing ↔ GameOver. Match lifecycle (`start_game`, `reset_to_title`) lives in `gameplay/mod.rs`, and the song in `src/music.rs` (§ Music); every frame ends with `update_entity_visibility()` (gameplay sprites are hidden on menu screens) and `draw_ui()` (drawing.rs).

**Pure rules / entity wiring split.** All grid rules are plain-data functions in `src/gameplay/rules.rs` — `next_direction`, `step_snake`, `resolve_versus_step`, `versus_result`, `place_food`, `tick_interval`, `food_count`, `walls_wrap`, `versus_spawn`, `starting_body`, and the drawing rules `piece_for` (which of Frank's pieces a body cell shows, wrap seams included), `step_direction` and `snack_for`. No entities, no `GameContext`, fully headless-testable. The `SnakeGame` methods in `gameplay/mod.rs` turn their outcomes into entities, particles, and achievements. Keep new rules on the pure side of this line.

**Tick-based movement, not per-frame.** `tick_timer` counts down by `ctx.delta_time`; a `while tick_timer <= 0.0` loop calls `advance()` once per elapsed tick, so a slow frame can run multiple grid steps. The interval comes from `tick_interval(chaos_mode, total_foods_eaten())` — total across *both* snakes in versus, so either player's eating speeds the shared clock in Insane-family modes.

**The body is data; the map follows.** `SnakeState.cells` (a `VecDeque<IVec2>`, head at the front) is the source of truth. Movement = `push_front` new head + `pop_back` tail; eating skips the pop. Each dog owns one engine `Tilemap` (`SnakeState.map`), and **`body::retile_dog` is its only writer**: once per frame, after all of the frame's ticks, it rewrites the whole map from the cells, the play clock and the dog's death time — every cell's piece from `piece_for`, the head and tail wagging at the sheet's rate, a dead dog's head playing `hurt_<facing>` and holding its last frame while its tail stops. Two writers would race for the head tile (a tick redraw strobing it to frame 0). `spawning::map_row` is the one conversion between the game's rows (0 at the bottom) and a map's (0 at the top). All collision is grid-cell math — there is no physics anywhere in this game.

**A bite goes down the dog that ate it.** `Gulp` (types.rs) holds how far down the body the cell a snack was eaten on is by now, and the play time of the step that ate it (`step_time`, not the frame's: a slow frame runs several steps). `carry_gulps` moves it one on with every step and drops it once that cell is the tail. `retile_dog` shows the sheet's `gulp_*` clip on that cell and then on each piece behind it, `GULP_SECONDS_PER_PIECE` (five frames) after the one before, so two pieces carry the lump over their join. So the lump rolls back over the floor; one kept at a fixed distance from the head would hop forward on every tick. `gulp_clip` (rules.rs) says which clip and whether it plays backwards; a head and a tail have none. Time stops for it when the dog dies. A party dog carries its own (`PartyDog::gulps`), and the winner swallows its last bite on the result screen.

**Input buffering (the classic-feel subtlety).** Turns are queued per snake (`input_queue`, capped at `INPUT_QUEUE_CAP = 2`, no consecutive duplicates), one applied per tick. `next_direction` discards turns equal or opposite to the *current* heading and validates at apply time, so two buffered turns can never combine into a 180 reversal. In single player one snake listens to both players' controls (`PlayerId::P1` **and** `P2` — WASD, arrows, and either gamepad all steer); in versus each snake gets its own player slot. Gameplay reads only `ctx.players` `GameAction`s (Move*, Action1, Menu) — never raw key codes (F1 debug toggle excepted). Bindings persist to `saves/input_settings.json`.

**Versus resolution is simultaneous.** `resolve_versus_step` computes both snakes' steps from the *pre-step* board, so resolution is order-independent: both heads on the same cell = mutual `HeadOn`; adjacent heads swapping through each other both die (`OtherSnake` — each old head cell is still the other's body); a snake's vacating tail cell is safe to enter unless that snake is eating. Only survivors advance. First death ends the round (`versus_result`): lone survivor wins, simultaneous deaths draw. Dead snakes' bodies stay on screen behind the game-over panel. Achievements are single-player only — versus rounds never unlock.

**Food placement is deterministic.** `place_food(occupied, seed)` hashes the seed to a cell and linear-probes to the first free one; seeds come from `frame_count` (+ a salt per pellet). `place_food` returns `None` only on a full board (`spawn_missing_food` treats that as "player has won Snake" and stops). Food respawn during a versus eat happens *after* both snakes advance, so a fresh pellet avoids both final positions. The pellet's snack — pretzel, cheese bite or bacon bone, all worth the same — is `snack_for(seed)`, read from a salted hash's high bits: the same hash modulo 3 would stripe the snacks by column, since 24 is a multiple of 3.

**Chaos modes** (engine `ChaosMode`, meaning defined here — see `mode_hint` in menu.rs): **Insane** = faster base tick that shrinks by `INSANE_TICK_STEP` per food eaten down to `INSANE_TICK_MIN`; **Ridiculous** = wrap-around walls (edges teleport; the ring draws its open sides — portals, not hazards) + two pellets on the board; **Insiculous** = both (`is_insane()`/`is_ridiculous()` both fire). `ChaosTheme::for_mode` supplies the accent layer — the menus, the banner, the particle counts; nothing drawn is tinted by it. `apply_theme` writes the ring for the mode at `init`, `start_game` and `reset_to_title`. The runtime selection is mirrored into `ctx.chaos_mode` (read-write, engine persists it).

**Pause** follows the engine's universal pattern (`PauseMenu` gate at the top of `update_gameplay`, pausable in `Playing` only): Resume skips the rest of the frame so the keypress can't leak; the play clock stops, so the wag freezes. The clock keeps running through game over, so a dead dog's hurt plays out behind the panel.

**Visuals:** everything is synced Deion art at one art pixel per window pixel, pixel-snapped (`.with_pixel_snap(true)`): the kitchen floor and its wall are `Tilemap`s spawned in `init` that stay up under the menus; each dog is a `Tilemap`; each pellet is a sprite bobbing through its `idle`, and eating one spawns a detached `collect` one-shot kept in `collects` (entity and cell) so a restart or a quit ends it and no fresh pellet lands on it while it plays. **One draw depth per sheet** (`constants.rs`), nested floor, wall, the two dogs, the three snacks — the snacks over the dogs, or the head that just ate one would hide its collect. Particle presets live in `effects.rs`, coloured by the caller (the snack's, the dog's; the white 1×1 in `Sheets.white` is their texture). Each player chooses a coat and collar. Menus use `MenuPanel`/`MenuStyle` chrome.

**Editor naming:** every spawned entity gets a `Name` component ("Frank", "Frank (player 2)", "Snack", "Kitchen Floor", "Kitchen Wall") so the editor hierarchy reads well — keep this for new entities.

**All tuning lives in `src/constants.rs`** (grid dims, tick times, the sheets and their depths, colours, achievement thresholds) and all entity creation in `src/spawning.rs`. Values tuned live in the editor inspector must be copied back into constants.rs to persist.

**Paths:** `native_config` (lib.rs) takes the assets and saves directories from the engine's `GamePlaces`, so `cargo run` works from any cwd and a phone keeps the two apart. `android_main` beside it is the Android app's way in and `mobile.env` names the app; `insiculous_2d/docs/MOBILE.md` builds both apps. Achievements persist to `saves/snake_achievements.json`; the 9 definitions, grouped `DISPLAY_SECTIONS`, and unlock logic live in `achievements.rs` (length milestones + per-mode feasts unlock live from `eat_food`; Ouroboros on a self-bite death; Quick Snack on fast back-to-back eats). The ids keep the game's original names because the saves persist them; the titles and descriptions are Bratdog's. The high-score keys (`solo`, `versus`) are unchanged too, so a returning player's list mixes scores from the old 26×16 board with the 24×15 one — accepted, and a local list only.

**Not localized** (unlike Pong/Frogger): all strings are hardcoded English; there is no `assets/locales/`. The assets are `assets/fonts/font.ttf` and the synced sprites under `assets/sprites/`.

**Tests**: `src/gameplay_tests.rs` (direction/buffering, step/grow/death, food placement, chaos rules, versus resolution, the pieces and the wrap seams, the snacks) plus inline `mod tests` in `spawning.rs` (the layout, the ring), `achievements.rs` and `constants.rs` (the startup cards), and `src/flow_tests.rs` (the match through the engine's `GameHarness` over the synced art: every clip the game types is in its sidecar, the maps, the wag on tick frames, the hurt after a right-angle turn into a wall, a versus head-on, the ring per mode, the collect, quitting after a death, the HUD and banner clear of the ring, the depth ladder, fair versus spawns, pellets off playing collects, played-out collects forgotten, a held-back pellet returning; `flow_tests/gulp.rs` follows a bite from the snack to the tail, and holds the clips' direction to the art's pixels), `src/title_screen_tests.rs` (the title art and its menu) and `src/music_tests.rs` (the song through the harness's virtual clock: the sidecar, the committed meter, the moments and their sources, the dogs' lifecycle, the order within a tick, the pause jam, the match start's identity rule, the missing bank). Everything is headless; new rules go into `rules.rs` precisely so they can be tested there.

## Coordinate and scale conventions

- World origin is screen center; window is 800×600 (`WIN_W`/`WIN_H`).
- The playfield is a 24×15 logical grid (`GRID_COLS`×`GRID_ROWS`) of 32-px cells (`CELL_PX`, Frank's pitch), ringed by a 16 px wall to an 800×512 arena centred in the window (`PLAYFIELD_OFFSET_Y` 0), leaving a 44 px band above for the HUD and below for the chaos banner. **Column 0 is the left edge, row 0 the bottom** — `Direction::Up` is +y in both grid and world space. `cell_to_world` (spawning.rs) is the one grid→world mapping.
- The renderer multiplies `Transform2D.scale` by `RENDER_UNIT = 80.0` to get pixel size — a sheet's sprite scale is `SheetSpec::scale()` (its cell over `RENDER_UNIT`). A `Tilemap` places tiles in pixels from its anchor, the centre of its top-left tile.
- **This game uses no physics at all** — no `RigidBody`, no `Collider`, no `PhysicsSystem`. The wall is a purely visual map; the wall *rule* is the bounds check in `step_snake`. So the engine footgun "colliders are absolute pixels and ignore `Transform2D.scale`" cannot bite here — but it will the moment anyone adds a collider, since every sprite in this game is sized via `scale`. F1 toggles the collider debug overlay anyway (convention parity with the other games; it draws nothing here).

## The Deion Re-skin: Bratdog

Shipped by the art revamp's batch 9 (`coordination/art-revamp/plan.md` at the working-set root; Jesse's rulings R8–R11, the decisions D48–D57):

- **Frank** is a bratwurst dachshund drawn top-down from a modular sheet with four heads, four tails, two straights, four corners, four hurt clips and six gulps, baked from a 3D model (`deion_assets/scripts/sculpt_frank.py`; the `ai_frank_*_3d` sheets). The title art is placed from the same model. Both players may wear either coat and accessory.
- **The pellets** are three snacks — pretzel, cheese bite, bacon bone — chosen at random, worth the same.
- **The arena** is a kitchen floor ringed by the counter's edge; the ring's sides are drawn open in the wrap modes.
- The in-game and window title is **BRATDOG**; the site names it **Bratdog** at `/games/bratdog/`, the former `/games/snake/` redirecting there, and its web save keys are `beinsiculous.games.bratdog.*`, with the former `beinsiculous.games.snake.*` keys read at boot. The title screen draws Bratdog's title art (`ai_bratdog_title_480x288`) above its menu, laid out by the engine's `title_layout`; the panel keeps the BRATDOG text.
- Style SSOT: `deion_assets/DEION_STYLE.md` via the `deion_assets -> ../../deion_assets` symlink. Runtime art arrives ONLY via the sync (`python3 deion_assets/scripts/sync_sprites.py .`, pinned in `assets/sprites/sync.list`) — never symlink or hand-copy art in. AI art is quarantined (`ai_` prefix) under the release policy in §6 of `deion_assets/DEION_STYLE.md`. `deion_assets/scripts/check_no_ai_assets.sh` must pass on any paid release's asset tree. Sheet clip names are the stable API.

Still open: **Frank's final name** (a working name, Jesse's to settle), and **the angry meatball** — the roaming hazard, a shared cross-game character. Its pure headless patrol, safe-lane spawn, and simultaneous collision rules (`src/gameplay/meatball.rs`, `DeathCause::Meatball`) are landed and wired through solo, versus, and party tick resolution with `ACTIVE_MEATBALL_COUNT = 0` so live matches stay clear until the top-down 32×32 sprite sheet lands and is wired in.

## The party (2-8 dogs)

`src/party/` is a mode of its own: `rules.rs` is the whole match with no engine in it, `view.rs` the picture, `mod.rs` the room, the input and the cues. The grid is a `Board` value (`src/board.rs`): `Board::CLASSIC` for one and two dogs, `Board::PARTY` finer in the same rectangle. The classic helpers without a board argument (`cell_to_world`, `place_food`, `resolve_versus_step`) are wrappers over the classic one.

- **One rule resolves every tick**: `resolve_step` takes any number of dogs from the board as it stood, and `resolve_versus_step` is its two-dog case. No dog is moved before another is judged.
- **Growth is known before the collisions**: on a step where every dog grows, a tail does not move away and is solid.
- **Who holds a seat comes from the engine's `PartySeats`**, never from who is pressing something. A leaver goes out after the grace; an arrival waits for the next match.
- **Everyone runs in their own outfit, letters and color.** They come from `ctx.identities`; a guest who has chosen nothing runs in one of the two `Sheets::plain_dogs`. A dog that is out keeps the badge it had, and the result keeps the winner's letters after they leave (`PartyResult`). Badges go through `ctx.game_ui_camera()`, because a small window draws the kitchen smaller.
- Dogs are told apart by the colored ground under them and a numbered badge, because there is art for two.
- **Only the host's machine moves the lobby and the result screen.** The classic modes and the title hear the first two seats (`CLASSIC_SEATS`). No achievement or score comes from a party.

## Music (Snack Attack, 2026-11)

Bratdog plays the original *Snack Attack*: 32 bars of A-minor chip-funk, 132 BPM,
4/4 at 480 PPQ. A springy high/low answering hook, skipping bass, clipped offbeat
chords and synthesized drums develop through A/B/break/reprise with fills and
accents. Pitched backing and every asynchronous cue share A/C/E/G. The last actual
backing note-off and loaded end_tick are exactly 61440 (~58.182 seconds).

- The score remains `assets/ai/music/ai_bratdog.mid`; SongDocument owns the sidecar
  and fingerprint. `music-source/` contains the editable MIDI Evil project, original
  patches, deterministic compose/build recipes and real-engine auditions. Never
  hand-edit the sidecar. Build and remap commands are in its README.
- The backing plays independently from init, through menus, pause and game over.
  Background tracks have distinct names from cue selectors. Five existing actions
  retain the same parts, Loop/Off modes and source lifetimes:

  | action | moment | part | sound (legacy map identifier) | source |
  | --- | --- | --- | --- | --- |
  | snack | Frank eats | romp / melody | bright square bite (accordion, 21) | dog's map |
  | snack_two | second dog eats | romp / melody | glassy triangle bite (clarinet, 71) | dog's map |
  | turn | applied heading changes | paws | quiet rounded click (woodblock, 115) | dog's map |
  | death | dog dies | dirge | low two-note chord (trombone, 57) | game |
  | menu | pause navigation | jam | playful square answer (accordion, 21) | menu |

- The retained declared `tuba` slot (58) is a new original filtered square bass.
  No gameplay action binds it; the backing uses its preset. All five declared slots
  are loadable. Historical identifiers preserve mapping compatibility; these are
  newly synthesized sounds, not orchestral sample substitutions.
- The dogs walk one shared snack cursor with distinct voices. Applied turns sound
  when the tick changes heading, never on buffered keys or a same/reverse heading.
  Routing and gameplay are unchanged: turns, then snacks, then deaths, each in dog
  index order; head-on deaths emit twice, and long frames finish whole ticks in order.
- Pellet removal never ends a dog's note. `destroy_snakes_and_food` removes each
  map on restart/title, ending its source in the frame tail. Death uses the game
  source so it rings on. The next match activates new dog sources as needed.
- Match restart requests a missing song, seeks this game's own song to its top, and
  leaves an editor audition of another song alone. Pause navigation retains its
  existing jam latch and labels. No hint text was added to the narrow pause panel.
- `GameMusic` retains failure/refusal reporting and telemetry:
  snacks, turns, deaths, jam_units and refused (`?telemetry=1` or
  `BRATDOG_TELEMETRY=1`). Missing audio has no recorded fallback.
- `assets/soundfonts/ai_bratdog.sf2` contains original finite exact-key MIDI Evil
  samples, five declared triggered slots, one layer per note and a bank below 4 MiB.
  `scripts/prepare_soundfont.sh` stages exports through the common engine builder;
  no bank download or alternative synthesis fallback. Sources never enter assets.
- **Settings:** the engine's shared `SettingsMenu` opens from the title row and from the pause
  menu, both built from `settings_descriptor()` in `menu.rs`, which names what each
  `GameAction` does here. `main.rs` and the non-editor half of `web_entry.rs` name the studio
  slot and the `bratdog` game slot. The title's Settings row answers to this machine's
  devices only (`MenuInput::read_local_title_confirm`), never to a Party Room guest. `settings_tests.rs`
  holds it.
- The build with the player creator is `/games/bratdog/v21/`, with the modelled Frank.
  v22 adds outfits, letters and colors in the party, and v23 adds ordered touch turns. v24 says what letters are for and names each color. v25 adds board swipes. The next game build is v26. The editor, with the same Frank, is
  `/playground/snake/v13/`; its next build is v14. Keep the previous playable version for rollback. The checks in
  `src/web_entry.rs` must agree for every later release.
- Historical editor songs need their original bank and license restored from Git;
  do not retarget them to the new synthesis bank. The source README gives the
  pre-migration revision and an isolated-worktree recovery command.

## Work tracking

Open work lives on the **Studio Board** (https://github.com/orgs/beinsiculous/projects/1)
as issues in this repo. **Always pass `-R beinsiculous/snake`** — a bare `gh` command
resolves against the session's working directory, which is often the working-set root, so
it lists and files against the wrong repository.

```sh
gh issue list -R beinsiculous/snake
gh api repos/beinsiculous/snake/milestones --jq '.[] | "\(.title): \(.description)"'
```

Issues are grouped into **sprint milestones**; each description records the batch's
internal order and its gates. Take the next unblocked issue in a sprint, not an arbitrary
one. Claim by assigning yourself; close with `fixes beinsiculous/snake#N` in the commit.

**Unfinished work becomes an issue.** Anything you don't finish — work you deferred, debt
you created, a follow-up you spotted — is filed before you report done. Never buried in a
doc, never left as a bare `TODO:`, never dropped. The `file-issue` skill carries the shape;
`sprint-planning` groups issues into shippable batches.

## Review workflow

- The adversarial-review skill lives in `.claude/skills/`. `review/` is shared by every session at once, so claim your own `review/<subject>/` with a plain `mkdir review/<subject>` (no `-p`: an existing directory belongs to another session and is never touched). Approved plans go to `review/<subject>/plan.md` and are reviewed via `scripts/request-review.sh plan review/<subject>/plan.md --reviewer=kimi` BEFORE implementation.
- Commits over 100 changed lines are gated by `scripts/commit-review-hook.sh`; `ADV_REVIEWED=1` asserts a code-mode review actually happened and is not a skip. Skipping is the developer's call, made in the last lines of the commit message (`Adversarial-Review-Skipped: <reason over 10 characters>` and `Skip-Signed-Off-By: <name>`); an agent never writes those trailers — it asks instead.
- `review/` holds gitignored transients (only `.gitkeep` is tracked).
- NOTE: `scripts/request-review.sh` and `scripts/commit-review-hook.sh` are copies — the canonical ones live in the working-set root, not in `insiculous_2d`. Never edit a copy: fix the root's and re-copy, and `scripts/check-skill-parity.sh` there reports any repo that drifted.
