use crate::{
    GlobalEvent, HitsterConfig,
    services::{HitService, ServiceHandle, ServiceStore},
    youtube_gate::{YouTubeGate, is_blocked},
};
use async_process::Command;
use hitster_core::{Hit, HitId, HitIssue, HitIssueType, HitsterData, Pack, is_valid_yt_id};
use rocket::{
    Orbit, Rocket,
    fairing::{Fairing, Info, Kind},
    tokio::sync::{
        Mutex, Semaphore,
        broadcast::{Sender, channel, error::RecvError},
    },
};
use rocket_db_pools::Database;
use rocket_okapi::okapi::schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::FromRow;
use std::{
    collections::{HashMap, HashSet},
    convert::From,
    env,
    fs::{create_dir_all, read_dir, remove_file, rename},
    path::Path,
    sync::{Arc, OnceLock},
    time::Duration as StdDuration,
};
#[cfg(feature = "yt_dl")]
use time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(FromRow)]
struct PackRow {
    name: String,
    id: Uuid,
    last_modified: OffsetDateTime,
}

#[derive(FromRow)]
struct HitRow {
    id: Uuid,
    title: String,
    artist: String,
    yt_id: String,
    belongs_to: String,
    year: u32,
    playback_offset: u16,
    last_modified: OffsetDateTime,
    downloaded: bool,
}

#[derive(FromRow)]
struct HitPackRow {
    hit_id: Uuid,
    pack_id: Uuid,
}

/// a hit metadata relevant in a game

#[derive(Clone, Eq, PartialEq, Debug, Serialize, JsonSchema)]
pub struct HitPayload {
    /// artist of the song
    pub artist: String,
    /// title of the song
    pub title: String,
    /// any movie, musical or whatever the song is known for
    pub belongs_to: String,
    /// the year the song was released in
    pub year: u32,
    /// the packs the song lives in
    pub packs: Vec<Uuid>,
    /// the unique hit id
    pub id: Uuid,
    /// whether the hit has been downloaded
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloaded: Option<bool>,
    /// any issues reported for the hit
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issues: Option<Vec<HitIssue>>,
}

impl From<&Hit> for HitPayload {
    fn from(hit: &Hit) -> Self {
        Self {
            artist: hit.artist.clone(),
            title: hit.title.clone(),
            belongs_to: hit.belongs_to.clone(),
            year: hit.year,
            packs: hit.packs.clone(),
            id: hit.id,
            downloaded: None,
            issues: None,
        }
    }
}

/// the full hit dataset as it is used within the Hits-specific endpoints

#[derive(Clone, Eq, PartialEq, Debug, Serialize, JsonSchema, Deserialize)]
pub struct FullHitPayload {
    /// artist of the song
    pub artist: String,
    /// title of the song
    pub title: String,
    /// any movie, musical or whatever the song is known for
    pub belongs_to: String,
    /// the year the song was released in
    pub year: u32,
    /// the packs the song lives in
    pub packs: Vec<Uuid>,
    /// the YouTube video time offset at which the song starts playing
    pub playback_offset: u16,
    /// the unique hit id
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Uuid>,
    /// the YouTube video ID
    pub yt_id: String,
    /// whether the hit has been downloaded
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloaded: Option<bool>,
    /// any issues reported for the hit
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issues: Option<Vec<HitIssue>>,
}

impl From<&Hit> for FullHitPayload {
    fn from(hit: &Hit) -> Self {
        Self {
            artist: hit.artist.clone(),
            title: hit.title.clone(),
            belongs_to: hit.belongs_to.clone(),
            year: hit.year,
            packs: hit.packs.clone(),
            id: Some(hit.id),
            yt_id: hit.yt_id.clone(),
            playback_offset: hit.playback_offset,
            downloaded: None,
            issues: None,
        }
    }
}

#[derive(Copy, Clone, Deserialize, Eq, JsonSchema, PartialEq, FromFormField, Debug)]
#[serde(rename_all = "snake_case")]
pub enum HitQueryPart {
    #[field(value = "issues")]
    Issues,
    #[field(value = "downloaded")]
    Downloaded,
}

pub fn get_hitster_data() -> &'static HitsterData {
    static DATA: OnceLock<HitsterData> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_yaml_ng::from_str::<HitsterData>(include_str!("../../etc/hits.yml")).unwrap()
    })
}

#[derive(Copy, Clone, Deserialize, Eq, JsonSchema, PartialEq, FromFormField)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    #[field(value = "ascending")]
    Ascending,
    #[field(value = "descending")]
    Descending,
}

/// sorting criteria for searching hits

#[derive(Clone, Deserialize, JsonSchema, FromFormField, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    #[field(value = "title")]
    Title,
    #[field(value = "artist")]
    Artist,
    #[field(value = "year")]
    Year,
    #[field(value = "belongs_to")]
    BelongsTo,
}

/// optional filters for searching hits

#[derive(Copy, Clone, Deserialize, Eq, JsonSchema, PartialEq, FromFormField, Debug)]
#[serde(rename_all = "snake_case")]
pub enum HitSearchFilter {
    #[field(value = "has_issues")]
    HasIssues,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HitSearchPack {
    Unpacked,
    Pack(Uuid),
}

impl<'de> Deserialize<'de> for HitSearchPack {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;

        if value.is_empty() {
            Ok(Self::Unpacked)
        } else {
            Uuid::parse_str(&value)
                .map(Self::Pack)
                .map_err(serde::de::Error::custom)
        }
    }
}

#[rocket::async_trait]
impl<'v> rocket::form::FromFormField<'v> for HitSearchPack {
    fn from_value(field: rocket::form::ValueField<'v>) -> rocket::form::Result<'v, Self> {
        if field.value.is_empty() {
            Ok(Self::Unpacked)
        } else {
            Ok(Uuid::parse_str(field.value)
                .map(Self::Pack)
                .map_err(|_| rocket::form::Error::validation("invalid pack id"))?)
        }
    }
}

/// a search query for searching hits

#[derive(Deserialize, JsonSchema, FromForm)]
pub struct HitSearchQuery {
    /// The sorting criteria that determine the order of returned hits. Earlier criteria have priority.
    pub sort_by: Option<Vec<SortBy>>,
    /// wether to sort in ascending or descending order
    pub sort_direction: Option<SortDirection>,
    /// a text to search for in title, artist and belongs to fields. fuzzy search is applied so the result might not be 100% accurate on purpose.
    pub query: Option<String>,
    /// the packs that you want to limit the search to, hits need to be in at least one of them. Use `packs=` to search only hits without any pack.
    #[schemars(with = "Option<Vec<String>>")]
    pub packs: Option<Vec<HitSearchPack>>,
    /// the start of the pagination (default 1)
    pub start: Option<usize>,
    /// amount of search results you want to get
    pub amount: Option<usize>,
    /// optional parts to include in the response
    pub parts: Option<Vec<HitQueryPart>>,
    /// optional filters to apply before pagination
    pub filters: Option<Vec<HitSearchFilter>>,
    /// only return hits with a title that contains this text, ignoring case and accents
    pub title: Option<String>,
    /// only return hits with an artist that contains this text, ignoring case and accents
    pub artist: Option<String>,
    /// only return hits with a belongs to field that contains this text, ignoring case and accents
    pub belongs_to: Option<String>,
    /// only return hits that were released in this year or later
    pub year_from: Option<u32>,
    /// only return hits that were released in this year or earlier
    pub year_to: Option<u32>,
}

#[derive(Deserialize, JsonSchema, FromForm)]
pub struct ExportHitsQuery {
    /// a text to search for in title, artist and belongs to fields. fuzzy search is applied so the result might not be 100% accurate on purpose.
    pub query: Option<String>,
    /// the packs that you want to limit the export to, hits need to be in at least one of them. Use `pack=` to export only hits without any pack.
    #[schemars(with = "Option<Vec<String>>")]
    pub pack: Option<Vec<HitSearchPack>>,
    /// only return hits with a title that contains this text, ignoring case and accents
    pub title: Option<String>,
    /// only return hits with an artist that contains this text, ignoring case and accents
    pub artist: Option<String>,
    /// only return hits with a belongs to field that contains this text, ignoring case and accents
    pub belongs_to: Option<String>,
    /// only return hits that were released in this year or later
    pub year_from: Option<u32>,
    /// only return hits that were released in this year or earlier
    pub year_to: Option<u32>,
}

impl Default for HitSearchQuery {
    fn default() -> Self {
        Self {
            sort_by: Some(vec![SortBy::Title]),
            sort_direction: Some(SortDirection::Ascending),
            query: Some(String::from("")),
            packs: Some(vec![]),
            start: Some(1),
            amount: Some(50),
            parts: None,
            filters: None,
            title: None,
            artist: None,
            belongs_to: None,
            year_from: None,
            year_to: None,
        }
    }
}

#[derive(Deserialize, JsonSchema, FromForm)]
pub struct HitPartsQuery {
    /// optional parts to include in the response
    pub parts: Option<Vec<HitQueryPart>>,
}

/// how many hits are downloaded at the same time, see DOWNLOAD_CONCURRENCY
const DEFAULT_DOWNLOAD_CONCURRENCY: usize = 4;
/// how often to try downloading a hit until giving up
#[cfg(feature = "yt_dl")]
const DOWNLOAD_ATTEMPTS: u64 = 3;
/// how often to try downloading hits again that failed before
const RETRY_INTERVAL: StdDuration = StdDuration::from_hours(24);
/// stuck downloads must not block a download slot forever
const DOWNLOAD_TIMEOUT: StdDuration = StdDuration::from_secs(5 * 60);
/// size in bytes, equals less than a second of audio
const MIN_HIT_SIZE: u64 = 4096;
const PROCESSING_TIMEOUT: StdDuration = StdDuration::from_secs(10 * 60);

/// read a positive number from an environment variable
fn env_number(name: &str) -> Option<usize> {
    env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|v| *v > 0)
}

/// run a command and return its error output if it failed
async fn run_command(command: &mut Command, timeout: StdDuration) -> Result<(), String> {
    match rocket::tokio::time::timeout(timeout, command.kill_on_drop(true).output()).await {
        Ok(Ok(output)) if output.status.success() => Ok(()),
        Ok(Ok(output)) => Err(String::from_utf8_lossy(&output.stderr).into_owned()),
        Ok(Err(err)) => Err(format!("the command couldn't be started: {err}")),
        Err(_) => Err("the command took too long".to_string()),
    }
}

/// download the audio of a hit without any further processing
#[cfg(feature = "native_dl")]
async fn download_native(hit: &Hit, in_file: &Path) -> Result<(), String> {
    use filesize::PathExt;
    use rusty_ytdl::{Video, VideoOptions, VideoQuality, VideoSearchOptions};

    let options = VideoOptions {
        quality: VideoQuality::HighestAudio,
        filter: VideoSearchOptions::Audio,
        ..Default::default()
    };
    let video =
        Video::new_with_options(hit.yt_id.as_str(), options).map_err(|err| err.to_string())?;

    rocket::tokio::time::timeout(DOWNLOAD_TIMEOUT, video.download(in_file))
        .await
        .map_err(|_| "the download took too long".to_string())?
        .map_err(|err| err.to_string())?;

    if in_file.size_on_disk().unwrap_or(0) == 0 {
        return Err("the downloaded file is empty".to_string());
    }

    Ok(())
}

#[cfg(feature = "yt_dl")]
async fn try_download_yt_dlp(hit: &Hit, in_file: &Path) -> Result<(), String> {
    run_command(
        Command::new("yt-dlp")
            .args(["-f", "bestaudio[ext=m4a]/bestaudio"])
            .arg("-o")
            .arg(in_file)
            .args(["--extractor-args", "youtube:player-client=default,mweb"])
            .args(["--concurrent-fragments", "4"])
            .args(["--socket-timeout", "20"])
            // the file gets converted anyway, so there is no need to clean up the container first
            .args(["--fixup", "never"])
            .args(["--no-playlist", "--no-progress"])
            .arg(format!("https://www.youtube.com/watch?v={}", hit.yt_id)),
        DOWNLOAD_TIMEOUT,
    )
    .await
}

/// download the audio of a hit without any further processing
///
/// YouTube randomly rejects downloads, but usually accepts them when trying again.
#[cfg(feature = "yt_dl")]
async fn download_yt_dlp(hit: &Hit, in_file: &Path) -> Result<(), String> {
    let mut res = try_download_yt_dlp(hit, in_file).await;

    for attempt in 1..DOWNLOAD_ATTEMPTS {
        match res.as_ref() {
            Err(err) if !is_unavailable(err) && !is_blocked(err) => {
                rocket::tokio::time::sleep(StdDuration::from_secs(2 * attempt)).await;
                res = try_download_yt_dlp(hit, in_file).await;
            }
            _ => break,
        }
    }

    res
}

/// normalize the volume of a hit and convert it into an MP3 file
async fn process_hit(hit: &Hit, in_file: &Path) -> Result<(), String> {
    // don't leave any incomplete files behind which would be mistaken for finished ones
    let tmp_file = in_file.with_extension("tmp.mp3");
    // seeking within the input is a lot faster than decoding and dropping everything before the
    // offset, and makes sure that only audible parts are considered when normalizing
    let mut input_options = format!("-ss {}", hit.playback_offset);

    if let Some(length) = env_number("HIT_MAX_LENGTH") {
        input_options.push_str(&format!(" -t {length}"));
    }

    let mut res = run_command(
        Command::new("ffmpeg-normalize")
            .arg(in_file)
            .args(["--preset", "streaming-video"])
            .args(["-ar", "44100"])
            .args(["-b:a", "128k"])
            .args(["-c:a", "libmp3lame"])
            // needs to be a single argument since the value starts with a dash
            .arg(format!("--extra-input-options={input_options}"))
            .args(["--extension", "mp3"])
            .arg("-o")
            .arg(&tmp_file)
            .args(["-f", "-sn", "-vn"]),
        PROCESSING_TIMEOUT,
    )
    .await;

    if res.is_ok() {
        // happens if the playback offset is larger than the length of the song
        let is_empty = tmp_file
            .metadata()
            .map(|m| m.len() < MIN_HIT_SIZE)
            .unwrap_or(true);

        res = if is_empty {
            Err("the converted file doesn't contain any audio".to_string())
        } else {
            rename(&tmp_file, hit.file()).map_err(|err| err.to_string())
        };
    }

    if res.is_err() {
        let _ = remove_file(&tmp_file);
    }

    res
}

/// inform all clients about the current download progress
fn publish_progress(hit_service: &ServiceHandle<HitService>, event_sender: &Sender<GlobalEvent>) {
    let hs = hit_service.lock();
    let event = GlobalEvent::ProcessHits {
        available: hs.get_hits().iter().filter(|h| h.downloaded).count(),
        downloading: hs.downloading(),
        processing: hs.processing(),
        paused: hs.paused(),
    };

    drop(hs);

    let _ = event_sender.send(event);
}

const UNAVAILABLE_ISSUE_MESSAGE: &str = "youtube video is unavailable";
const DOWNLOAD_FAILED_ISSUE_MESSAGE: &str = "hit failed to download";

#[derive(Default)]
pub struct HitDownloadService {}

/// tell everyone that YouTube started to block this server
fn publish_block(
    hit_service: &ServiceHandle<HitService>,
    event_sender: &Sender<GlobalEvent>,
    pause: StdDuration,
) {
    rocket::warn!(
        "YouTube is blocking this server. All downloads are paused, trying again in {} minutes.",
        pause.as_secs() / 60
    );
    hit_service.lock().set_paused(true);
    publish_progress(hit_service, event_sender);
}

/// whether the output of yt-dlp says that there is no point in trying again
#[cfg(feature = "yt_dl")]
fn is_unavailable(output: &str) -> bool {
    [
        "Video unavailable",
        "This video is unavailable",
        "Private video",
        "This video is private",
    ]
    .iter()
    .any(|m| output.contains(m))
}

#[cfg(feature = "yt_dl")]
async fn check_hit_availability(hit: &Hit) -> Result<bool, String> {
    let mut command = Command::new("yt-dlp");
    command
        .current_dir(env::current_dir().unwrap())
        .args(["--skip-download", "--no-warnings", "--no-progress"])
        .args(["--extractor-args", "youtube:player-client=default,mweb"])
        .arg(format!("https://www.youtube.com/watch?v={}", hit.yt_id));

    match command.output().await {
        Ok(output) => {
            if output.status.success() {
                Ok(true)
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                let combined = format!("{stderr}\n{stdout}");
                if is_unavailable(&combined) {
                    Ok(false)
                } else {
                    Err(combined)
                }
            }
        }
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(feature = "yt_dl")]
async fn ensure_yt_dlp_is_updated(update_time: &Arc<Mutex<OffsetDateTime>>) {
    let mut last_update_time = update_time.lock().await;
    let now = OffsetDateTime::now_utc();

    if *last_update_time + Duration::hours(12) >= now {
        return;
    }

    let mut command = Command::new("yt-dlp");
    command.current_dir(env::current_dir().unwrap()).arg("-U");

    let output = command.output().await;

    if let Ok(ref output_res) = output
        && !output_res.status.success()
    {
        rocket::warn!(
            "Error updating yt-dlp. error: {error}",
            error = String::from_utf8_lossy(&output_res.stderr)
        );
    } else if output.is_err() {
        rocket::warn!("error when trying to run yt-dlp. Maybe it isn't installed?");
    }

    *last_update_time = OffsetDateTime::now_utc();
}

#[cfg(all(not(feature = "yt_dl"), feature = "native_dl"))]
async fn check_hit_availability(hit: &Hit) -> Result<bool, String> {
    use rusty_ytdl::{Video, VideoError};

    let video = Video::new(hit.yt_id.as_str()).map_err(|e| e.to_string())?;

    match video.get_basic_info().await {
        Ok(_) => Ok(true),
        Err(VideoError::VideoNotFound)
        | Err(VideoError::VideoSourceNotFound)
        | Err(VideoError::VideoIsPrivate) => Ok(false),
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(all(not(feature = "yt_dl"), not(feature = "native_dl")))]
async fn check_hit_availability(_hit: &Hit) -> Result<bool, String> {
    Err("no youtube availability checker configured".to_string())
}

async fn upsert_auto_issue(
    db: &sqlx::SqlitePool,
    event_sender: &Sender<GlobalEvent>,
    hit_id: Uuid,
    message: &str,
) {
    let now = OffsetDateTime::now_utc();
    let existing = sqlx::query_scalar::<_, String>(
        "SELECT id FROM hit_issues WHERE hit_id = ? AND type = 'auto' AND message = ?",
    )
    .bind(hit_id)
    .bind(message)
    .fetch_optional(db)
    .await;

    match existing {
        Ok(Some(issue_id)) => {
            if let Err(err) = sqlx::query("UPDATE hit_issues SET last_modified = ? WHERE id = ?")
                .bind(now)
                .bind(issue_id)
                .execute(db)
                .await
            {
                rocket::warn!(
                    "Failed to update auto hit issue for {hit_id}: {err}",
                    hit_id = hit_id,
                    err = err
                );
            }
        }
        Ok(None) => {
            let new_issue = HitIssue {
                id: Uuid::new_v4(),
                hit_id,
                r#type: HitIssueType::Auto,
                message: message.to_string(),
                created_at: now,
                last_modified: now,
            };
            if let Err(err) = sqlx::query(
                "INSERT INTO hit_issues (id, hit_id, type, message, created_at, last_modified) VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(new_issue.id)
            .bind(hit_id)
            .bind("auto")
            .bind(message)
            .bind(now)
            .bind(now)
            .execute(db)
            .await
            {
                rocket::warn!(
                    "Failed to insert auto hit issue for {hit_id}: {err}",
                    hit_id = hit_id,
                    err = err
                );
            } else {
                let _ = event_sender.send(GlobalEvent::CreateHitIssue(new_issue));
            }
        }
        Err(err) => {
            rocket::warn!(
                "Failed to query hit issues for {hit_id}: {err}",
                hit_id = hit_id,
                err = err
            );
        }
    }
}

async fn clear_auto_issue(
    db: &sqlx::SqlitePool,
    event_sender: &Sender<GlobalEvent>,
    hit_id: Uuid,
    message: &str,
) {
    match sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM hit_issues WHERE hit_id = ? AND type = 'auto' AND message = ?",
    )
    .bind(hit_id)
    .bind(message)
    .fetch_all(db)
    .await
    {
        Ok(issue_ids) => {
            for issue_id in issue_ids {
                match sqlx::query("DELETE FROM hit_issues WHERE hit_id = ? AND id = ?")
                    .bind(hit_id)
                    .bind(issue_id)
                    .execute(db)
                    .await
                {
                    Ok(result) if result.rows_affected() > 0 => {
                        let _ = event_sender.send(GlobalEvent::DeleteHitIssue { hit_id, issue_id });
                    }
                    Ok(_) => {}
                    Err(err) => {
                        rocket::warn!(
                            "Failed to clear auto hit issue {issue_id} for {hit_id}: {err}",
                            issue_id = issue_id,
                            hit_id = hit_id,
                            err = err
                        );
                    }
                }
            }
        }
        Err(err) => {
            rocket::warn!(
                "Failed to query auto hit issues for {hit_id}: {err}",
                hit_id = hit_id,
                err = err
            );
        }
    }
}

async fn upsert_unavailable_issue(
    db: &sqlx::SqlitePool,
    event_sender: &Sender<GlobalEvent>,
    hit_id: Uuid,
) {
    upsert_auto_issue(db, event_sender, hit_id, UNAVAILABLE_ISSUE_MESSAGE).await;
}

async fn clear_unavailable_issue(
    db: &sqlx::SqlitePool,
    event_sender: &Sender<GlobalEvent>,
    hit_id: Uuid,
) {
    clear_auto_issue(db, event_sender, hit_id, UNAVAILABLE_ISSUE_MESSAGE).await;
}

async fn upsert_download_failed_issue(
    db: &sqlx::SqlitePool,
    event_sender: &Sender<GlobalEvent>,
    hit_id: Uuid,
) {
    upsert_auto_issue(db, event_sender, hit_id, DOWNLOAD_FAILED_ISSUE_MESSAGE).await;
}

async fn clear_download_failed_issue(
    db: &sqlx::SqlitePool,
    event_sender: &Sender<GlobalEvent>,
    hit_id: Uuid,
) {
    clear_auto_issue(db, event_sender, hit_id, DOWNLOAD_FAILED_ISSUE_MESSAGE).await;
}

#[rocket::async_trait]
impl Fairing for HitDownloadService {
    fn info(&self) -> Info {
        Info {
            name: "Download hits in background",
            kind: Kind::Liftoff,
        }
    }

    async fn on_liftoff(&self, rocket: &Rocket<Orbit>) {
        let db = HitsterConfig::fetch(rocket).unwrap().0.clone();
        let hit_service = Arc::new(rocket.state::<ServiceStore>().unwrap().hit_service());
        let dl_sender = channel::<Hit>(100000).0;
        let availability_sender = channel::<Hit>(100000).0;
        let event_sender = Arc::new(rocket.state::<Sender<GlobalEvent>>().unwrap().clone());
        #[cfg(feature = "yt_dl")]
        let yt_dlp_update_time = Arc::new(Mutex::new(OffsetDateTime::UNIX_EPOCH));
        let youtube = Arc::new(YouTubeGate::default());
        let _ = create_dir_all(Hit::download_dir().as_str());

        // subscribe right away, otherwise hits that are sent before the tasks below start would get lost
        let mut dl_receiver = dl_sender.subscribe();
        let mut availability_receiver = availability_sender.subscribe();

        hit_service.lock().set_download_sender(dl_sender.clone());
        hit_service
            .lock()
            .set_availability_sender(availability_sender.clone());

        rocket::tokio::spawn({
            let db = db.clone();
            let dl_sender = dl_sender.clone();
            let event_sender = Arc::clone(&event_sender);
            let hit_service = Arc::clone(&hit_service);
            async move {
                let paths = read_dir(Hit::download_dir()).unwrap();
                let mut files: HashSet<String> = HashSet::new();

                for p in paths.flatten() {
                    files.insert(p.file_name().into_string().unwrap());
                }

                let packs = sqlx::query_as!(
                    PackRow,
                    r#"
SELECT
    id AS "id: Uuid",
    name,
    last_modified AS "last_modified: OffsetDateTime"
FROM packs WHERE marked_for_deletion = ?"#,
                    false
                )
                .fetch_all(&db)
                .await
                .unwrap();

                for pack in packs.iter() {
                    hit_service.lock().insert_pack(Pack {
                        id: pack.id,
                        name: pack.name.clone(),
                        last_modified: pack.last_modified,
                    });
                }

                let hits = sqlx::query_as!(
                    HitRow,
                    r#"
SELECT
    id AS "id: Uuid",
    title,
    artist,
    yt_id,
    belongs_to,
    year AS "year: u32",
    playback_offset AS "playback_offset: u16",
    last_modified AS "last_modified: OffsetDateTime",
    downloaded
FROM hits WHERE marked_for_deletion = ?"#,
                    false
                )
                .fetch_all(&db)
                .await
                .unwrap()
                .into_iter()
                .map(|h| (h.id, h))
                .collect::<HashMap<Uuid, HitRow>>();

                let hits_packs = sqlx::query_as!(
                    HitPackRow,
                    r#"
SELECT
    hit_id AS "hit_id: Uuid",
    pack_id AS "pack_id: Uuid"
FROM hits_packs WHERE marked_for_deletion = ?"#,
                    false
                )
                .fetch_all(&db)
                .await
                .unwrap()
                .into_iter()
                .fold(HashMap::<Uuid, Vec<Uuid>>::new(), |mut m, h| {
                    m.entry(h.hit_id).or_default().push(h.pack_id);
                    m
                });

                let mut missing_hits = vec![];

                for mut hit in hits.values().map(|h| Hit {
                    title: h.title.clone(),
                    artist: h.artist.clone(),
                    id: h.id,
                    yt_id: h.yt_id.clone(),
                    year: h.year,
                    playback_offset: h.playback_offset,
                    last_modified: h.last_modified,
                    belongs_to: h.belongs_to.clone(),
                    packs: hits_packs.get(&h.id).cloned().unwrap_or_default(),
                    downloaded: h.downloaded,
                }) {
                    if hit.exists() {
                        files.remove(&format!("{}_{}.mp3", hit.yt_id, hit.playback_offset));
                        if !hit.downloaded {
                            let _ = sqlx::query!(
                                "UPDATE hits SET downloaded = ? WHERE id = ?",
                                true,
                                hit.id
                            )
                            .execute(&db)
                            .await;
                            hit.downloaded = true;
                        }
                    } else {
                        if hit.downloaded {
                            let _ = sqlx::query!(
                                "UPDATE hits SET downloaded = ? WHERE id = ?",
                                false,
                                hit.id
                            )
                            .execute(&db)
                            .await;
                            hit.downloaded = false;
                        }
                        missing_hits.push(hit.clone());
                    }
                    hit_service.lock().insert_hit(hit);
                }

                for file in files.into_iter() {
                    let _ = remove_file(format!(
                        "{}/{}",
                        Hit::download_dir().as_str(),
                        file.as_str()
                    ));
                }

                // only start downloading after the cleanup is done, it might remove new files otherwise
                for hit in missing_hits.into_iter() {
                    let _ = dl_sender.send(hit);
                }

                publish_progress(&hit_service, event_sender.as_ref());
            }
        });

        rocket::tokio::spawn({
            let db = db.clone();
            let in_flight: Arc<Mutex<HashSet<Uuid>>> = Arc::new(Mutex::new(HashSet::new()));
            let max_checks = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4);
            let semaphore = Arc::new(Semaphore::new(max_checks));
            let event_sender = Arc::clone(&event_sender);
            let hit_service = Arc::clone(&hit_service);
            let youtube = Arc::clone(&youtube);
            #[cfg(feature = "yt_dl")]
            let yt_dlp_update_time = Arc::clone(&yt_dlp_update_time);

            async move {
                loop {
                    let hit = match availability_receiver.recv().await {
                        Ok(hit) => hit,
                        Err(RecvError::Closed) => break,
                        Err(RecvError::Lagged(_)) => continue,
                    };

                    // these checks aren't important enough to extend a block
                    let Some(ticket) = youtube.try_enter() else {
                        continue;
                    };

                    {
                        let mut guard = in_flight.lock().await;
                        if !guard.insert(hit.id) {
                            continue;
                        }
                    }

                    let db = db.clone();
                    let in_flight = Arc::clone(&in_flight);
                    let event_sender = Arc::clone(&event_sender);
                    let hit_service = Arc::clone(&hit_service);
                    let youtube = Arc::clone(&youtube);
                    let permit = semaphore.clone().acquire_owned().await.unwrap();
                    #[cfg(feature = "yt_dl")]
                    let yt_dlp_update_time = Arc::clone(&yt_dlp_update_time);

                    rocket::tokio::spawn(async move {
                        let _permit = permit;
                        let hit_id = hit.id;
                        #[cfg(feature = "yt_dl")]
                        ensure_yt_dlp_is_updated(&yt_dlp_update_time).await;
                        let result = check_hit_availability(&hit).await;

                        match result {
                            Ok(true) => {
                                clear_unavailable_issue(&db, event_sender.as_ref(), hit_id).await;
                            }
                            Ok(false) => {
                                upsert_unavailable_issue(&db, event_sender.as_ref(), hit_id).await;
                            }
                            Err(err) if is_blocked(&err) => {
                                if let Some(pause) = youtube.blocked(&ticket) {
                                    publish_block(&hit_service, event_sender.as_ref(), pause);
                                }
                            }
                            Err(err) => {
                                rocket::warn!(
                                    "Availability check failed for {hit_id}: {err}",
                                    hit_id = hit_id,
                                    err = err
                                );
                            }
                        }

                        let mut guard = in_flight.lock().await;
                        guard.remove(&hit_id);
                    });
                }
            }
        });

        rocket::tokio::spawn({
            let hit_service = Arc::clone(&hit_service);

            async move {
                loop {
                    rocket::tokio::time::sleep(RETRY_INTERVAL).await;

                    let hs = hit_service.lock();

                    // everything that is still missing is already waiting otherwise
                    if hs.downloading() > 0 {
                        continue;
                    }

                    for hit in hs.get_hits().into_iter().filter(|h| !h.downloaded) {
                        hs.download_hit(hit.clone());
                    }
                }
            }
        });

        rocket::tokio::spawn(async move {
            let downloads =
                env_number("DOWNLOAD_CONCURRENCY").unwrap_or(DEFAULT_DOWNLOAD_CONCURRENCY);
            let conversions = env_number("PROCESSING_CONCURRENCY").unwrap_or_else(|| {
                // leave some room for the server to stay responsive
                std::thread::available_parallelism()
                    .map(|n| n.get().saturating_sub(1).max(1))
                    .unwrap_or(1)
            });
            let download_slots = Arc::new(Semaphore::new(downloads));
            let conversion_slots = Arc::new(Semaphore::new(conversions));
            // stop downloading if processing cannot keep up, unprocessed files would pile up on the disk otherwise
            let slots = Arc::new(Semaphore::new(downloads + conversions * 2));
            let in_flight: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));

            rocket::info!(
                "Starting background download of hits ({downloads} parallel downloads, {conversions} parallel conversions)"
            );

            loop {
                let slot = slots.clone().acquire_owned().await.unwrap();
                let download_slot = download_slots.clone().acquire_owned().await.unwrap();
                let mut hit = match dl_receiver.recv().await {
                    Ok(hit) => hit,
                    Err(RecvError::Closed) => break,
                    Err(RecvError::Lagged(_)) => continue,
                };

                // might have been saved before IDs were validated
                if !is_valid_yt_id(&hit.yt_id) {
                    rocket::warn!("Skipping hit {id} with an invalid YouTube ID", id = hit.id);
                    continue;
                }

                let file_name = format!("{}_{}", hit.yt_id, hit.playback_offset);

                if !in_flight.lock().await.insert(file_name.clone()) {
                    continue;
                }

                let db = db.clone();
                let event_sender = Arc::clone(&event_sender);
                let hit_service = Arc::clone(&hit_service);
                let in_flight = Arc::clone(&in_flight);
                let conversion_slots = Arc::clone(&conversion_slots);
                #[cfg(feature = "yt_dl")]
                let yt_dlp_update_time = Arc::clone(&yt_dlp_update_time);

                hit_service.lock().start_download();
                publish_progress(&hit_service, event_sender.as_ref());

                let ticket = youtube.enter().await;

                // the hit might have been changed or deleted while downloads were paused
                let is_current = hit_service
                    .lock()
                    .get_hit(&HitId::Id(hit.id))
                    .is_some_and(|h| {
                        h.yt_id == hit.yt_id && h.playback_offset == hit.playback_offset
                    });

                if !is_current {
                    youtube.skipped(&ticket);
                    in_flight.lock().await.remove(&file_name);
                    hit_service.lock().finish_download(false);
                    publish_progress(&hit_service, event_sender.as_ref());
                    continue;
                }

                let youtube = Arc::clone(&youtube);
                let dl_sender = dl_sender.clone();

                rocket::tokio::spawn(async move {
                    let _slot = slot;
                    let in_file =
                        Path::new(&Hit::download_dir()).join(format!("{file_name}.download"));
                    #[allow(unused_mut)]
                    let mut res: Result<(), String> = if hit.exists() {
                        Ok(())
                    } else {
                        Err("no downloader configured".to_string())
                    };

                    #[cfg(feature = "native_dl")]
                    if res.is_err() {
                        res = download_native(&hit, &in_file).await;

                        if let Err(err) = res.as_ref() {
                            rocket::warn!(
                                "Error downloading hit with rusty_ytdl: {artist}: {title}, error: {err}",
                                artist = &hit.artist,
                                title = &hit.title
                            );
                        }
                    }

                    #[cfg(feature = "yt_dl")]
                    if res.is_err() {
                        ensure_yt_dlp_is_updated(&yt_dlp_update_time).await;
                        res = download_yt_dlp(&hit, &in_file).await;

                        if let Err(err) = res.as_ref()
                            && !is_blocked(err)
                        {
                            rocket::warn!(
                                "Error downloading hit with yt-dlp: {artist}: {title}, error: {err}",
                                artist = &hit.artist,
                                title = &hit.title
                            );
                        }
                    }

                    drop(download_slot);

                    if res.as_ref().is_err_and(|err| is_blocked(err)) {
                        // there is nothing wrong with the hit, so try it again later
                        let _ = remove_file(&in_file);
                        in_flight.lock().await.remove(&file_name);
                        let _ = dl_sender.send(hit);
                        hit_service.lock().finish_download(false);

                        if let Some(pause) = youtube.blocked(&ticket) {
                            publish_block(&hit_service, event_sender.as_ref(), pause);
                        } else {
                            publish_progress(&hit_service, event_sender.as_ref());
                        }

                        return;
                    }

                    if youtube.answered(&ticket) {
                        rocket::info!("YouTube responds again, continuing to download hits.");
                        hit_service.lock().set_paused(false);
                    }

                    hit_service.lock().finish_download(res.is_ok());
                    publish_progress(&hit_service, event_sender.as_ref());

                    if res.is_ok() {
                        if !hit.exists() {
                            let _conversion_slot = conversion_slots.acquire_owned().await.unwrap();
                            res = process_hit(&hit, &in_file).await;

                            if let Err(err) = res.as_ref() {
                                rocket::warn!(
                                    "Error processing hit: {artist}: {title}, error: {err}",
                                    artist = &hit.artist,
                                    title = &hit.title
                                );
                            }
                        }

                        hit_service.lock().finish_processing();
                    }

                    // doesn't necessarily exist, e.g. if the download failed
                    let _ = remove_file(&in_file);

                    if res.is_ok() {
                        let _ = sqlx::query!(
                            "UPDATE hits SET downloaded = ? WHERE id = ?",
                            true,
                            hit.id,
                        )
                        .execute(&db)
                        .await;
                        clear_unavailable_issue(&db, event_sender.as_ref(), hit.id).await;
                        clear_download_failed_issue(&db, event_sender.as_ref(), hit.id).await;
                        hit.downloaded = true;

                        let mut hs = hit_service.lock();
                        // only insert the hit if it could be removed
                        // this makes sure that we only insert the hit if it is still available
                        // e.g. when the hit got deleted while the hit is still downloading, it will not be within the hit service anymore
                        // and we thus won't insert it here anymore either
                        if hs.remove_hit(&HitId::Id(hit.id)) {
                            hs.insert_hit(hit);
                        }
                    } else {
                        upsert_download_failed_issue(&db, event_sender.as_ref(), hit.id).await;
                    }

                    in_flight.lock().await.remove(&file_name);
                    publish_progress(&hit_service, event_sender.as_ref());
                });
            }
        });
    }
}

/// information necessary for creating a new pack

#[derive(Deserialize, JsonSchema, Clone, Eq, PartialEq, Debug)]
pub struct CreatePackPayload {
    /// the name of the new pack
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepts_youtube_ids() {
        for id in ["dQw4w9WgXcQ", "-ySWIyJj3I0", "_f1IrtS83EA"] {
            assert!(is_valid_yt_id(id), "{id}");
        }

        for id in [
            "",
            "short",
            "dQw4w9WgXcQ2",
            "/etc/passwd",
            "../../../ab",
            "dQw4w9Wg&t=",
            "dQw4w9WgXc\n",
            "äääääa",
        ] {
            assert!(!is_valid_yt_id(id), "{id}");
        }
    }

    #[test]
    fn all_deployed_hits_have_valid_youtube_ids() {
        let data =
            serde_yaml_ng::from_str::<HitsterData>(include_str!("../../etc/hits.yml")).unwrap();

        for hit in data.get_hits() {
            assert!(is_valid_yt_id(&hit.yt_id), "{}: {}", hit.artist, hit.title);
        }
    }
}
