//! Rules engine for the Hitster Bingo game variant.
//!
//! This module only knows about the rules and doesn't deal with users, permissions or events, see
//! `GameService` for that. The implementation is based on the official instructions:
//!
//! * each round, the disco ball picks one out of five categories
//! * everyone writes down an answer for that category while the song is playing
//! * everyone who is right crosses out one box in the colour of that category
//! * everyone who hits the exact year in the "3 years up or down" category may additionally remove
//!   one cross from the card of an opponent
//! * the first player to complete a horizontal, vertical or diagonal line wins
//! * if multiple players complete a line within the same round, they continue to play against each
//!   other until one of them is the only one with a correct answer

use hitster_core::{Hit, normalize_text};
use rand::{
    Rng,
    prelude::{IndexedRandom, SliceRandom},
};
use rocket_okapi::okapi::{schemars, schemars::JsonSchema};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// width and height of a bingo card
pub const CARD_SIZE: usize = 5;
/// time the disco ball spins before a song starts playing
pub const SPIN_DURATION: Duration = Duration::from_secs(2);
/// additional time the server waits for answers to arrive after the time ran out for the players
pub const ANSWER_GRACE: Duration = Duration::from_millis(1500);
/// time players have to make their decisions until the others can vote to continue without them
const VOTE_DELAY: Duration = Duration::from_secs(20);
/// the maximum amount of characters an answer can have
const MAX_ANSWER_LENGTH: usize = 200;

/// everything the players might need to guess

#[derive(Deserialize, Serialize, JsonSchema, Clone, Copy, Eq, PartialEq, Debug)]
pub enum BingoCategory {
    /// guess the year, may be off by three years
    Within3Years,
    /// guess the decade, the answer is any year within the decade
    Decade,
    /// guess the title of the song
    Title,
    /// guess the exact year
    ExactYear,
    /// guess the name of the singer or group
    Artist,
}

impl BingoCategory {
    /// all categories, there are as many of them as rows and columns on a card
    pub const ALL: [Self; CARD_SIZE] = [
        Self::Title,
        Self::ExactYear,
        Self::Artist,
        Self::Decade,
        Self::Within3Years,
    ];

    /// whether the creator of a game needs to be able to correct the decision made by the server
    pub fn is_judgeable(&self) -> bool {
        matches!(self, Self::Title | Self::Artist)
    }

    /// whether guessing the exact year allows to remove a cross from the card of an opponent
    fn allows_erasing(&self) -> bool {
        matches!(self, Self::Within3Years)
    }
}

/// the phases of a round

#[derive(Deserialize, Serialize, JsonSchema, Clone, Copy, Eq, PartialEq, Debug)]
pub enum BingoPhase {
    /// the DJ needs to spin the disco ball
    Spinning,
    /// the song is playing and everyone can submit an answer
    Answering,
    /// the hit was revealed and players can cross out boxes
    Revealed,
}

/// a box on a bingo card

#[derive(Serialize, JsonSchema, Clone, Eq, PartialEq, Debug)]
pub struct BingoCell {
    /// the category this box belongs to
    pub category: BingoCategory,
    /// whether the box is crossed out
    pub marked: bool,
}

#[derive(Clone, Eq, PartialEq, Debug)]
pub struct BingoPlayer {
    pub id: Uuid,
    pub cells: Vec<BingoCell>,
    pub answer: Option<String>,
    pub answered: bool,
    pub correct: Option<bool>,
    pub can_mark: bool,
    pub can_erase: bool,
    pub last_mark: Option<usize>,
}

impl BingoPlayer {
    /// whether the player still needs to cross out a box or to remove a cross
    pub fn is_undecided(&self) -> bool {
        self.can_mark || self.can_erase
    }
}

/// bingo-specific player information

#[derive(Serialize, JsonSchema, Clone, Eq, PartialEq, Debug)]
pub struct BingoPlayerPayload {
    /// the id of the player
    pub id: Uuid,
    /// the bingo card, five rows with five boxes each
    pub cells: Vec<BingoCell>,
    /// whether the player already submitted an answer in this round
    pub answered: bool,
    /// the answer of the player, only available after the hit was revealed
    pub answer: Option<String>,
    /// whether the answer is correct, empty as long as the hit wasn't revealed yet
    pub correct: Option<bool>,
    /// the player may cross out one box of the current category
    pub can_mark: bool,
    /// the player may remove one cross from the card of an opponent
    pub can_erase: bool,
    /// the box this player crossed out in this round
    pub last_mark: Option<usize>,
}

/// all information related to a running bingo game

#[derive(Serialize, JsonSchema, Clone, Eq, PartialEq, Debug)]
pub struct BingoPayload {
    /// current phase
    pub phase: BingoPhase,
    /// the category that needs to be guessed in this round
    pub category: Option<BingoCategory>,
    /// the number of the current round, starting with 1
    pub round: u32,
    /// milliseconds left to answer, not available if there is no time limit
    pub time_left: Option<u64>,
    /// the cards of all players
    pub players: Vec<BingoPlayerPayload>,
    /// ids of all players taking part in a tie-break. Empty if there is no tie-break.
    pub tied: Vec<Uuid>,
    /// ids of all players who voted to continue without waiting for the remaining decisions
    pub votes: Vec<Uuid>,
    /// how many votes are necessary to continue
    pub votes_needed: usize,
    /// milliseconds until players can vote, only available while waiting for decisions
    pub vote_in: Option<u64>,
}

impl From<&BingoGame> for BingoPayload {
    fn from(b: &BingoGame) -> Self {
        let revealed = b.phase == BingoPhase::Revealed;

        Self {
            phase: b.phase,
            category: b.category,
            round: b.round,
            time_left: b
                .deadline
                .filter(|_| b.phase == BingoPhase::Answering)
                .map(|d| d.saturating_duration_since(Instant::now()).as_millis() as u64),
            players: b
                .players
                .iter()
                .map(|p| BingoPlayerPayload {
                    id: p.id,
                    cells: p.cells.clone(),
                    answered: p.answered,
                    answer: p.answer.clone().filter(|_| revealed),
                    correct: p.correct,
                    can_mark: p.can_mark,
                    can_erase: p.can_erase,
                    last_mark: p.last_mark,
                })
                .collect::<Vec<_>>(),
            tied: b.tied.clone(),
            votes: b.votes.clone(),
            votes_needed: b.votes_needed(),
            vote_in: b
                .votes_from
                .filter(|_| b.is_waiting())
                .map(|v| v.saturating_duration_since(Instant::now()).as_millis() as u64),
        }
    }
}

#[derive(Clone, Eq, PartialEq, Debug)]
pub struct BingoGame {
    pub phase: BingoPhase,
    pub category: Option<BingoCategory>,
    pub round: u32,
    pub deadline: Option<Instant>,
    pub players: Vec<BingoPlayer>,
    pub tied: Vec<Uuid>,
    pub votes: Vec<Uuid>,
    /// when players are allowed to vote
    pub votes_from: Option<Instant>,
}

type BingoResult<T = ()> = Result<T, &'static str>;

impl BingoGame {
    pub fn new(players: impl Iterator<Item = Uuid>, rng: &mut impl Rng) -> Self {
        Self {
            phase: BingoPhase::Spinning,
            category: None,
            round: 1,
            deadline: None,
            players: players
                .map(|id| BingoPlayer {
                    id,
                    cells: create_card(rng),
                    answer: None,
                    answered: false,
                    correct: None,
                    can_mark: false,
                    can_erase: false,
                    last_mark: None,
                })
                .collect::<Vec<_>>(),
            tied: vec![],
            votes: vec![],
            votes_from: None,
        }
    }

    fn player_mut(&mut self, id: Uuid) -> BingoResult<&mut BingoPlayer> {
        self.players
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("this player isn't part of the game")
    }

    /// during a tie-break, only the tied players are allowed to answer
    fn takes_part(&self, id: Uuid) -> bool {
        self.tied.is_empty() || self.tied.contains(&id)
    }

    /// whether this player needs to submit an answer
    pub fn needs_answer(&self, id: Uuid) -> bool {
        self.phase == BingoPhase::Answering
            && self.takes_part(id)
            && self.players.iter().any(|p| p.id == id && !p.answered)
    }

    /// spin the disco ball and start the round
    pub fn spin(&mut self, time: Option<Duration>, rng: &mut impl Rng) -> BingoResult {
        if self.phase != BingoPhase::Spinning {
            return Err("the disco ball was already spun in this round");
        }

        // don't waste rounds with categories that nobody has any boxes left for
        let useful = BingoCategory::ALL
            .iter()
            .copied()
            .filter(|c| {
                !self.tied.is_empty()
                    || self.players.iter().any(|p| {
                        p.cells
                            .iter()
                            .any(|cell| cell.category == *c && !cell.marked)
                    })
            })
            .collect::<Vec<_>>();

        self.category = useful.choose(rng).or(BingoCategory::ALL.first()).copied();
        self.phase = BingoPhase::Answering;
        self.deadline = time.map(|t| Instant::now() + SPIN_DURATION + t);

        Ok(())
    }

    /// abort the current round and go back to spinning, used if a song cannot be played
    pub fn skip(&mut self) -> BingoResult {
        if self.phase != BingoPhase::Answering {
            return Err("songs can only be skipped while they are playing");
        }

        self.reset_round();

        Ok(())
    }

    /// submit an answer. Reveals the hit if that was the last missing answer
    pub fn answer(&mut self, id: Uuid, answer: Option<String>, hit: &Hit) -> BingoResult {
        if self.phase != BingoPhase::Answering {
            return Err("answers cannot be submitted right now");
        } else if !self.takes_part(id) {
            return Err("this player doesn't take part in the tie-break");
        }

        let player = self.player_mut(id)?;

        if player.answered {
            return Err("this player already submitted an answer");
        }

        player.answer = answer
            .map(|a| a.trim().chars().take(MAX_ANSWER_LENGTH).collect::<String>())
            .filter(|a| !a.is_empty());
        player.answered = true;

        self.reveal_if_complete(hit);

        Ok(())
    }

    fn reveal_if_complete(&mut self, hit: &Hit) {
        if self.phase == BingoPhase::Answering
            && !self.players.iter().any(|p| self.needs_answer(p.id))
        {
            self.reveal(hit);
        }
    }

    /// stop accepting answers and check all of them
    pub fn reveal(&mut self, hit: &Hit) {
        let Some(category) = self.category else {
            return;
        };

        self.phase = BingoPhase::Revealed;
        self.deadline = None;
        self.reset_votes();

        for i in 0..self.players.len() {
            let correct = self.players[i]
                .answer
                .as_deref()
                .is_some_and(|answer| check_answer(category, answer, hit));
            let exact = self.players[i].answer.as_deref().and_then(parse_year) == Some(hit.year);

            self.set_correct(i, correct);

            self.players[i].can_erase = exact
                && category.allows_erasing()
                && self.tied.is_empty()
                && self
                    .players
                    .iter()
                    .enumerate()
                    .any(|(j, p)| j != i && p.cells.iter().any(|c| c.marked));
        }
    }

    fn set_correct(&mut self, idx: usize, correct: bool) {
        let tie_break = !self.tied.is_empty();
        let category = self.category;
        let player = &mut self.players[idx];

        player.correct = Some(correct);

        if correct {
            player.can_mark = !tie_break
                && player.last_mark.is_none()
                && player
                    .cells
                    .iter()
                    .any(|c| Some(c.category) == category && !c.marked);
        } else {
            player.can_mark = false;
            // the decision was changed after the player already crossed out a box
            if let Some(cell) = player.last_mark.take() {
                player.cells[cell].marked = false;
            }
        }
    }

    fn check_judgeable(&self) -> BingoResult {
        if self.phase != BingoPhase::Revealed {
            Err("the hit wasn't revealed yet")
        } else if !self.category.map(|c| c.is_judgeable()).unwrap_or(false) {
            Err("answers in this category cannot be corrected")
        } else {
            Ok(())
        }
    }

    /// overrule the decision about an answer
    pub fn judge(&mut self, id: Uuid, correct: bool) -> BingoResult {
        self.check_judgeable()?;

        let idx = self
            .players
            .iter()
            .position(|p| p.id == id)
            .ok_or("this player isn't part of the game")?;

        if self.players[idx].answer.is_none() {
            return Err("this player didn't submit an answer");
        }

        if self.players[idx].correct != Some(correct) {
            self.set_correct(idx, correct);
            // the player might need to make a decision now
            self.reset_votes();
        }

        Ok(())
    }

    /// cross out a box
    pub fn mark(&mut self, id: Uuid, cell: usize) -> BingoResult {
        let category = self.category;
        let player = self.player_mut(id)?;

        if !player.can_mark {
            return Err("this player cannot cross out a box right now");
        }

        let c = player.cells.get_mut(cell).ok_or("this box doesn't exist")?;

        if Some(c.category) != category {
            return Err("this box belongs to a different category");
        } else if c.marked {
            return Err("this box is already crossed out");
        }

        c.marked = true;
        player.last_mark = Some(cell);
        player.can_mark = false;

        Ok(())
    }

    /// remove a cross from the card of an opponent, or pass
    pub fn erase(&mut self, id: Uuid, target: Option<(Uuid, usize)>) -> BingoResult {
        if !self.player_mut(id)?.can_erase {
            return Err("this player cannot remove a cross right now");
        }

        if let Some((target, cell)) = target {
            if target == id {
                return Err("you can only remove crosses from your opponents");
            }

            let opponent = self.player_mut(target)?;
            let c = opponent
                .cells
                .get_mut(cell)
                .ok_or("this box doesn't exist")?;

            if !c.marked {
                return Err("this box isn't crossed out");
            }

            c.marked = false;
        }

        self.player_mut(id)?.can_erase = false;

        Ok(())
    }

    /// returns the winner as soon as nobody can influence the result of this round anymore.
    /// Returns nothing if someone could still overrule an answer, or if there is a tie.
    pub fn early_winner(&self) -> Option<Uuid> {
        if self.phase != BingoPhase::Revealed
            || !self.tied.is_empty()
            || self.category.map(|c| c.is_judgeable()).unwrap_or(true)
            || self.is_waiting()
        {
            return None;
        }

        match self.players_with_line()[..] {
            [winner] => Some(winner),
            _ => None,
        }
    }

    fn reset_votes(&mut self) {
        self.votes.clear();
        self.votes_from = Some(Instant::now() + VOTE_DELAY);
    }

    /// whether somebody still needs to make a decision before the round can be finished
    pub fn is_waiting(&self) -> bool {
        self.players.iter().any(|p| p.is_undecided())
    }

    /// more than half of the players who aren't waited for
    fn votes_needed(&self) -> usize {
        self.players.iter().filter(|p| !p.is_undecided()).count() / 2 + 1
    }

    /// Vote to continue without waiting for the remaining decisions.
    /// Returns whether there are enough votes.
    pub fn vote(&mut self, id: Uuid) -> BingoResult<bool> {
        if !self.is_waiting() {
            return Err("there are no decisions left to wait for");
        } else if self.player_mut(id)?.is_undecided() {
            return Err("you need to make your own decision first");
        } else if self.votes_from.is_none_or(|v| v > Instant::now()) {
            return Err("the other players need some time to decide");
        }

        if !self.votes.contains(&id) {
            self.votes.push(id);
        }

        Ok(self.votes.len() >= self.votes_needed())
    }

    /// Finish the current round, even if somebody didn't make a decision yet.
    /// Returns the winner, if there is one.
    pub fn finish_round(&mut self) -> BingoResult<Option<Uuid>> {
        if self.phase != BingoPhase::Revealed {
            return Err("the hit wasn't revealed yet");
        }

        if self.tied.is_empty() {
            // nobody should lose a cross just because they were too slow
            for i in 0..self.players.len() {
                if self.players[i].can_mark
                    && let Some(cell) = self.best_cell(&self.players[i])
                {
                    self.mark(self.players[i].id, cell)?;
                }
            }

            self.tied = self.players_with_line();
        } else {
            let correct = self
                .players
                .iter()
                .filter(|p| self.tied.contains(&p.id) && p.correct == Some(true))
                .map(|p| p.id)
                .collect::<Vec<_>>();

            if !correct.is_empty() {
                self.tied = correct;
            }
        }

        if let [winner] = self.tied[..] {
            return Ok(Some(winner));
        }

        self.reset_round();
        self.round += 1;

        Ok(None)
    }

    pub fn remove_player(&mut self, id: Uuid, hit: Option<&Hit>) {
        self.players.retain(|p| p.id != id);
        self.tied.retain(|p| *p != id);
        self.votes.retain(|p| *p != id);

        if let Some(hit) = hit {
            self.reveal_if_complete(hit);
        }
    }

    fn reset_round(&mut self) {
        self.phase = BingoPhase::Spinning;
        self.category = None;
        self.deadline = None;
        self.votes.clear();
        self.votes_from = None;

        for p in self.players.iter_mut() {
            p.answer = None;
            p.answered = false;
            p.correct = None;
            p.can_mark = false;
            p.can_erase = false;
            p.last_mark = None;
        }
    }

    fn players_with_line(&self) -> Vec<Uuid> {
        self.players
            .iter()
            .filter(|p| lines().any(|l| l.iter().all(|c| p.cells[*c].marked)))
            .map(|p| p.id)
            .collect::<Vec<_>>()
    }

    /// find the free box within the current category that is closest to completing a line
    fn best_cell(&self, player: &BingoPlayer) -> Option<usize> {
        player
            .cells
            .iter()
            .enumerate()
            .filter(|(_, c)| Some(c.category) == self.category && !c.marked)
            .max_by_key(|(i, _)| {
                lines()
                    .filter(|l| l.contains(i))
                    .map(|l| l.iter().filter(|c| player.cells[**c].marked).count())
                    .max()
            })
            .map(|(i, _)| i)
    }
}

/// all rows, columns and both diagonals
fn lines() -> impl Iterator<Item = [usize; CARD_SIZE]> {
    use std::array::from_fn;

    (0..CARD_SIZE)
        .map(|row| from_fn(|i| row * CARD_SIZE + i))
        .chain((0..CARD_SIZE).map(|col| from_fn(|i| i * CARD_SIZE + col)))
        .chain([
            from_fn(|i| i * CARD_SIZE + i),
            from_fn(|i| i * CARD_SIZE + CARD_SIZE - 1 - i),
        ])
}

/// Every card contains the same amount of boxes for each category to keep the game fair, but they're
/// spread randomly across the card.
fn create_card(rng: &mut impl Rng) -> Vec<BingoCell> {
    let mut cells = BingoCategory::ALL
        .into_iter()
        .flat_map(|category| {
            std::iter::repeat_n(
                BingoCell {
                    category,
                    marked: false,
                },
                CARD_SIZE,
            )
        })
        .collect::<Vec<_>>();

    cells.shuffle(rng);
    cells
}

fn parse_year(answer: &str) -> Option<u32> {
    answer.trim().parse::<u32>().ok()
}

/// split collaborations into the individual artists
fn artist_parts(artist: &str) -> Vec<String> {
    let mut artist = format!(" {} ", artist.to_lowercase());

    for separator in [
        ",",
        ";",
        "/",
        " & ",
        " feat. ",
        " feat ",
        " ft. ",
        " ft ",
        " featuring ",
        " vs. ",
        " vs ",
        " x ",
        " with ",
        " and ",
        " und ",
    ] {
        artist = artist.replace(separator, " \n ");
    }

    artist
        .split('\n')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
}

/// compare an answer with the data of the hit
fn check_answer(category: BingoCategory, answer: &str, hit: &Hit) -> bool {
    let within = |years: u32| {
        parse_year(answer)
            .map(|y| y.abs_diff(hit.year) <= years)
            .unwrap_or(false)
    };

    match category {
        BingoCategory::Within3Years => within(3),
        BingoCategory::ExactYear => within(0),
        BingoCategory::Decade => parse_year(answer).map(|y| y / 10) == Some(hit.year / 10),
        BingoCategory::Title => {
            is_similar(answer, &hit.title) || is_similar(answer, &strip_additions(&hit.title))
        }
        // for collaborations, the name of the main artist is sufficient
        BingoCategory::Artist => {
            is_similar(answer, &hit.artist)
                || artist_parts(&hit.artist)
                    .first()
                    .map(|a| is_similar(answer, a))
                    .unwrap_or(false)
        }
    }
}

/// remove additions like "(Remastered 2011)" or " - Radio Edit" from a title
fn strip_additions(title: &str) -> String {
    let mut depth = 0;
    let stripped = title
        .chars()
        .filter(|c| match c {
            '(' | '[' => {
                depth += 1;
                false
            }
            ')' | ']' => {
                depth -= 1;
                false
            }
            _ => depth <= 0,
        })
        .collect::<String>();

    stripped
        .split(" - ")
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// compare two texts while ignoring case, accents, punctuation, articles and smaller typos
fn is_similar(a: &str, b: &str) -> bool {
    let simplify = |s: &str| {
        let words = normalize_text(s)
            .replace(['\'', '`', '.'], "")
            .replace('&', " and ")
            .replace(|c: char| !c.is_alphanumeric(), " ")
            .split_whitespace()
            .map(String::from)
            .collect::<Vec<_>>();
        let skip = usize::from(
            words.len() > 1 && matches!(words[0].as_str(), "the" | "a" | "an" | "die" | "der"),
        );

        words[skip..].concat().chars().collect::<Vec<_>>()
    };
    let (a, b) = (simplify(a), simplify(b));

    !a.is_empty() && !b.is_empty() && levenshtein(&a, &b) <= b.len() / 5
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut row = (0..=b.len()).collect::<Vec<_>>();

    for (i, ca) in a.iter().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;

        for (j, cb) in b.iter().enumerate() {
            let cost = previous + usize::from(ca != cb);
            previous = row[j + 1];
            row[j + 1] = cost.min(row[j] + 1).min(previous + 1);
        }
    }

    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rng;
    use time::OffsetDateTime;

    fn hit(artist: &str, title: &str, year: u32) -> Hit {
        Hit {
            artist: artist.into(),
            title: title.into(),
            belongs_to: "".into(),
            year,
            packs: vec![],
            playback_offset: 0,
            id: Uuid::new_v4(),
            yt_id: "".into(),
            last_modified: OffsetDateTime::now_utc(),
            downloaded: true,
        }
    }

    fn game(players: usize) -> (BingoGame, Vec<Uuid>) {
        let ids = (0..players).map(|_| Uuid::new_v4()).collect::<Vec<_>>();
        (BingoGame::new(ids.iter().copied(), &mut rng()), ids)
    }

    /// start a round with a fixed category
    fn start(b: &mut BingoGame, category: BingoCategory) {
        b.spin(None, &mut rng()).unwrap();
        b.category = Some(category);
    }

    fn free_cell(b: &BingoGame, player: usize) -> usize {
        b.best_cell(&b.players[player]).unwrap()
    }

    /// cross out the entire first row except for one box, which gets the given category
    fn prepare_row(b: &mut BingoGame, player: usize, free: BingoCategory) -> usize {
        let cells = &mut b.players[player].cells;
        let idx = cells.iter().position(|c| c.category == free).unwrap();
        cells.swap(0, idx);

        for cell in cells.iter_mut().take(CARD_SIZE).skip(1) {
            cell.marked = true;
        }
        0
    }

    #[test]
    fn cards_are_balanced() {
        let card = create_card(&mut rng());
        assert_eq!(card.len(), CARD_SIZE * CARD_SIZE);
        for c in BingoCategory::ALL {
            assert_eq!(card.iter().filter(|b| b.category == c).count(), CARD_SIZE);
        }
        assert_eq!(lines().count(), 12);
    }

    #[test]
    fn every_player_gets_a_different_card() {
        let (b, _) = game(4);
        for (i, p) in b.players.iter().enumerate() {
            assert!(b.players[i + 1..].iter().all(|o| o.cells != p.cells));
        }
    }

    #[test]
    fn checks_years() {
        let h = hit("Queen", "Under Pressure", 1981);
        let check = |c, a| check_answer(c, a, &h);

        assert!(check(BingoCategory::Within3Years, "1978"));
        assert!(check(BingoCategory::Within3Years, "1984"));
        assert!(!check(BingoCategory::Within3Years, "1977"));
        assert!(!check(BingoCategory::Within3Years, "1985"));
        assert!(check(BingoCategory::ExactYear, "1981"));
        assert!(!check(BingoCategory::ExactYear, "1982"));
        assert!(!check(BingoCategory::ExactYear, "abc"));
        assert!(check(BingoCategory::Decade, "1980"));
        assert!(!check(BingoCategory::Decade, "1990"));
    }

    #[test]
    fn checks_texts() {
        let title = |a, t| check_answer(BingoCategory::Title, a, &hit("", t, 0));
        let artist = |a, t| check_answer(BingoCategory::Artist, a, &hit(t, "", 0));

        assert!(title("dont stop me now", "Don't Stop Me Now"));
        assert!(title(
            "Bohemian Rapsody",
            "Bohemian Rhapsody (Remastered 2011)"
        ));
        assert!(title("Deja vu", "Déjà Vu"));
        assert!(!title("Hello", "Help!"));
        assert!(!title("", "Help!"));
        assert!(artist("beatles", "The Beatles"));
        assert!(artist("Rihanna", "Rihanna, JAY-Z"));
        assert!(!artist("Jay-Z", "Rihanna, JAY-Z"));
        assert!(artist("simon and garfunkel", "Simon & Garfunkel"));
        assert!(!artist("Queen", "ABBA"));
    }

    #[test]
    fn answers_stay_secret_until_revealed() {
        let (mut b, ids) = game(2);
        let h = hit("a", "b", 1990);

        start(&mut b, BingoCategory::Decade);
        b.answer(ids[0], Some("1990".into()), &h).unwrap();

        let payload = BingoPayload::from(&b);
        assert!(payload.players[0].answered);
        assert_eq!(payload.players[0].answer, None);
        assert!(b.answer(ids[0], Some("1980".into()), &h).is_err());

        b.answer(ids[1], None, &h).unwrap();
        assert_eq!(b.phase, BingoPhase::Revealed);
        assert_eq!(
            BingoPayload::from(&b).players[0].answer.as_deref(),
            Some("1990")
        );
        assert!(b.players[0].can_mark);
        assert!(!b.players[1].can_mark);
    }

    #[test]
    fn marks_only_matching_boxes() {
        let (mut b, ids) = game(2);
        let h = hit("a", "b", 1990);

        start(&mut b, BingoCategory::Decade);
        assert!(b.mark(ids[0], 0).is_err());
        b.answer(ids[0], Some("1990".into()), &h).unwrap();
        b.answer(ids[1], None, &h).unwrap();

        let wrong = (0..25)
            .find(|i| b.players[0].cells[*i].category != BingoCategory::Decade)
            .unwrap();
        let right = free_cell(&b, 0);

        assert!(b.mark(ids[0], wrong).is_err());
        assert!(b.mark(ids[0], 25).is_err());
        assert!(b.mark(ids[1], right).is_err());
        b.mark(ids[0], right).unwrap();
        assert!(b.mark(ids[0], right).is_err());
    }

    #[test]
    fn completing_a_line_wins() {
        let (mut b, ids) = game(2);
        let h = hit("a", "b", 1990);
        let cell = prepare_row(&mut b, 0, BingoCategory::Decade);

        start(&mut b, BingoCategory::Decade);
        b.answer(ids[0], Some("1990".into()), &h).unwrap();
        b.answer(ids[1], None, &h).unwrap();
        assert_eq!(b.early_winner(), None);
        b.mark(ids[0], cell).unwrap();
        assert_eq!(b.early_winner(), Some(ids[0]));
    }

    #[test]
    fn places_forgotten_crosses() {
        let (mut b, ids) = game(2);
        let h = hit("a", "b", 1990);
        prepare_row(&mut b, 0, BingoCategory::Decade);

        start(&mut b, BingoCategory::Decade);
        b.answer(ids[0], Some("1990".into()), &h).unwrap();
        b.answer(ids[1], None, &h).unwrap();
        assert_eq!(b.finish_round(), Ok(Some(ids[0])));
    }

    #[test]
    fn majority_continues_without_undecided_players() {
        let (mut b, ids) = game(5);
        let h = hit("a", "b", 1990);

        start(&mut b, BingoCategory::Decade);
        b.answer(ids[0], Some("1990".into()), &h).unwrap();
        for id in &ids[1..] {
            b.answer(*id, None, &h).unwrap();
        }
        assert!(b.is_waiting());

        // give the player some time first
        assert!(b.vote(ids[1]).is_err());
        assert!(BingoPayload::from(&b).vote_in.unwrap() > 0);
        b.votes_from = Some(Instant::now());

        // three out of the four players who are done, votes only count once
        assert!(b.vote(ids[0]).is_err());
        assert_eq!(b.vote(ids[1]), Ok(false));
        assert_eq!(b.vote(ids[1]), Ok(false));
        assert_eq!(b.vote(ids[2]), Ok(false));
        assert_eq!(b.vote(ids[3]), Ok(true));

        // votes of players who left don't count
        b.remove_player(ids[3], None);
        assert_eq!(b.votes.len(), 2);

        let cell = free_cell(&b, 0);
        b.mark(ids[0], cell).unwrap();
        assert!(!b.is_waiting());
        assert!(b.vote(ids[1]).is_err());
        assert_eq!(BingoPayload::from(&b).vote_in, None);

        b.finish_round().unwrap();
        assert!(b.votes.is_empty());
    }

    #[test]
    fn overruled_answers_restart_the_vote() {
        let (mut b, ids) = game(3);
        let h = hit("a", "b", 1990);

        start(&mut b, BingoCategory::Title);
        b.answer(ids[0], Some("b".into()), &h).unwrap();
        b.answer(ids[1], Some("something else".into()), &h).unwrap();
        b.answer(ids[2], None, &h).unwrap();
        b.votes_from = Some(Instant::now());
        assert_eq!(b.vote(ids[2]), Ok(false));

        b.judge(ids[1], true).unwrap();
        assert!(b.votes.is_empty());
        assert!(b.vote(ids[2]).is_err());
    }

    #[test]
    fn resolves_ties() {
        let (mut b, ids) = game(3);
        let h = hit("a", "b", 1990);
        prepare_row(&mut b, 0, BingoCategory::Decade);
        prepare_row(&mut b, 1, BingoCategory::Decade);

        start(&mut b, BingoCategory::Decade);
        for id in &ids {
            b.answer(*id, Some("1990".into()), &h).unwrap();
        }
        assert_eq!(b.finish_round(), Ok(None));
        assert_eq!(b.tied, vec![ids[0], ids[1]]);

        // both are right, continue
        start(&mut b, BingoCategory::Decade);
        assert!(b.answer(ids[2], Some("1990".into()), &h).is_err());
        b.answer(ids[0], Some("1990".into()), &h).unwrap();
        b.answer(ids[1], Some("1990".into()), &h).unwrap();
        assert!(!b.players[0].can_mark);
        assert_eq!(b.finish_round(), Ok(None));

        // both are wrong, continue
        start(&mut b, BingoCategory::Decade);
        b.answer(ids[0], None, &h).unwrap();
        b.answer(ids[1], None, &h).unwrap();
        assert_eq!(b.finish_round(), Ok(None));

        start(&mut b, BingoCategory::Decade);
        b.answer(ids[0], None, &h).unwrap();
        b.answer(ids[1], Some("1990".into()), &h).unwrap();
        assert_eq!(b.finish_round(), Ok(Some(ids[1])));
    }

    #[test]
    fn exact_years_erase_crosses() {
        let (mut b, ids) = game(2);
        let h = hit("a", "b", 1990);
        b.players[1].cells[7].marked = true;

        start(&mut b, BingoCategory::Within3Years);
        b.answer(ids[0], Some("1990".into()), &h).unwrap();
        b.answer(ids[1], Some("1991".into()), &h).unwrap();
        assert!(b.players[0].can_erase);
        assert!(!b.players[1].can_erase);
        assert!(b.erase(ids[0], Some((ids[0], 7))).is_err());
        assert!(b.erase(ids[0], Some((ids[1], 8))).is_err());
        b.erase(ids[0], Some((ids[1], 7))).unwrap();
        assert!(!b.players[1].cells[7].marked);
        assert!(b.erase(ids[0], None).is_err());
    }

    #[test]
    fn judging_overrules_the_server() {
        let (mut b, ids) = game(2);
        let h = hit("a", "Smells Like Teen Spirit", 1991);

        start(&mut b, BingoCategory::Title);
        b.answer(ids[0], Some("Teen Spirit".into()), &h).unwrap();
        b.answer(ids[1], None, &h).unwrap();
        assert_eq!(b.players[0].correct, Some(false));
        b.judge(ids[0], true).unwrap();
        assert!(b.players[0].can_mark);
        assert!(b.judge(ids[1], true).is_err());
    }

    #[test]
    fn leaving_players_dont_block_the_round() {
        let (mut b, ids) = game(3);
        let h = hit("a", "b", 1990);

        start(&mut b, BingoCategory::Decade);
        b.answer(ids[0], None, &h).unwrap();
        b.answer(ids[1], None, &h).unwrap();
        b.remove_player(ids[2], Some(&h));
        assert_eq!(b.phase, BingoPhase::Revealed);
    }
}
