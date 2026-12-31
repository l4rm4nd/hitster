use rocket::tokio::sync::Notify;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// how long to wait before asking YouTube again. The last one is used for all further attempts.
const PAUSES: [Duration; 3] = [
    Duration::from_hours(1),
    Duration::from_hours(3),
    Duration::from_hours(6),
];

/// whether YouTube rejects this server in general, which doesn't say anything about the video
pub fn is_blocked(output: &str) -> bool {
    ["not a bot", "rate-limited by YouTube"]
        .iter()
        .any(|m| output.contains(m))
}

/// the permission to send a request to YouTube
pub struct Ticket {
    /// outdated tickets were handed out before YouTube started blocking
    epoch: u64,
    /// the only request while YouTube is blocking, in order to find out if it still does
    probe: bool,
}

#[derive(Default)]
struct State {
    epoch: u64,
    blocked_until: Option<Instant>,
    probing: bool,
    /// consecutive requests that were blocked
    failures: usize,
}

/// Stops all requests as soon as YouTube blocks this server, since any further request might
/// extend the block. A single request is allowed from time to time until YouTube responds again.
pub struct YouTubeGate {
    pauses: Vec<Duration>,
    state: Mutex<State>,
    changed: Notify,
}

impl Default for YouTubeGate {
    fn default() -> Self {
        Self::new(&PAUSES)
    }
}

impl YouTubeGate {
    fn new(pauses: &[Duration]) -> Self {
        Self {
            pauses: pauses.to_vec(),
            state: Mutex::default(),
            changed: Notify::new(),
        }
    }

    /// only get a ticket if YouTube isn't blocking
    pub fn try_enter(&self) -> Option<Ticket> {
        let state = self.state.lock().unwrap();

        state.blocked_until.is_none().then_some(Ticket {
            epoch: state.epoch,
            probe: false,
        })
    }

    /// wait until a request may be sent
    pub async fn enter(&self) -> Ticket {
        loop {
            // needs to exist before looking at the state to not miss any changes
            let changed = self.changed.notified();
            let pause = {
                let mut state = self.state.lock().unwrap();

                match state.blocked_until {
                    None => {
                        return Ticket {
                            epoch: state.epoch,
                            probe: false,
                        };
                    }
                    Some(_) if state.probing => None,
                    Some(until) => match until.checked_duration_since(Instant::now()) {
                        Some(pause) if !pause.is_zero() => Some(pause),
                        _ => {
                            state.probing = true;
                            return Ticket {
                                epoch: state.epoch,
                                probe: true,
                            };
                        }
                    },
                }
            };

            match pause {
                Some(pause) => rocket::tokio::time::sleep(pause).await,
                None => changed.await,
            }
        }
    }

    /// YouTube blocked the request. Returns the length of the pause, unless it is already known.
    pub fn blocked(&self, ticket: &Ticket) -> Option<Duration> {
        let mut state = self.state.lock().unwrap();

        if ticket.epoch != state.epoch {
            return None;
        }

        let pause = self.pauses[state.failures.min(self.pauses.len() - 1)];

        state.epoch += 1;
        state.failures += 1;
        state.probing = false;
        state.blocked_until = Some(Instant::now() + pause);
        self.changed.notify_waiters();

        Some(pause)
    }

    /// no request was sent after all, so somebody else needs to find out if YouTube is still blocking
    pub fn skipped(&self, ticket: &Ticket) {
        let mut state = self.state.lock().unwrap();

        if ticket.probe && ticket.epoch == state.epoch {
            state.probing = false;
            self.changed.notify_waiters();
        }
    }

    /// YouTube didn't block the request, even if it failed for any other reason. Returns whether
    /// this ended a pause.
    pub fn answered(&self, ticket: &Ticket) -> bool {
        let mut state = self.state.lock().unwrap();

        if ticket.epoch != state.epoch {
            return false;
        }

        state.failures = 0;

        if ticket.probe {
            state.probing = false;
            state.blocked_until = None;
            self.changed.notify_waiters();
        }

        ticket.probe
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rocket::tokio::{self, time::timeout};

    const SHORT: Duration = Duration::from_millis(50);
    const LONG: Duration = Duration::from_millis(400);

    async fn waits(gate: &YouTubeGate) -> bool {
        timeout(Duration::from_millis(10), gate.enter())
            .await
            .is_err()
    }

    #[test]
    fn recognizes_blocks() {
        assert!(is_blocked(
            "ERROR: [youtube] abc: Sign in to confirm you’re not a bot. This helps"
        ));
        assert!(!is_blocked(
            "ERROR: [youtube] abc: Sign in to confirm your age. This video may be"
        ));
        assert!(!is_blocked("ERROR: [youtube] abc: Video unavailable"));
    }

    #[rocket::async_test]
    async fn sends_a_single_request_after_a_pause() {
        let gate = YouTubeGate::new(&[SHORT, LONG]);
        let first = gate.enter().await;
        let second = gate.enter().await;

        assert_eq!(gate.blocked(&first), Some(SHORT));
        // running at the same time, so it must neither extend nor end the pause
        assert_eq!(gate.blocked(&second), None);
        assert!(!gate.answered(&second));
        assert!(gate.try_enter().is_none());
        assert!(waits(&gate).await);

        let probe = timeout(LONG, gate.enter()).await.unwrap();

        assert!(waits(&gate).await);
        assert_eq!(gate.blocked(&probe), Some(LONG));
        tokio::time::sleep(SHORT).await;
        assert!(waits(&gate).await);
    }

    #[rocket::async_test]
    async fn continues_as_soon_as_youtube_answers() {
        let gate = YouTubeGate::new(&[SHORT, LONG]);

        gate.blocked(&gate.enter().await);

        // unused requests must not end the pause, but allow another one
        gate.skipped(&gate.enter().await);
        assert!(gate.try_enter().is_none());

        let probe = gate.enter().await;
        let (_, ended) = tokio::join!(
            async { timeout(LONG, gate.enter()).await.unwrap() },
            async { gate.answered(&probe) }
        );

        assert!(ended);

        let ticket = gate.try_enter().unwrap();

        assert!(!gate.answered(&ticket));
        assert_eq!(gate.blocked(&ticket), Some(SHORT));
    }
}
