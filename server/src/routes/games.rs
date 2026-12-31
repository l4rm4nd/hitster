use crate::{
    GlobalEvent,
    bingo::ANSWER_GRACE,
    games::{
        BingoAnswerPayload, BingoErasePayload, BingoJudgePayload, BingoMarkPayload,
        ConfirmationPayload, CreateGamePayload, Game, GameEvent, GameMode, GamePayload,
        GameSettingsPayload, GameState, PlayerNamePayload, SlotPayload,
    },
    responses::{
        BingoError, ClaimHitError, ConfirmSlotError, GamesResponse, GetGameError, GuessSlotError,
        HitError, JoinGameError, LeaveGameError, MessageResponse, SkipHitError, StartGameError,
        StopGameError, UpdateGameError,
    },
    services::{GameService, ServiceStore},
    users::UserAuthenticator,
};
use rocket::{
    Request, Response, Shutdown, State,
    fs::NamedFile,
    futures::stream::Stream,
    http::{ContentType, Status},
    request::{FromRequest, Outcome},
    response::{
        self, Responder,
        status::Created,
        stream::{Event, EventStream},
    },
    serde::json::Json,
    tokio::{
        fs::File,
        io::{AsyncReadExt, AsyncSeekExt},
        select,
        sync::broadcast::{Sender, error::RecvError},
        time::sleep_until,
    },
};
use rocket_okapi::{
    OpenApiError,
    r#gen::OpenApiGenerator,
    okapi::openapi3::Responses,
    openapi,
    request::{OpenApiFromRequest, RequestHeaderInput},
    response::OpenApiResponderInner,
};
use std::{
    default::Default,
    io::{Cursor, SeekFrom},
    path::{Path, PathBuf},
};
use uuid::Uuid;

/// # Create a new game
///
/// Create a new game. The currently logged in user will be the creator of the game. The creator will be the only one who can change game properties later.
/// You can create the game with pre-defined settings via the data parameter. If supplied, it must be of type `CreateGamePayload`.

#[openapi(tag = "Games")]
#[post("/games", format = "json", data = "<data>")]
pub fn create_game(
    data: Option<Json<CreateGamePayload>>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GlobalEvent>>,
) -> Created<Json<GamePayload>> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let mode = if let Some(data) = data.as_ref() {
        data.mode.unwrap_or(GameMode::Public)
    } else {
        GameMode::Public
    };

    let mut game = games.add(&user.0, mode);

    if let Some(data) = data.as_ref()
        && let Some(settings) = data.settings.as_ref()
    {
        game = games
            .update(&game.id, &user.0, settings)
            .ok()
            .unwrap_or(game);
    }

    if mode == GameMode::Public {
        let _ = queue.send(GlobalEvent::CreateGame(Box::new((&game).into())));
    }

    Created::new(format!("/games/{}", game.id)).body(Json((&game).into()))
}

/// # Retrieve all currently known games
///
/// Get a flat overview over all current games.
/// The info returned by this call is currently identical to GET /games/game_id or POST /games/user_id calls, but that might change later.
/// The games returned by this call depend on the scope of the user cookie:
///
///   * If no user or an invalid user is provided, only public games are fetched
///
///   * If a valid user is provided, only public games and games created by this user are returned

#[openapi(tag = "Games")]
#[get("/games")]
pub fn get_all_games(
    user: Option<UserAuthenticator>,
    serv: &State<ServiceStore>,
) -> Json<GamesResponse> {
    Json(GamesResponse {
        games: serv
            .game_service()
            .lock()
            .get_all(user.map(|u| u.0).as_ref())
            .into_iter()
            .map(|g| (&g).into())
            .collect::<Vec<_>>(),
    })
}

/// # Join a game
///
/// Any authenticated user can join a game.
/// Local games will usually be joined automatically and cannot be joined by users other than the creator. The player parameter however can be used to create virtual players who join the local game instead.
/// Private games can be joined if the id is known, e.g. by sharing the game link.
/// Public games can be joined by everyone.
/// Optionally, a name to use within this game can be provided. The name of the user is used otherwise.

#[openapi(tag = "Games")]
#[patch("/games/<game_id>/join/<player..>", data = "<name>")]
pub async fn join_game(
    game_id: &str,
    player: PathBuf,
    name: Option<Json<PlayerNamePayload>>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, JoinGameError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();

    games
        .join(
            game_id,
            &user.0,
            player
                .to_str()
                .and_then(|p| if !p.is_empty() { Some(p) } else { None }),
            name.as_ref().map(|n| n.name.as_str()),
        )
        .map(|p| {
            let _ = queue.send(GameEvent {
                game_id: game_id.into(),
                event: "join".into(),
                players: Some(vec![(&p).into()]),
                ..Default::default()
            });
            Json(MessageResponse {
                message: "joined the game successfully".into(),
                r#type: "success".into(),
            })
        })
}

/// # Change your name within a game
///
/// Every player can change their own name at any time. The name of the user account doesn't change.

#[openapi(tag = "Games")]
#[patch("/games/<game_id>/name", format = "json", data = "<name>")]
pub fn rename_player(
    game_id: &str,
    name: Json<PlayerNamePayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, UpdateGameError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();

    games.rename(game_id, &user.0, &name.name).map(|p| {
        let _ = queue.send(GameEvent {
            game_id: game_id.into(),
            event: "rename".into(),
            players: Some(vec![(&p).into()]),
            ..Default::default()
        });

        Json(MessageResponse {
            message: "changed the name successfully".into(),
            r#type: "success".into(),
        })
    })
}

/// # (forcefully) leave a game
///
/// If called without any additional parameter, the authenticated user will leave the provided game.
/// If the authenticated user is the creator of said game, you can provide a player id to kick them from the game instead.

#[openapi(tag = "Games")]
#[patch("/games/<game_id>/leave/<player_id..>")]
pub async fn leave_game(
    game_id: &str,
    player_id: PathBuf,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    game_event_queue: &State<Sender<GameEvent>>,
    global_event_queue: &State<Sender<GlobalEvent>>,
) -> Result<Json<MessageResponse>, LeaveGameError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let old_mode = games
        .get(game_id, Some(&user.0))
        .map(|g| g.mode)
        .unwrap_or(GameMode::Public);

    games
        .leave(
            game_id,
            &user.0,
            player_id.to_str().and_then(|p| Uuid::parse_str(p).ok()),
        )
        .map(|p| {
            let _ = game_event_queue.send(GameEvent {
                game_id: game_id.into(),
                event: "leave".into(),
                players: Some(vec![(&p).into()]),
                ..Default::default()
            });

            let game = games.get(game_id, Some(&user.0));
            let new_state = game.as_ref().map(|g| g.state).unwrap_or_else(|| {
                if old_mode == GameMode::Public {
                    let _ = global_event_queue.send(GlobalEvent::RemoveGame(game_id.to_string()));
                }

                GameState::Open
            });

            let _ = game_event_queue.send(GameEvent {
                game_id: game_id.into(),
                event: "change_state".into(),
                state: Some(new_state),
                players: game
                    .as_ref()
                    .map(|g| g.players.iter().map(|p| p.into()).collect::<Vec<_>>()),
                hit: game
                    .as_ref()
                    .filter(|g| g.bingo.is_some())
                    .and_then(|g| g.hit.as_ref())
                    .map(|h| h.into()),
                bingo: game
                    .as_ref()
                    .and_then(|g| g.bingo.as_ref())
                    .map(|b| b.into()),
                ..Default::default()
            });

            Json(MessageResponse {
                message: "left the game successfully".into(),
                r#type: "success".into(),
            })
        })
}

/// # Start a game
///
/// Only the creator of a game can start it.

#[openapi(tag = "Games")]
#[patch("/games/<game_id>/start")]
pub async fn start_game(
    game_id: &str,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, StartGameError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();

    games.start(game_id, &user.0).map(|g| {
        let _ = queue.send(GameEvent {
            game_id: game_id.into(),
            event: "change_state".into(),
            state: Some(g.state),
            players: Some(g.players.iter().map(|p| p.into()).collect::<Vec<_>>()),
            bingo: g.bingo.as_ref().map(|b| b.into()),
            ..Default::default()
        });

        Json(MessageResponse {
            message: "started game".into(),
            r#type: "success".into(),
        })
    })
}

/// # Stop a game
///
/// Only the creator of a game can stop it.

#[openapi(tag = "Games")]
#[patch("/games/<game_id>/stop")]
pub async fn stop_game(
    game_id: &str,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, StopGameError> {
    serv.game_service()
        .lock()
        .stop(game_id, Some(&user.0))
        .map(|g| {
            let _ = queue.send(GameEvent {
                game_id: game_id.into(),
                event: "change_state".into(),
                state: Some(GameState::Open),
                players: Some(g.players.iter().map(|p| p.into()).collect::<Vec<_>>()),
                ..Default::default()
            });

            Json(MessageResponse {
                message: "stopped game".into(),
                r#type: "success".into(),
            })
        })
}

/// # Delete a game
///
/// Only the creator of a game can delete it, no matter if it is running or not. All players will be removed from the game.

#[openapi(tag = "Games")]
#[delete("/games/<game_id>")]
pub fn delete_game(
    game_id: &str,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    game_event_queue: &State<Sender<GameEvent>>,
    global_event_queue: &State<Sender<GlobalEvent>>,
) -> Result<Json<MessageResponse>, StopGameError> {
    serv.game_service()
        .lock()
        .delete(game_id, &user.0)
        .map(|game| {
            let _ = game_event_queue.send(GameEvent {
                game_id: game_id.into(),
                event: "delete".into(),
                ..Default::default()
            });

            if game.mode == GameMode::Public {
                let _ = global_event_queue.send(GlobalEvent::RemoveGame(game_id.into()));
            }

            Json(MessageResponse {
                message: "deleted game".into(),
                r#type: "success".into(),
            })
        })
}

/// # Get all info about a certain game
///
/// Retrieve all known info about a specific game.
/// The info here is currently identical with what you get with GET /games, but that might change later.

#[openapi(tag = "Games")]
#[get("/games/<game_id>")]
pub fn get_game(
    game_id: &str,
    user: Option<UserAuthenticator>,
    serv: &State<ServiceStore>,
) -> Result<Json<GamePayload>, GetGameError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();

    match games.get(game_id, user.map(|u| u.0).as_ref()) {
        Some(g) => Ok(Json((&g).into())),
        None => Err(GetGameError {
            message: "game id not found".into(),
            http_status_code: 404,
        }),
    }
}

/// # Subscribe to game events
///
/// All events that affect the game will be distributed via this event stream (Server-Side Events) in real-time.
/// The following table lists all the possible payloads that are provided as JSON:
///
/// <table>
///   <thead>
///     <th>Event Name</th>
///     <th>Key</th>
///     <th>Description</th>
///   </thead>
///   <tbody>
///     <tr>
///       <th rowSpan="6">change_state</th>
///     </tr>
///     <tr>
///       <td>hit</td>
///       <td>this field is set if the hit is flipped up, mostly when entering GameState.Confirming state</td>
///     </tr>
///     <tr>
///       <td>last_scored</td>
///       <td>this field is set when someone wins a hit, mostly when entering GameState.Confirming state</td>
///     </tr>
///     <tr>
///       <td>players</td>
///       <td>Array of player objects in the game</td>
///     </tr>
///     <tr>
///       <td>state</td>
///       <td>a state as specified within the GameState enum</td>
///     </tr>
///     <tr>
///       <td>winner</td>
///       <td>this field is set when a player wins the game, e.g. after someone claims a hit or guesses correctly</td>
///     </tr>
///     <tr>
///       <th rowSpan="3">claim</th>
///     </tr>
///     <tr>
///       <td>hit</td>
///       <td>the HitPayload that was just claimed</td>
///     </tr>
///     <tr>
///       <td>players</td>
///       <td>Array of players who claimed a hit</td>
///     </tr>
///     <tr>
///       <td>bingo</td>
///       <td></td>
///       <td>only sent in bingo games whenever anything changes. Contains the keys bingo, hit, players, state and winner</td>
///     </tr>
///     <tr>
///       <td>delete</td>
///       <td></td>
///       <td>sent when the creator deleted the game, doesn't contain any keys</td>
///     </tr>
///     <tr>
///       <td>guess</td>
///       <td>players</td>
///       <td>Array of players who last updated their guess</td>
///     </tr>
///     <tr>
///       <td>join</td>
///       <td>players</td>
///       <td>Array of player objects who joined the game</td>
///     </tr>
///     <tr>
///       <td>leave</td>
///       <td>players</td>
///       <td>Array of player objects who left the game</td>
///     </tr>
///     <tr>
///       <td>rename</td>
///       <td>players</td>
///       <td>Array of player objects who changed their name</td>
///     </tr>
///     <tr>
///       <th rowSpan="3">skip</th>
///     </tr>
///     <tr>
///       <td>hit</td>
///       <td>the HitPayload that was just skipped</td>
///     </tr>
///     <tr>
///       <td>players</td>
///       <td>Array of players who skipped a hit</td>
///     </tr>
///     <tr>
///       <td>update</td>
///       <td>settings</td>
///       <td>GameSettingsPayload with the updated game settings</td>
///     </tr>
///   </tbody>
/// </table>

#[openapi(tag = "Games")]
#[get("/games/<game_id>/events")]
pub async fn events(
    game_id: String,
    queue: &State<Sender<GameEvent>>,
    mut end: Shutdown,
) -> EventStream<impl Stream<Item = Event>> {
    let mut rx = queue.subscribe();
    EventStream! {
        loop {
            let msg = select! {
                msg = rx.recv() => match msg {
                    Ok(msg) => msg,
                    Err(RecvError::Closed) => break,
                    Err(RecvError::Lagged(_)) => continue,
                },
                _ = &mut end => break,
            };

            if msg.game_id == game_id {
                yield Event::json(&msg).event(msg.event);
            }
        }
    }
}

/// the maximum amount of bytes sent for a single range request. Clients will request the remaining bytes on their own.
const MAX_RANGE_LENGTH: u64 = 1024 * 1024;

/// the range of bytes a client requested, if any. Only single ranges are supported, everything else will be ignored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ByteRange {
    Full,
    From(u64, Option<u64>),
    Last(u64),
}

impl ByteRange {
    fn parse(header: Option<&str>) -> Self {
        let Some((start, end)) = header
            .and_then(|h| h.trim().strip_prefix("bytes="))
            .and_then(|h| h.split_once('-'))
        else {
            return Self::Full;
        };

        match (start.parse::<u64>(), end.parse::<u64>()) {
            (Ok(start), Ok(end)) if start <= end => Self::From(start, Some(end)),
            (Ok(start), Err(_)) if end.is_empty() => Self::From(start, None),
            (Err(_), Ok(last)) if start.is_empty() => Self::Last(last),
            _ => Self::Full,
        }
    }

    /// get the first and last byte to send, or nothing if the range is outside of the file
    fn resolve(&self, size: u64) -> Option<(u64, u64)> {
        let (start, end) = match *self {
            Self::Full => (0, u64::MAX),
            Self::From(start, end) => (start, end.unwrap_or(u64::MAX)),
            Self::Last(0) => return None,
            Self::Last(last) => (size.saturating_sub(last), u64::MAX),
        };

        (start < size).then(|| {
            (
                start,
                end.min(size - 1)
                    .min(start.saturating_add(MAX_RANGE_LENGTH - 1)),
            )
        })
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for ByteRange {
    type Error = std::convert::Infallible;

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        Outcome::Success(Self::parse(req.headers().get_one("Range")))
    }
}

impl OpenApiFromRequest<'_> for ByteRange {
    fn from_request_input(
        _gen: &mut OpenApiGenerator,
        _name: String,
        _required: bool,
    ) -> rocket_okapi::Result<RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

/// An audio file with support for range requests, which Safari requires to play any audio at all
pub enum AudioFile {
    Full(NamedFile),
    Partial {
        data: Vec<u8>,
        start: u64,
        size: u64,
    },
    OutOfRange(u64),
}

impl AudioFile {
    async fn open(path: &Path, range: ByteRange) -> std::io::Result<Self> {
        if range == ByteRange::Full {
            return NamedFile::open(path).await.map(Self::Full);
        }

        let mut file = File::open(path).await?;
        let size = file.metadata().await?.len();
        let Some((start, end)) = range.resolve(size) else {
            return Ok(Self::OutOfRange(size));
        };
        let mut data = vec![0; (end - start + 1) as usize];

        file.seek(SeekFrom::Start(start)).await?;
        file.read_exact(&mut data).await?;

        Ok(Self::Partial { data, start, size })
    }
}

impl<'r> Responder<'r, 'static> for AudioFile {
    fn respond_to(self, req: &'r Request<'_>) -> response::Result<'static> {
        match self {
            Self::Full(file) => Response::build_from(file.respond_to(req)?)
                .raw_header("Accept-Ranges", "bytes")
                .ok(),
            Self::Partial { data, start, size } => Response::build()
                .status(Status::PartialContent)
                .header(ContentType::new("audio", "mpeg"))
                .raw_header("Accept-Ranges", "bytes")
                .raw_header(
                    "Content-Range",
                    format!(
                        "bytes {start}-{end}/{size}",
                        end = start + data.len() as u64 - 1
                    ),
                )
                .sized_body(data.len(), Cursor::new(data))
                .ok(),
            Self::OutOfRange(size) => Response::build()
                .status(Status::RangeNotSatisfiable)
                .raw_header("Content-Range", format!("bytes */{size}"))
                .ok(),
        }
    }
}

impl OpenApiResponderInner for AudioFile {
    fn responses(generator: &mut OpenApiGenerator) -> Result<Responses, OpenApiError> {
        NamedFile::responses(generator)
    }
}

/// # Get the audio file for a revealed hit
///
/// Retrieve the audio file for a specific revealed hit in a game.
/// The audio files are trimmed (see FullHitPayload.playback_offset) and come in MP3 format.
/// If no hit_id is specified, the last revealed hit will be fetched.
/// You can provide any hit_id of a hit that is currently in a player's possession to fetch that one instead.

#[openapi(tag = "Games")]
#[get("/games/<game_id>/hit/<hit_id..>")]
pub async fn hit(
    game_id: &str,
    hit_id: PathBuf,
    range: ByteRange,
    serv: &State<ServiceStore>,
) -> Result<AudioFile, HitError> {
    let hit = serv.game_service().lock().get_hit(
        game_id,
        hit_id.to_str().and_then(|h| Uuid::parse_str(h).ok()),
    );

    if let Ok(hit) = hit {
        return AudioFile::open(&hit.file(), range).await.or(Err(HitError {
            message: "hit file couldn't be found".into(),
            http_status_code: 404,
        }));
    }

    Err(hit.err().unwrap())
}

/// # Guess a slot
///
/// When in GameState.Guessing or GameState.Intercepting, guess a slot that the player wants to place their bet in.
/// If its not the player's turn, you can leave the slot's id empty to don't step in.
/// By default the authenticated user will guess their slot.
/// When in a local game, the creator can guess for any virtual player by specifying the player id here.

#[openapi(tag = "Games")]
#[post(
    "/games/<game_id>/guess/<player_id..>",
    format = "json",
    data = "<slot>"
)]
pub fn guess_slot(
    game_id: &str,
    player_id: PathBuf,
    slot: Json<SlotPayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, GuessSlotError> {
    let player_id = player_id.to_str().and_then(|p| Uuid::parse_str(p).ok());
    let state = serv
        .game_service()
        .lock()
        .get(game_id, Some(&user.0))
        .map(|g| g.state)
        .unwrap_or(GameState::Guessing);
    let game = serv
        .game_service()
        .lock()
        .guess(game_id, &user.0, slot.id, player_id);

    game.map(|mut game| {
        let _ = queue.send(GameEvent {
            game_id: game_id.into(),
            event: "guess".into(),
            players: game
                .players
                .iter()
                .find(|p| p.id == player_id.unwrap_or(user.0.id))
                .map(|p| vec![p.into()]),
            ..Default::default()
        });

        if state != game.state {
            let last_scored = game.last_scored.clone();
            let hit = game.hits_remaining.front().cloned();
            let winner = serv.game_service().lock().get_winner(&game);

            if winner.is_some() {
                game = serv.game_service().lock().stop(&game.id, None).unwrap();
            }

            let _ = queue.send(GameEvent {
                game_id: game_id.into(),
                event: "change_state".into(),
                state: Some(game.state),
                players: Some(game.players.iter().map(|p| p.into()).collect::<Vec<_>>()),
                hit: hit.and_then(|h| {
                    if game.state == GameState::Intercepting {
                        None
                    } else {
                        Some((&h).into())
                    }
                }),
                last_scored: last_scored.map(|p| (&p).into()),
                winner: winner.as_ref().map(|p| p.into()),
                ..Default::default()
            });
        }

        Json(MessageResponse {
            message: "guess submitted successfully".into(),
            r#type: "success".into(),
        })
    })
}

/// # Confirm a guess
///
/// After guessing a song, confirm wether the guessing player needs to get a token for their guess.

#[openapi(tag = "Games")]
#[post("/games/<game_id>/confirm", format = "json", data = "<confirmation>")]
pub fn confirm_slot(
    game_id: &str,
    confirmation: Json<ConfirmationPayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, ConfirmSlotError> {
    serv.game_service()
        .lock()
        .confirm(game_id, &user.0, confirmation.confirm)
        .map(|game| {
            let _ = queue.send(GameEvent {
                game_id: game_id.into(),
                event: "change_state".into(),
                state: Some(game.state),
                players: Some(game.players.iter().map(|p| p.into()).collect::<Vec<_>>()),
                ..Default::default()
            });

            Json(MessageResponse {
                message: "confirmation received".into(),
                r#type: "success".into(),
            })
        })
}

/// # Skip a hit
///
/// Skip the current hit for the authenticated user.
/// When in a local game, the creator can skip a hit for any virtual player by specifying the player id.

#[openapi(tag = "Games")]
#[post("/games/<game_id>/skip/<player_id..>")]
pub fn skip_hit(
    game_id: &str,
    player_id: PathBuf,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, SkipHitError> {
    let player_id = player_id.to_str().and_then(|p| Uuid::parse_str(p).ok());
    serv.game_service()
        .lock()
        .skip(game_id, &user.0, player_id)
        .map(|(game, hit)| {
            let _ = queue.send(GameEvent {
                game_id: game_id.into(),
                event: "skip".into(),
                players: game
                    .players
                    .iter()
                    .find(|p| p.id == player_id.unwrap_or(user.0.id))
                    .map(|p| vec![p.into()]),
                hit: Some((&hit).into()),
                ..Default::default()
            });

            Json(MessageResponse {
                message: "skipped successfully".into(),
                r#type: "success".into(),
            })
        })
}

/// # Claim a hit
///
/// Claim a hit for the authenticated user.
/// When in a local game, the crator can claim a hit for a virtual player by specifying the player id.

#[openapi(tag = "Games")]
#[post("/games/<game_id>/claim/<player_id..>")]
pub fn claim_hit(
    game_id: &str,
    player_id: PathBuf,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, ClaimHitError> {
    let player_id = player_id.to_str().and_then(|p| Uuid::parse_str(p).ok());
    let res = serv
        .game_service()
        .lock()
        .claim(game_id, &user.0, player_id);

    res.map(|(mut game, hit)| {
        let _ = queue.send(GameEvent {
            game_id: game_id.into(),
            event: "claim".into(),
            players: game
                .players
                .iter()
                .find(|p| p.id == player_id.unwrap_or(user.0.id))
                .map(|p| vec![p.into()]),
            hit: Some((&hit).into()),
            ..Default::default()
        });

        let winner = serv.game_service().lock().get_winner(&game);

        if winner.is_some() {
            game = serv.game_service().lock().stop(game_id, None).unwrap();

            let _ = queue.send(GameEvent {
                game_id: game_id.into(),
                event: "change_state".into(),
                state: Some(game.state),
                players: Some(game.players.iter().map(|p| p.into()).collect::<Vec<_>>()),
                winner: winner.as_ref().map(|p| p.into()),
                ..Default::default()
            });
        }

        Json(MessageResponse {
            message: "claimed hit successfully".into(),
            r#type: "success".into(),
        })
    })
}

/// # Update a game
///
/// A game's settings can be updated by the creator while it isn't running.

#[openapi(tag = "Games")]
#[patch("/games/<game_id>/update", format = "json", data = "<settings>")]
pub fn update_game(
    game_id: &str,
    settings: Json<GameSettingsPayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, UpdateGameError> {
    serv.game_service()
        .lock()
        .update(game_id, &user.0, &settings)
        .map(|game| {
            let _ = queue.send(GameEvent {
                game_id: game_id.into(),
                event: "update".into(),
                settings: Some(GameSettingsPayload {
                    hit_duration: Some(game.hit_duration),
                    // the name might have been cleaned up
                    creator_name: game
                        .players
                        .iter()
                        .find(|p| p.creator)
                        .map(|p| p.name.clone()),
                    ..settings.into()
                }),
                ..Default::default()
            });

            Json(MessageResponse {
                message: "game updated successfully".into(),
                r#type: "success".into(),
            })
        })
}

/// Inform all players about the current state of a bingo game, and stop the game if there is a winner.
fn publish_bingo(
    games: &GameService,
    queue: &Sender<GameEvent>,
    game: &Game,
    winner: Option<Uuid>,
) {
    let stopped = winner.and_then(|_| games.stop(&game.id, None).ok());
    let current = stopped.as_ref().unwrap_or(game);

    let _ = queue.send(GameEvent {
        game_id: game.id.clone(),
        event: "bingo".into(),
        state: Some(current.state),
        players: Some(current.players.iter().map(|p| p.into()).collect::<Vec<_>>()),
        hit: game.hit.as_ref().map(|h| h.into()),
        winner: winner
            .and_then(|id| game.players.iter().find(|p| p.id == id))
            .map(|p| p.into()),
        // the final cards are still interesting after the game ended
        bingo: game.bingo.as_ref().map(|b| b.into()),
        ..Default::default()
    });
}

fn bingo_response(message: &str) -> Json<MessageResponse> {
    Json(MessageResponse {
        message: message.into(),
        r#type: "success".into(),
    })
}

/// # Spin the disco ball
///
/// Starts a new round in a bingo game by drawing a random category.
/// Only the DJ of the round (the player with turn_player set) or the creator of the game can do this.
/// The hit will be revealed as soon as everyone submitted an answer or the time (hit_duration) is up. There is no time limit in local games.

#[openapi(tag = "Bingo")]
#[post("/games/<game_id>/bingo/spin")]
pub async fn bingo_spin(
    game_id: &str,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let game = games.bingo_spin(game_id, &user.0)?;

    publish_bingo(&games, queue, &game, None);

    drop(games);

    if let Some(deadline) = game.bingo.as_ref().and_then(|b| b.deadline) {
        let queue = queue.inner().clone();

        rocket::tokio::spawn(async move {
            sleep_until((deadline + ANSWER_GRACE).into()).await;

            let games = game_svc.lock();

            if let Some(game) = games.bingo_timeout(&game.id, deadline) {
                publish_bingo(&games, &queue, &game, None);
            }
        });
    }

    Ok(bingo_response("round started"))
}

/// # Skip the current hit in a bingo game
///
/// Play a different hit, e.g. if the current one cannot be played. The disco ball needs to be spun again afterwards.
/// Only the DJ or the creator of the game can do this.

#[openapi(tag = "Bingo")]
#[post("/games/<game_id>/bingo/skip")]
pub fn bingo_skip(
    game_id: &str,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let game = games.bingo_skip(game_id, &user.0)?;

    publish_bingo(&games, queue, &game, None);

    Ok(bingo_response("skipped successfully"))
}

/// # Submit an answer in a bingo game
///
/// Every player can submit one answer per round. See BingoCategory for the possible answers.
/// When in a local game, the creator can answer for any virtual player by specifying the player id.

#[openapi(tag = "Bingo")]
#[post(
    "/games/<game_id>/bingo/answer/<player_id..>",
    format = "json",
    data = "<answer>"
)]
pub fn bingo_answer(
    game_id: &str,
    player_id: PathBuf,
    answer: Json<BingoAnswerPayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let player_id = player_id.to_str().and_then(|p| Uuid::parse_str(p).ok());
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let game = games.bingo_answer(game_id, &user.0, player_id, answer.into_inner().answer)?;

    publish_bingo(&games, queue, &game, None);

    Ok(bingo_response("answer submitted successfully"))
}

/// # Cross out a box
///
/// Everyone who submitted the correct answer can cross out one box of the current category.
/// When in a local game, the creator can do this for any virtual player by specifying the player id.

#[openapi(tag = "Bingo")]
#[post(
    "/games/<game_id>/bingo/mark/<player_id..>",
    format = "json",
    data = "<mark>"
)]
pub fn bingo_mark(
    game_id: &str,
    player_id: PathBuf,
    mark: Json<BingoMarkPayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let player_id = player_id.to_str().and_then(|p| Uuid::parse_str(p).ok());
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let (game, winner) = games.bingo_mark(game_id, &user.0, player_id, mark.cell)?;

    publish_bingo(&games, queue, &game, winner);

    Ok(bingo_response("box crossed out"))
}

/// # Remove a cross from the card of an opponent
///
/// Players who guess the exact year in the Within3Years category can remove one cross from the card of an opponent.
/// When in a local game, the creator can do this for any virtual player by specifying the player id.

#[openapi(tag = "Bingo")]
#[post(
    "/games/<game_id>/bingo/erase/<player_id..>",
    format = "json",
    data = "<erase>"
)]
pub fn bingo_erase(
    game_id: &str,
    player_id: PathBuf,
    erase: Json<BingoErasePayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let player_id = player_id.to_str().and_then(|p| Uuid::parse_str(p).ok());
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let (game, winner) = games.bingo_erase(
        game_id,
        &user.0,
        player_id,
        erase.target.as_ref().map(|t| (t.player, t.cell)),
    )?;

    publish_bingo(&games, queue, &game, winner);

    Ok(bingo_response("decision submitted successfully"))
}

/// # Overrule an answer
///
/// The creator of the game can overrule the decision of the server for titles and artists.

#[openapi(tag = "Bingo")]
#[post("/games/<game_id>/bingo/judge", format = "json", data = "<decision>")]
pub fn bingo_judge(
    game_id: &str,
    decision: Json<BingoJudgePayload>,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let game = games.bingo_judge(game_id, &user.0, &decision)?;

    publish_bingo(&games, queue, &game, None);

    Ok(bingo_response("decision submitted successfully"))
}

/// # Finish the current round
///
/// Continue with the next round, or end the game if there is a winner. Only the DJ or the creator of the game can do this.
/// This isn't possible as long as somebody still needs to cross out a box or to remove a cross, see POST /games/game_id/bingo/continue.

#[openapi(tag = "Bingo")]
#[post("/games/<game_id>/bingo/next")]
pub fn bingo_next(
    game_id: &str,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let (game, winner) = games.bingo_next(game_id, &user.0)?;

    publish_bingo(&games, queue, &game, winner);

    Ok(bingo_response("round finished"))
}

/// # Continue without waiting for undecided players
///
/// Finish the current round even though somebody still needs to cross out a box or to remove a cross, e.g. because they are inactive.
/// The creator of the game can do this at any time. For everyone else, this counts as a vote, which is possible after 20 seconds.
/// The round is finished as soon as more than half of the players who aren't waited for voted for it.
/// Players who didn't cross out their box yet will have one picked for them.

#[openapi(tag = "Bingo")]
#[post("/games/<game_id>/bingo/continue")]
pub fn bingo_continue(
    game_id: &str,
    user: UserAuthenticator,
    serv: &State<ServiceStore>,
    queue: &State<Sender<GameEvent>>,
) -> Result<Json<MessageResponse>, BingoError> {
    let game_svc = serv.game_service();
    let games = game_svc.lock();
    let (game, winner) = games.bingo_continue(game_id, &user.0)?;

    publish_bingo(&games, queue, &game, winner);

    Ok(bingo_response("submitted successfully"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ranges() {
        let resolve = |h: &str| ByteRange::parse(Some(h)).resolve(1000);

        assert_eq!(ByteRange::parse(None), ByteRange::Full);
        assert_eq!(ByteRange::parse(Some("bytes=5-1")), ByteRange::Full);
        assert_eq!(ByteRange::parse(Some("bytes=0-1,4-5")), ByteRange::Full);
        assert_eq!(resolve("bytes=0-1"), Some((0, 1)));
        assert_eq!(resolve("bytes=0-"), Some((0, 999)));
        assert_eq!(resolve("bytes=990-2000"), Some((990, 999)));
        assert_eq!(resolve("bytes=-10"), Some((990, 999)));
        assert_eq!(resolve("bytes=-0"), None);
        assert_eq!(resolve("bytes=1000-"), None);
        assert_eq!(
            ByteRange::parse(Some("bytes=0-")).resolve(u64::MAX),
            Some((0, MAX_RANGE_LENGTH - 1))
        );
    }
}
