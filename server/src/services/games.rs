use crate::{
    bingo::{BingoGame, BingoPhase},
    games::{
        BingoJudgePayload, Game, GameMode, GameSettingsPayload, GameState, GameVariant, Player,
        PlayerState, Slot,
    },
    responses::{
        BingoError, ClaimHitError, ConfirmSlotError, GuessSlotError, HitError, JoinGameError,
        LeaveGameError, SkipHitError, StartGameError, StopGameError, UpdateGameError,
    },
    services::{HitService, ServiceHandle},
};
use hitster_core::{Hit, User};
use itertools::sorted;
use rand::{
    distr::{Alphanumeric, SampleString},
    prelude::SliceRandom,
    rng,
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Mutex,
    time::Duration,
};
use uuid::Uuid;

/// the amount of hits that need to be available to start a bingo game
const MIN_BINGO_HITS: usize = 10;
const DEFAULT_HIT_DURATION: u8 = 35;
/// the maximum amount of characters the name of a player can have
const MAX_NAME_LENGTH: usize = 30;

/// remove everything that doesn't belong into a name. Returns nothing if there is nothing left.
fn clean_name(name: &str) -> Option<String> {
    let name = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_LENGTH)
        .collect::<String>();

    Some(name.trim().to_string()).filter(|n| !n.is_empty())
}

/// change the name of a player within a game, unless somebody else already uses it.
/// Names without any visible characters are ignored.
fn rename_player(game: &mut Game, player_id: Uuid, name: &str) -> Result<(), String> {
    let Some(name) = clean_name(name) else {
        return Ok(());
    };

    if name_taken(game, player_id, &name) {
        return Err("another player already uses this name".into());
    }

    if let Some(player) = game.players.iter_mut().find(|p| p.id == player_id) {
        player.name = name;
    }

    Ok(())
}

fn name_taken(game: &Game, player_id: Uuid, name: &str) -> bool {
    game.players
        .iter()
        .any(|p| p.id != player_id && p.name.to_lowercase() == name.to_lowercase())
}

fn bingo_error(http_status_code: u16, message: &str) -> BingoError {
    BingoError {
        http_status_code,
        message: message.into(),
    }
}

pub struct GameServiceData {
    games: HashMap<String, Game>,
}

pub struct GameService {
    data: Mutex<GameServiceData>,
    hit_service: ServiceHandle<HitService>,
}

impl GameService {
    fn enqueue_availability_check(&self, hit: Option<Hit>) {
        if let Some(hit) = hit {
            self.hit_service.lock().queue_availability_check(hit);
        }
    }

    pub fn new(hit_service: ServiceHandle<HitService>) -> Self {
        Self {
            hit_service,
            data: Mutex::new(GameServiceData {
                games: HashMap::new(),
            }),
        }
    }

    pub fn add(&self, creator: &User, mode: GameMode) -> Game {
        let mut data = self.data.lock().unwrap();
        let mut player: Player = creator.into();

        player.creator = true;

        let mut rng = rng();

        let id: String = loop {
            let id: String = Alphanumeric.sample_string(&mut rng, 8);

            if !data.games.contains_key(&id) {
                break id;
            }
        };

        let hs = self.hit_service.lock();

        let game = Game {
            id: id.clone(),
            players: vec![player],
            state: GameState::Open,
            hits_remaining: hs.copy_hits().into_iter().collect::<VecDeque<_>>(),
            hit_duration: DEFAULT_HIT_DURATION,
            start_tokens: 2,
            goal: 10,
            hit: None,
            packs: hs.get_packs().into_iter().map(|p| p.id).collect::<Vec<_>>(),
            mode,
            remembered_hits: vec![],
            last_scored: None,
            variant: GameVariant::default(),
            bingo: None,
            finished: false,
        };

        drop(hs);

        data.games.insert(id.clone(), game.clone());

        game
    }

    pub fn get_all(&self, user: Option<&User>) -> Vec<Game> {
        self.data
            .lock()
            .unwrap()
            .games
            .clone()
            .into_values()
            .filter(|g| {
                g.mode == GameMode::Public
                    || (user.is_some()
                        && (g.mode == GameMode::Private
                            && g.players.iter().any(|p| p.id == user.as_ref().unwrap().id)
                            || (g.mode == GameMode::Local
                                && g.players
                                    .iter()
                                    .any(|p| p.id == user.as_ref().unwrap().id && p.creator))))
            })
            .collect::<_>()
    }

    pub fn get(&self, id: &str, user: Option<&User>) -> Option<Game> {
        self.data
            .lock()
            .unwrap()
            .games
            .get(id)
            .cloned()
            .filter(|g| {
                g.mode != GameMode::Local
                    || (user.is_some()
                        && g.players
                            .iter()
                            .any(|p| p.id == user.as_ref().unwrap().id && p.creator))
            })
    }

    pub fn join(
        &self,
        game_id: &str,
        user: &User,
        player: Option<&str>,
        name: Option<&str>,
    ) -> Result<Player, JoinGameError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if game.state != GameState::Open {
                Err(JoinGameError {
                    message: "the game is already running".into(),
                    http_status_code: 403,
                })
            } else if player.is_none() && game.players.iter().any(|p| p.id == user.id) {
                Err(JoinGameError {
                    message: "user is already part of this game".into(),
                    http_status_code: 409,
                })
            } else if player.is_some() && game.mode != GameMode::Local {
                Err(JoinGameError {
                    message: "virtual players can only be added to local games".into(),
                    http_status_code: 409,
                })
            } else if player.is_some()
                && game.mode == GameMode::Local
                && !game
                    .players
                    .iter()
                    .find(|p| p.id == user.id)
                    .map(|p| p.creator)
                    .unwrap_or(false)
            {
                Err(JoinGameError {
                    message: "only the creator can add virtual players to a game".into(),
                    http_status_code: 409,
                })
            } else {
                let mut plr: Player;

                if let Some(player) = player {
                    plr = Player {
                        id: Uuid::new_v4(),
                        name: player.into(),
                        ..Default::default()
                    };
                } else {
                    plr = user.into();

                    if let Some(name) = name.and_then(clean_name) {
                        if name_taken(game, user.id, &name) {
                            return Err(JoinGameError {
                                message: "another player already uses this name".into(),
                                http_status_code: 409,
                            });
                        }

                        plr.name = name;
                    }
                }

                game.players.push(plr.clone());

                Ok(plr)
            }
        } else {
            Err(JoinGameError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    pub fn leave(
        &self,
        game_id: &str,
        user: &User,
        player_id: Option<Uuid>,
    ) -> Result<Player, LeaveGameError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if !game.players.iter().any(|p| p.id == user.id) {
                Err(LeaveGameError {
                    message: "user is not part of this game".into(),
                    http_status_code: 409,
                })
            } else if player_id.is_some()
                && !game
                    .players
                    .iter()
                    .find(|p| p.id == user.id)
                    .map(|p| p.creator)
                    .unwrap_or(false)
            {
                Err(LeaveGameError {
                    message: "only the creator can kick other players from a game".into(),
                    http_status_code: 409,
                })
            } else if player_id.is_some()
                && !game
                    .players
                    .iter()
                    .any(|p| p.id == *player_id.as_ref().unwrap())
            {
                Err(LeaveGameError {
                    message: "a player with this id isn't part of this game".into(),
                    http_status_code: 409,
                })
            } else {
                let id = player_id.unwrap_or(user.id);
                let pos = game.players.iter().position(|p| p.id == id).unwrap();
                let creator = game.players.get(pos).unwrap().creator;
                let turn_player = game.players.get(pos).unwrap().turn_player;

                let idx = (pos + 1) % game.players.len();

                if creator {
                    game.players.get_mut(idx).unwrap().creator = true;
                }

                if turn_player {
                    game.players.get_mut(idx).unwrap().turn_player = true;
                }

                if game.variant == GameVariant::Bingo {
                    let hit = game.hits_remaining.front().cloned();

                    if let Some(bingo) = game.bingo.as_mut() {
                        bingo.remove_player(id, hit.as_ref());
                    }
                } else if game.state != GameState::Open {
                    for i in 0..game.players.len() {
                        game.players.get_mut(i).unwrap().guess = None;
                        if game.players.get(i).unwrap().turn_player {
                            game.players.get_mut(i).unwrap().state = PlayerState::Guessing;
                        } else {
                            game.players.get_mut(i).unwrap().state = PlayerState::Waiting;
                        }
                    }

                    game.state = GameState::Guessing;
                    game.hits_remaining.pop_front();
                }

                let plr = game.players.remove(pos);

                Self::sync_bingo_states(game);

                if game.players.iter().filter(|p| !p.r#virtual).count() == 0 {
                    data.games.remove(game_id);
                } else if game.players.len() == 1 && game.state != GameState::Open {
                    drop(data);
                    let _ = self.stop(game_id, None);
                }

                Ok(plr)
            }
        } else {
            Err(LeaveGameError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    pub fn start(&self, game_id: &str, user: &User) -> Result<Game, StartGameError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            // bingo cards can also be filled alone, but classic games are about beating each other
            if game.variant == GameVariant::Classic && game.players.len() < 2 {
                Err(StartGameError {
                    message: "you need at least two players to start a classic game".into(),
                    http_status_code: 409,
                })
            } else if game.state != GameState::Open {
                Err(StartGameError {
                    http_status_code: 409,
                    message: "the game is already running".into(),
                })
            } else if !game
                .players
                .iter()
                .find(|p| p.id == user.id)
                .map(|p| p.creator)
                .unwrap_or(false)
            {
                Err(StartGameError {
                    http_status_code: 403,
                    message: "only the creator can start a game".into(),
                })
            } else {
                let mut rng = rng();
                let remembered_hits = game
                    .remembered_hits
                    .iter()
                    .filter(|h| h.packs.iter().any(|p| game.packs.contains(p)))
                    .cloned()
                    .collect::<Vec<_>>();
                let remembered_hits_count = remembered_hits.len();
                let required_hits = match game.variant {
                    GameVariant::Classic => game.players.len() * game.goal as usize * 2,
                    GameVariant::Bingo => MIN_BINGO_HITS,
                };

                let mut hits_remaining: VecDeque<Hit> = self
                    .hit_service
                    .lock()
                    .get_hits_for_packs(&game.packs)
                    .into_iter()
                    .filter(|h| h.downloaded && !remembered_hits.contains(h))
                    .cloned()
                    .collect::<_>();

                if hits_remaining.len() + remembered_hits_count < required_hits {
                    return Err(StartGameError {
                        http_status_code: 409,
                        message: format!(
                            "There aren't enough hits available to start a game ({} individual hits in the currently selected packs, {} hits are required)",
                            hits_remaining.len() + remembered_hits_count,
                            required_hits
                        ),
                    });
                }

                hits_remaining.make_contiguous().shuffle(&mut rng);

                game.hits_remaining = hits_remaining;

                game.remembered_hits = remembered_hits;

                game.state = GameState::Guessing;
                game.finished = false;
                game.players.shuffle(&mut rng);
                game.players.get_mut(0).unwrap().state = PlayerState::Guessing;
                game.players.get_mut(0).unwrap().turn_player = true;

                if game.variant == GameVariant::Bingo {
                    game.hit = None;
                    game.bingo = Some(BingoGame::new(game.players.iter().map(|p| p.id), &mut rng));

                    if game.hits_remaining.is_empty() {
                        Self::recycle_hits(game);
                    }

                    Self::sync_bingo_states(game);
                    self.enqueue_availability_check(game.hits_remaining.front().cloned());

                    return Ok(game.clone());
                }

                for i in 0..game.players.len() {
                    let player = game.players.get_mut(i).unwrap();
                    let hit = game.hits_remaining.pop_front().unwrap();

                    player.hits.push(hit.clone());
                    game.remembered_hits.push(hit);
                    player.tokens = game.start_tokens;
                    player.slots = self.get_slots(&player.hits);
                }

                self.enqueue_availability_check(game.hits_remaining.front().cloned());

                Ok(game.clone())
            }
        } else {
            Err(StartGameError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    /// remove a game, no matter if it is running or not
    pub fn delete(&self, game_id: &str, user: &User) -> Result<Game, StopGameError> {
        let mut data = self.data.lock().unwrap();

        let Some(game) = data.games.get(game_id) else {
            return Err(StopGameError {
                http_status_code: 404,
                message: "game with that id not found".into(),
            });
        };

        if !game.players.iter().any(|p| p.id == user.id && p.creator) {
            return Err(StopGameError {
                http_status_code: 403,
                message: "you are not the creator of this game".into(),
            });
        }

        Ok(data.games.remove(game_id).unwrap())
    }

    pub fn stop(&self, game_id: &str, user: Option<&User>) -> Result<Game, StopGameError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if let Some(u) = user
                && !game
                    .players
                    .iter()
                    .find(|p| p.id == u.id)
                    .map(|p| p.creator)
                    .unwrap_or(false)
            {
                return Err(StopGameError {
                    http_status_code: 403,
                    message: "you are not the creator of this game".into(),
                });
            }

            if game.state == GameState::Open {
                return Err(StopGameError {
                    http_status_code: 409,
                    message: "the game isn't running".into(),
                });
            }

            game.state = GameState::Open;
            game.finished = true;
            game.last_scored = None;
            game.bingo = None;
            game.hits_remaining.clear();

            for p in game.players.iter_mut() {
                p.state = PlayerState::Waiting;
                p.tokens = 0;
                p.hits.clear();
                p.turn_player = false;
                p.guess = None;
            }

            Ok(game.clone())
        } else {
            Err(StopGameError {
                http_status_code: 404,
                message: "game with that id not found".into(),
            })
        }
    }

    pub fn get_hit(&self, game_id: &str, hit_id: Option<Uuid>) -> Result<Hit, HitError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if game.state == GameState::Open {
                Err(HitError {
                    message: "game currently isn't running".into(),
                    http_status_code: 409,
                })
            } else if let Some(hit_id) = hit_id {
                game.players
                    .iter()
                    .flat_map(|p| &p.hits)
                    .find(|h| h.id == hit_id)
                    .cloned()
                    .ok_or(HitError {
                        message: "the hit isn't currently revealed".into(),
                        http_status_code: 404,
                    })
            } else {
                game.hits_remaining.front().cloned().ok_or(HitError {
                    message: "no hit found".into(),
                    http_status_code: 500,
                })
            }
        } else {
            Err(HitError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    pub fn get_slots(&self, hits: &[Hit]) -> Vec<Slot> {
        let mut slots = vec![];
        let years = sorted(hits.iter().map(|h| h.year).collect::<HashSet<_>>()).collect::<Vec<_>>();

        for i in 0..years.len() {
            if i == 0 {
                slots.push(Slot {
                    from_year: 0,
                    to_year: *years.get(i).unwrap(),
                    id: (slots.len() + 1) as u8,
                });
            }
            if i < years.len() - 1 {
                slots.push(Slot {
                    from_year: *years.get(i).unwrap(),
                    to_year: *years.get(i + 1).unwrap(),
                    id: (slots.len() + 1) as u8,
                });
            }
            if i == years.len() - 1 {
                slots.push(Slot {
                    from_year: *years.get(i).unwrap(),
                    to_year: 0,
                    id: (slots.len() + 1) as u8,
                });
            }
        }

        slots
    }

    pub fn guess(
        &self,
        game_id: &str,
        user: &User,
        slot_id: Option<u8>,
        player_id: Option<Uuid>,
    ) -> Result<Game, GuessSlotError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if !game.players.iter().any(|p| p.id == user.id) {
                return Err(GuessSlotError {
                    message: "user is not part of this game".into(),
                    http_status_code: 409,
                });
            } else if game.variant == GameVariant::Bingo {
                return Err(GuessSlotError {
                    message: "this isn't possible in a bingo game".into(),
                    http_status_code: 409,
                });
            } else if player_id.is_some() && game.mode != GameMode::Local {
                return Err(GuessSlotError {
                    message: "guesses for other players can only be submitted in local games"
                        .into(),
                    http_status_code: 409,
                });
            } else if player_id.is_some()
                && game.mode == GameMode::Local
                && !game
                    .players
                    .iter()
                    .find(|p| p.id == user.id)
                    .map(|p| p.creator)
                    .unwrap_or(false)
            {
                return Err(GuessSlotError {
                    message: "only the creator can submit guesses for virtual players".into(),
                    http_status_code: 409,
                });
            }

            let player_id = player_id.unwrap_or(user.id);
            let turn_player_pos = game.players.iter().position(|p| p.turn_player).unwrap();
            let pos = game.players.iter().position(|p| p.id == player_id).unwrap();

            if game.players.get(pos).unwrap().state != PlayerState::Guessing
                && game.players.get(pos).unwrap().state != PlayerState::Intercepting
            {
                return Err(GuessSlotError {
                    message: "this player cannot guess right now".into(),
                    http_status_code: 403,
                });
            } else if slot_id.is_some()
                && game.players.iter().any(|p| {
                    p.guess
                        .as_ref()
                        .map(|s| s.id == slot_id.unwrap())
                        .unwrap_or(false)
                })
            {
                return Err(GuessSlotError {
                    message: "this slot is already taken".into(),
                    http_status_code: 409,
                });
            } else if slot_id.is_some() && game.players.get(pos).unwrap().guess.is_some() {
                return Err(GuessSlotError {
                    message: "you already submitted a guess".into(),
                    http_status_code: 409,
                });
            } else if game.state == GameState::Intercepting
                && game.players.get(pos).unwrap().tokens == 0
            {
                return Err(GuessSlotError {
                    message: "this player doesn't have a token to intercept here".into(),
                    http_status_code: 403,
                });
            } else if slot_id.is_some()
                && !game
                    .players
                    .get(turn_player_pos)
                    .unwrap()
                    .slots
                    .iter()
                    .any(|s| s.id == slot_id.unwrap())
            {
                return Err(GuessSlotError {
                    message: "a guess with that id doesn't exist for the current turn player"
                        .into(),
                    http_status_code: 409,
                });
            } else if game.state == GameState::Guessing && slot_id.is_none() {
                return Err(GuessSlotError {
                    message: "this player needs to send a guess".into(),
                    http_status_code: 409,
                });
            }

            if let Some(slot) = slot_id {
                game.players.get_mut(pos).unwrap().guess = game
                    .players
                    .get(turn_player_pos)
                    .unwrap()
                    .slots
                    .iter()
                    .find(|s| s.id == slot)
                    .cloned();
            }
            game.players.get_mut(pos).unwrap().state = PlayerState::Waiting;

            if game.state == GameState::Guessing {
                game.state = GameState::Intercepting;

                for i in 0..game.players.len() {
                    if i != turn_player_pos && game.players.get(i).unwrap().tokens > 0 {
                        game.players.get_mut(i).unwrap().state = PlayerState::Intercepting;
                    }
                }
            }

            if game.state == GameState::Intercepting {
                if pos != turn_player_pos && slot_id.is_some() {
                    game.players.get_mut(pos).unwrap().tokens -= 1;
                }

                if !game
                    .players
                    .iter()
                    .any(|p| p.state == PlayerState::Intercepting)
                {
                    let len = game.players.len();

                    let winners = game
                        .players
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| {
                            p.guess
                                .as_ref()
                                .map(|s| {
                                    (s.from_year == 0
                                        && game.hits_remaining.front().unwrap().year <= s.to_year)
                                        || (s.to_year == 0
                                            && game.hits_remaining.front().unwrap().year
                                                >= s.from_year)
                                        || (s.from_year
                                            <= game.hits_remaining.front().unwrap().year
                                            && game.hits_remaining.front().unwrap().year
                                                <= s.to_year)
                                })
                                .unwrap_or(false)
                        })
                        .collect::<Vec<_>>();

                    if let Some(i) = winners.iter().find(|(_, p)| p.turn_player).map(|(i, _)| *i) {
                        let player = game.players.get_mut(i).unwrap();

                        player
                            .hits
                            .push(game.hits_remaining.front().cloned().unwrap());
                        player.slots = self.get_slots(&player.hits);
                        game.last_scored = Some(player.clone());
                    } else if winners.len() == 1 {
                        let i = winners.first().map(|(i, _)| *i).unwrap();
                        let player = game.players.get_mut(i).unwrap();

                        player
                            .hits
                            .push(game.hits_remaining.front().cloned().unwrap());
                        player.slots = self.get_slots(&player.hits);
                        game.last_scored = Some(player.clone());
                    }

                    game.remembered_hits
                        .push(game.hits_remaining.front().cloned().unwrap());

                    game.state = GameState::Confirming;
                    game.hit = game.hits_remaining.front().cloned();
                    if game.mode == GameMode::Local {
                        let creator_pos = game.players.iter().position(|p| p.creator).unwrap();
                        game.players.get_mut(creator_pos).unwrap().state = PlayerState::Confirming;
                    } else {
                        game.players
                            .get_mut((turn_player_pos + 1) % len)
                            .unwrap()
                            .state = PlayerState::Confirming;
                    }
                }
            }

            Ok(game.clone())
        } else {
            Err(GuessSlotError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    pub fn confirm(
        &self,
        game_id: &str,
        user: &User,
        confirm: bool,
    ) -> Result<Game, ConfirmSlotError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if !game.players.iter().any(|p| p.id == user.id) {
                return Err(ConfirmSlotError {
                    message: "user is not part of this game".into(),
                    http_status_code: 409,
                });
            } else if game.variant == GameVariant::Bingo {
                return Err(ConfirmSlotError {
                    message: "this isn't possible in a bingo game".into(),
                    http_status_code: 409,
                });
            } else if self.get_winner(game).is_some() {
                return Err(ConfirmSlotError {
                    message: "the game already has a winner".into(),
                    http_status_code: 409,
                });
            }

            let turn_player_pos = game.players.iter().position(|p| p.turn_player).unwrap();
            let pos = game.players.iter().position(|p| p.id == user.id).unwrap();

            if game.players.get(pos).unwrap().state != PlayerState::Confirming {
                return Err(ConfirmSlotError {
                    message: "this player cannot confirm right now".into(),
                    http_status_code: 403,
                });
            }

            if confirm {
                game.players.get_mut(turn_player_pos).unwrap().tokens += 1;
            }

            game.hits_remaining.pop_front().unwrap();

            for p in game.players.iter_mut() {
                p.guess = None;
                p.state = PlayerState::Waiting;
            }

            game.state = GameState::Guessing;
            game.last_scored = None;
            game.players.get_mut(turn_player_pos).unwrap().turn_player = false;

            let len = game.players.len();

            if let Some(p) = game.players.get_mut((turn_player_pos + 1) % len) {
                p.turn_player = true;
                p.state = PlayerState::Guessing;
            }

            if game.hits_remaining.is_empty() {
                let mut rng = rng();
                game.hits_remaining = game
                    .remembered_hits
                    .iter()
                    .filter(|h| !game.players.iter().any(|p| p.hits.contains(h)))
                    .cloned()
                    .collect::<VecDeque<_>>();
                game.hits_remaining.make_contiguous().shuffle(&mut rng);
                game.remembered_hits = game
                    .players
                    .iter()
                    .flat_map(|p| &p.hits)
                    .cloned()
                    .collect::<Vec<_>>();
            }

            self.enqueue_availability_check(game.hits_remaining.front().cloned());

            Ok(game.clone())
        } else {
            Err(ConfirmSlotError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    pub fn skip(
        &self,
        game_id: &str,
        user: &User,
        player_id: Option<Uuid>,
    ) -> Result<(Game, Hit), SkipHitError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if !game.players.iter().any(|p| p.id == user.id) {
                return Err(SkipHitError {
                    message: "user is not part of this game".into(),
                    http_status_code: 409,
                });
            } else if player_id.is_some() && game.mode != GameMode::Local {
                return Err(SkipHitError {
                    message: "hits of other players can only be skipped in local games".into(),
                    http_status_code: 409,
                });
            } else if player_id.is_some()
                && game.mode == GameMode::Local
                && !game
                    .players
                    .iter()
                    .find(|p| p.id == user.id)
                    .map(|p| p.creator)
                    .unwrap_or(false)
            {
                return Err(SkipHitError {
                    message: "only the creator can skip hits of virtual players".into(),
                    http_status_code: 409,
                });
            }

            let player_id = player_id.unwrap_or(user.id);
            let pos = game.players.iter().position(|p| p.id == player_id).unwrap();

            if game.players.get(pos).unwrap().state != PlayerState::Guessing {
                return Err(SkipHitError {
                    message: "this player cannot skip right now".into(),
                    http_status_code: 403,
                });
            } else if game.players.get(pos).unwrap().tokens == 0 {
                return Err(SkipHitError {
                    message: "this player doesn't have a token to skip here".into(),
                    http_status_code: 403,
                });
            }

            game.players.get_mut(pos).unwrap().tokens -= 1;

            let hit = game.hits_remaining.pop_front().unwrap();

            game.remembered_hits.push(hit.clone());

            if game.hits_remaining.is_empty() {
                let mut rng = rng();
                game.hits_remaining = game
                    .remembered_hits
                    .iter()
                    .filter(|h| !game.players.iter().any(|p| p.hits.contains(h)))
                    .cloned()
                    .collect::<VecDeque<_>>();
                game.hits_remaining.make_contiguous().shuffle(&mut rng);
                game.remembered_hits = game
                    .players
                    .iter()
                    .flat_map(|p| &p.hits)
                    .cloned()
                    .collect::<Vec<_>>();
            }

            self.enqueue_availability_check(game.hits_remaining.front().cloned());

            Ok((game.clone(), hit))
        } else {
            Err(SkipHitError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    pub fn claim(
        &self,
        game_id: &str,
        user: &User,
        player_id: Option<Uuid>,
    ) -> Result<(Game, Hit), ClaimHitError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if !game.players.iter().any(|p| p.id == user.id) {
                return Err(ClaimHitError {
                    message: "user is not part of this game".into(),
                    http_status_code: 409,
                });
            } else if player_id.is_some() && game.mode != GameMode::Local {
                return Err(ClaimHitError {
                    message: "hits of other players can only be claimed in local games".into(),
                    http_status_code: 409,
                });
            } else if player_id.is_some()
                && game.mode == GameMode::Local
                && !game
                    .players
                    .iter()
                    .find(|p| p.id == user.id)
                    .map(|p| p.creator)
                    .unwrap_or(false)
            {
                return Err(ClaimHitError {
                    message: "only the creator can claim hits of virtual players".into(),
                    http_status_code: 409,
                });
            }

            let player_id = player_id.unwrap_or(user.id);
            let pos = game.players.iter().position(|p| p.id == player_id).unwrap();

            if game.players.get(pos).unwrap().tokens < 3 {
                return Err(ClaimHitError {
                    message: "this player doesn't have enough tokens to claim a hit".into(),
                    http_status_code: 403,
                });
            }

            game.players.get_mut(pos).unwrap().tokens -= 3;

            if game.hits_remaining.len() == 1 {
                let current_hit = game.hits_remaining.pop_front().unwrap();
                let mut rng = rng();
                game.hits_remaining = game
                    .remembered_hits
                    .iter()
                    .filter(|h| !game.players.iter().any(|p| p.hits.contains(h)))
                    .cloned()
                    .collect::<VecDeque<_>>();
                game.hits_remaining.make_contiguous().shuffle(&mut rng);
                game.remembered_hits = game
                    .players
                    .iter()
                    .flat_map(|p| &p.hits)
                    .cloned()
                    .collect::<Vec<_>>();
                game.hits_remaining.push_front(current_hit);
            }

            let hit = game.hits_remaining.remove(1).unwrap();

            let player = game.players.get_mut(pos).unwrap();
            player.hits.push(hit.clone());
            player.slots = self.get_slots(&player.hits);
            game.remembered_hits.push(hit.clone());

            self.enqueue_availability_check(Some(hit.clone()));

            Ok((game.clone(), hit))
        } else {
            Err(ClaimHitError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    /// every player can change their own name at any time, the name of the user account stays the same
    pub fn rename(
        &self,
        game_id: &str,
        user: &User,
        name: &str,
    ) -> Result<Player, UpdateGameError> {
        let mut data = self.data.lock().unwrap();

        let Some(game) = data.games.get_mut(game_id) else {
            return Err(UpdateGameError {
                message: "game not found".into(),
                http_status_code: 404,
            });
        };

        if !game.players.iter().any(|p| p.id == user.id) {
            return Err(UpdateGameError {
                message: "user is not part of this game".into(),
                http_status_code: 409,
            });
        }

        rename_player(game, user.id, name).map_err(|message| UpdateGameError {
            message,
            http_status_code: 409,
        })?;

        Ok(game
            .players
            .iter()
            .find(|p| p.id == user.id)
            .cloned()
            .unwrap())
    }

    pub fn update(
        &self,
        game_id: &str,
        user: &User,
        settings: &GameSettingsPayload,
    ) -> Result<Game, UpdateGameError> {
        let mut data = self.data.lock().unwrap();

        if let Some(game) = data.games.get_mut(game_id) {
            if !game.players.iter().any(|p| p.id == user.id) {
                return Err(UpdateGameError {
                    message: "user is not part of this game".into(),
                    http_status_code: 409,
                });
            } else if game.state != GameState::Open {
                return Err(UpdateGameError {
                    message: "game is currently running".into(),
                    http_status_code: 403,
                });
            } else if !game
                .players
                .iter()
                .find(|p| p.id == user.id)
                .unwrap()
                .creator
            {
                return Err(UpdateGameError {
                    message: "user must be creator of the game".into(),
                    http_status_code: 409,
                });
            }

            if let Some(name) = settings.creator_name.as_deref() {
                rename_player(game, user.id, name).map_err(|message| UpdateGameError {
                    message,
                    http_status_code: 409,
                })?;
            }

            game.packs = if let Some(packs) = &settings.packs {
                if packs.is_empty() {
                    self.hit_service
                        .lock()
                        .get_packs()
                        .into_iter()
                        .map(|p| p.id)
                        .collect::<Vec<_>>()
                } else {
                    packs.clone()
                }
            } else {
                game.packs.clone()
            };

            game.start_tokens = settings.start_tokens.unwrap_or(game.start_tokens);
            game.goal = settings.goal.unwrap_or(game.goal);

            game.variant = settings.variant.unwrap_or(game.variant);
            game.hit_duration = settings.hit_duration.unwrap_or(game.hit_duration).max(1);

            Ok(game.clone())
        } else {
            Err(UpdateGameError {
                message: "game not found".into(),
                http_status_code: 404,
            })
        }
    }

    /// shuffle all hits that were already played and use them again
    fn recycle_hits(game: &mut Game) {
        let mut hits = std::mem::take(&mut game.remembered_hits);

        hits.shuffle(&mut rng());
        game.hits_remaining = hits.into();
    }

    /// Map the state of a bingo round to the states of the game and its players
    fn sync_bingo_states(game: &mut Game) {
        let Some(bingo) = game.bingo.as_ref() else {
            return;
        };

        game.state = if bingo.phase == BingoPhase::Revealed {
            GameState::Confirming
        } else {
            GameState::Guessing
        };
        game.hit = (bingo.phase == BingoPhase::Revealed)
            .then(|| game.hits_remaining.front().cloned())
            .flatten();

        for p in game.players.iter_mut() {
            p.state = match bingo.phase {
                BingoPhase::Spinning if p.turn_player => PlayerState::Guessing,
                BingoPhase::Answering if bingo.needs_answer(p.id) => PlayerState::Guessing,
                BingoPhase::Revealed
                    if bingo
                        .players
                        .iter()
                        .any(|b| b.id == p.id && b.is_undecided()) =>
                {
                    PlayerState::Confirming
                }
                _ => PlayerState::Waiting,
            };
        }
    }

    /// Run an action within a bingo game.
    /// The callback receives the game, the bingo data and the id of the player the action is supposed to be executed for.
    fn with_bingo<T>(
        &self,
        game_id: &str,
        user: &User,
        player_id: Option<Uuid>,
        action: impl FnOnce(&mut Game, &mut BingoGame, Uuid) -> Result<T, BingoError>,
    ) -> Result<(Game, T), BingoError> {
        let mut data = self.data.lock().unwrap();
        let game = data
            .games
            .get_mut(game_id)
            .ok_or_else(|| bingo_error(404, "game not found"))?;
        let player = game
            .players
            .iter()
            .find(|p| p.id == user.id)
            .ok_or_else(|| bingo_error(409, "user is not part of this game"))?;

        if player_id.is_some_and(|id| id != user.id)
            && (game.mode != GameMode::Local || !player.creator)
        {
            return Err(bingo_error(
                403,
                "only the creator of a local game can act for other players",
            ));
        }

        let mut bingo = game
            .bingo
            .take()
            .ok_or_else(|| bingo_error(409, "there is no bingo game running"))?;
        let res = action(game, &mut bingo, player_id.unwrap_or(user.id));

        game.bingo = Some(bingo);
        Self::sync_bingo_states(game);

        res.map(|res| (game.clone(), res))
    }

    /// some actions may only be executed by the DJ of the current round or the creator of the game
    fn check_dj(game: &Game, user: &User) -> Result<(), BingoError> {
        if game
            .players
            .iter()
            .any(|p| p.id == user.id && (p.creator || p.turn_player))
        {
            Ok(())
        } else {
            Err(bingo_error(
                403,
                "only the DJ or the creator of the game can do this",
            ))
        }
    }

    fn next_bingo_hit(game: &mut Game) {
        if let Some(hit) = game.hits_remaining.pop_front() {
            game.remembered_hits.push(hit);
        }

        if game.hits_remaining.is_empty() {
            Self::recycle_hits(game);
        }
    }

    pub fn bingo_spin(&self, game_id: &str, user: &User) -> Result<Game, BingoError> {
        self.with_bingo(game_id, user, None, |game, bingo, _| {
            Self::check_dj(game, user)?;
            bingo
                .spin(
                    // everyone shares one device in local games, so there is no useful time limit
                    (game.mode != GameMode::Local)
                        .then(|| Duration::from_secs(game.hit_duration.into())),
                    &mut rng(),
                )
                .map_err(|e| bingo_error(409, e))
        })
        .map(|(game, _)| game)
    }

    pub fn bingo_skip(&self, game_id: &str, user: &User) -> Result<Game, BingoError> {
        let game = self
            .with_bingo(game_id, user, None, |game, bingo, _| {
                Self::check_dj(game, user)?;
                bingo.skip().map_err(|e| bingo_error(409, e))?;
                Self::next_bingo_hit(game);
                Ok(())
            })
            .map(|(game, _)| game)?;

        self.enqueue_availability_check(game.hits_remaining.front().cloned());

        Ok(game)
    }

    pub fn bingo_answer(
        &self,
        game_id: &str,
        user: &User,
        player_id: Option<Uuid>,
        answer: Option<String>,
    ) -> Result<Game, BingoError> {
        self.with_bingo(game_id, user, player_id, |game, bingo, player| {
            let hit = game
                .hits_remaining
                .front()
                .ok_or_else(|| bingo_error(500, "no hit found"))?;
            bingo
                .answer(player, answer, hit)
                .map_err(|e| bingo_error(409, e))
        })
        .map(|(game, _)| game)
    }

    /// Reveal the hit because the time is up. The deadline identifies the round,
    /// nothing happens if that round was already finished.
    pub fn bingo_timeout(&self, game_id: &str, deadline: std::time::Instant) -> Option<Game> {
        let mut data = self.data.lock().unwrap();
        let game = data.games.get_mut(game_id)?;
        let hit = game.hits_remaining.front().cloned()?;
        let bingo = game
            .bingo
            .as_mut()
            .filter(|b| b.phase == BingoPhase::Answering && b.deadline == Some(deadline))?;

        bingo.reveal(&hit);
        Self::sync_bingo_states(game);

        Some(game.clone())
    }

    /// returns the winner if crossing out the box decides the game
    pub fn bingo_mark(
        &self,
        game_id: &str,
        user: &User,
        player_id: Option<Uuid>,
        cell: usize,
    ) -> Result<(Game, Option<Uuid>), BingoError> {
        self.with_bingo(game_id, user, player_id, |_, bingo, player| {
            bingo.mark(player, cell).map_err(|e| bingo_error(409, e))?;
            Ok(bingo.early_winner())
        })
    }

    pub fn bingo_erase(
        &self,
        game_id: &str,
        user: &User,
        player_id: Option<Uuid>,
        target: Option<(Uuid, usize)>,
    ) -> Result<(Game, Option<Uuid>), BingoError> {
        self.with_bingo(game_id, user, player_id, |_, bingo, player| {
            bingo
                .erase(player, target)
                .map_err(|e| bingo_error(409, e))?;
            Ok(bingo.early_winner())
        })
    }

    pub fn bingo_judge(
        &self,
        game_id: &str,
        user: &User,
        decision: &BingoJudgePayload,
    ) -> Result<Game, BingoError> {
        self.with_bingo(game_id, user, None, |game, bingo, _| {
            if !game.players.iter().any(|p| p.id == user.id && p.creator) {
                return Err(bingo_error(
                    403,
                    "only the creator of the game can overrule answers",
                ));
            }

            bingo
                .judge(decision.player, decision.correct)
                .map_err(|e| bingo_error(409, e))
        })
        .map(|(game, _)| game)
    }

    /// finish the current round. Returns the winner, if there is one.
    pub fn bingo_next(
        &self,
        game_id: &str,
        user: &User,
    ) -> Result<(Game, Option<Uuid>), BingoError> {
        let (game, winner) = self.with_bingo(game_id, user, None, |game, bingo, _| {
            Self::check_dj(game, user)?;

            if bingo.is_waiting() {
                return Err(bingo_error(
                    409,
                    "somebody still needs to cross out a box or to remove a cross",
                ));
            }

            Self::finish_bingo_round(game, bingo)
        })?;

        if winner.is_none() {
            self.enqueue_availability_check(game.hits_remaining.front().cloned());
        }

        Ok((game, winner))
    }

    /// Continue without waiting for undecided players. The creator can do this right away, all
    /// others need to vote. Returns the winner, if the round was finished and there is one.
    pub fn bingo_continue(
        &self,
        game_id: &str,
        user: &User,
    ) -> Result<(Game, Option<Uuid>), BingoError> {
        let (game, (finished, winner)) =
            self.with_bingo(game_id, user, None, |game, bingo, _| {
                let is_creator = game.players.iter().any(|p| p.id == user.id && p.creator);

                if !bingo.is_waiting() {
                    return Err(bingo_error(409, "there are no decisions left to wait for"));
                } else if !is_creator && !bingo.vote(user.id).map_err(|e| bingo_error(409, e))? {
                    return Ok((false, None));
                }

                Self::finish_bingo_round(game, bingo).map(|winner| (true, winner))
            })?;

        if finished && winner.is_none() {
            self.enqueue_availability_check(game.hits_remaining.front().cloned());
        }

        Ok((game, winner))
    }

    fn finish_bingo_round(
        game: &mut Game,
        bingo: &mut BingoGame,
    ) -> Result<Option<Uuid>, BingoError> {
        let winner = bingo.finish_round().map_err(|e| bingo_error(409, e))?;

        if winner.is_none() {
            Self::next_bingo_hit(game);

            let len = game.players.len();
            let dj = game.players.iter().position(|p| p.turn_player).unwrap_or(0);

            game.players[dj].turn_player = false;
            game.players[(dj + 1) % len].turn_player = true;
        }

        Ok(winner)
    }

    pub fn get_winner(&self, game: &Game) -> Option<Player> {
        game.players
            .iter()
            .find(|p| p.hits.len() >= game.goal as usize)
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hitster_core::{HitsterData, Permissions};

    fn user(name: &str) -> User {
        User {
            id: Uuid::new_v4(),
            name: name.into(),
            r#virtual: true,
            tokens: vec![],
            password: "".into(),
            permissions: Permissions::default(),
        }
    }

    fn rename(name: &str) -> GameSettingsPayload {
        serde_json::from_value(serde_json::json!({ "creator_name": name })).unwrap()
    }

    fn service() -> GameService {
        GameService::new(ServiceHandle::new(HitService::new(HitsterData::new(
            vec![],
            vec![],
        ))))
    }

    #[test]
    fn games_are_bingo_games_by_default() {
        let game = service().add(&user("host"), GameMode::Public);

        assert_eq!(game.variant, GameVariant::Bingo);
        assert_eq!(game.hit_duration, 35);
    }

    #[test]
    fn only_the_creator_can_change_their_name() {
        let games = service();
        let (host, guest) = (user("random-host-name"), user("guest"));
        let id = games.add(&host, GameMode::Public).id;
        games.join(&id, &guest, None, None).unwrap();

        let game = games
            .update(&id, &host, &rename("  DJ \n Müller "))
            .unwrap();
        assert_eq!(game.players[0].name, "DJ Müller");
        assert_eq!(game.players[1].name, "guest");

        // empty names are ignored, long ones are shortened
        let game = games.update(&id, &host, &rename("  ")).unwrap();
        assert_eq!(game.players[0].name, "DJ Müller");
        let game = games.update(&id, &host, &rename(&"ü".repeat(99))).unwrap();
        assert_eq!(game.players[0].name.chars().count(), MAX_NAME_LENGTH);

        assert!(games.update(&id, &host, &rename("GUEST")).is_err());
        assert!(games.update(&id, &guest, &rename("someone")).is_err());
    }

    #[test]
    fn only_the_creator_can_delete_a_game() {
        let games = service();
        let (host, guest) = (user("host"), user("guest"));
        let id = games.add(&host, GameMode::Public).id;
        games.join(&id, &guest, None, None).unwrap();

        assert_eq!(games.delete(&id, &guest).unwrap_err().http_status_code, 403);
        assert_eq!(games.get_all(None).len(), 1);
        assert_eq!(games.delete(&id, &host).unwrap().id, id);
        assert!(games.get_all(None).is_empty());
        assert_eq!(games.delete(&id, &host).unwrap_err().http_status_code, 404);
    }

    #[test]
    fn only_bingo_can_be_played_alone() {
        let games = service();
        let host = user("host");
        let id = games.add(&host, GameMode::Public).id;

        // there are no hits within this test, but the amount of players is fine
        let error = games.start(&id, &host).unwrap_err().message;
        assert!(error.contains("enough hits"), "{error}");

        games
            .update(
                &id,
                &host,
                &serde_json::from_value(serde_json::json!({ "variant": "Classic" })).unwrap(),
            )
            .unwrap();
        let error = games.start(&id, &host).unwrap_err().message;
        assert!(error.contains("two players"), "{error}");
    }

    #[test]
    fn stopped_games_are_finished() {
        let games = service();
        let host = user("host");
        let id = games.add(&host, GameMode::Public).id;
        assert!(!games.get(&id, None).unwrap().finished);

        games.data.lock().unwrap().games.get_mut(&id).unwrap().state = GameState::Guessing;
        assert!(games.stop(&id, None).unwrap().finished);
    }

    #[test]
    fn guests_can_choose_their_name() {
        let games = service();
        let (host, guest, other) = (user("host"), user("random-name"), user("other-random-name"));
        let id = games.add(&host, GameMode::Public).id;

        // while joining
        assert!(games.join(&id, &guest, None, Some("HOST")).is_err());
        let player = games.join(&id, &guest, None, Some(" Jörg ")).unwrap();
        assert_eq!(player.name, "Jörg");
        // without a name, the one of the user is used
        assert!(games.rename(&id, &other, "Mia").is_err());
        let player = games.join(&id, &other, None, Some(" ")).unwrap();
        assert_eq!(player.name, "other-random-name");

        // afterwards
        assert_eq!(games.rename(&id, &other, "Mia").unwrap().name, "Mia");
        assert_eq!(games.rename(&id, &other, "mia").unwrap().name, "mia");
        assert!(games.rename(&id, &other, "jörg").is_err());
        assert!(games.rename("unknown", &other, "Mia").is_err());

        let names = games
            .get(&id, None)
            .unwrap()
            .players
            .into_iter()
            .map(|p| p.name)
            .collect::<Vec<_>>();
        assert_eq!(names, ["host", "Jörg", "mia"]);
    }
}
