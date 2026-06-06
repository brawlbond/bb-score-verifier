//! Input event recording and serialization.
//!
//! The client records every player interaction as a timestamped [`InputEvent`] and
//! submits the complete [`InputLog`] to the server at round end. The server replays
//! the log deterministically to compute the authoritative score.

/// The kind of a player input event.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    /// A key/button was pressed down.
    Press,
    /// A key/button was released.
    Release,
    /// A discrete tap (press + release at the same instant, e.g. touch input).
    Tap,
}

/// A single timestamped player input event.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InputEvent {
    /// Milliseconds since round start (client clock).
    pub timestamp_ms: u64,
    /// The type of input.
    pub kind: InputKind,
    /// The logical key identifier (e.g. `"Space"`, `"ArrowLeft"`, `"tap"`).
    pub key: String,
}

/// An ordered, append-only log of all input events for a single game round.
///
/// Serialized to JSON and transmitted from client to server after the round ends.
/// The server feeds this log into the deterministic replay engine to recover the
/// authoritative score.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct InputLog {
    /// All input events in chronological order.
    pub events: Vec<InputEvent>,
    /// Total round duration in milliseconds.
    pub duration_ms: u64,
}

impl InputLog {
    /// Creates an empty `InputLog`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an event to the log.
    ///
    /// Events should be pushed in ascending `timestamp_ms` order. The replay
    /// engine assumes chronological ordering.
    pub fn push(&mut self, event: InputEvent) {
        self.events.push(event);
    }

    /// Returns an iterator over events whose `timestamp_ms` falls within
    /// `[start_ms, end_ms]` (inclusive on both ends).
    pub fn events_in_window(
        &self,
        start_ms: u64,
        end_ms: u64,
    ) -> impl Iterator<Item = &InputEvent> {
        self.events
            .iter()
            .filter(move |e| e.timestamp_ms >= start_ms && e.timestamp_ms <= end_ms)
    }

    /// Serializes the log to a JSON string.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Deserializes an `InputLog` from a JSON string.
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_and_count() {
        let mut log = InputLog::new();
        log.push(InputEvent { timestamp_ms: 100, kind: InputKind::Tap, key: "Space".into() });
        log.push(InputEvent { timestamp_ms: 200, kind: InputKind::Press, key: "Space".into() });
        assert_eq!(log.events.len(), 2);
    }

    #[test]
    fn events_in_window_filter() {
        let mut log = InputLog::new();
        for ms in [50u64, 150, 250, 350] {
            log.push(InputEvent { timestamp_ms: ms, kind: InputKind::Tap, key: "A".into() });
        }
        let in_window: Vec<_> = log.events_in_window(100, 300).collect();
        assert_eq!(in_window.len(), 2);
        assert_eq!(in_window[0].timestamp_ms, 150);
        assert_eq!(in_window[1].timestamp_ms, 250);
    }

    #[test]
    fn json_roundtrip() {
        let mut log = InputLog::new();
        log.push(InputEvent { timestamp_ms: 42, kind: InputKind::Release, key: "X".into() });
        log.duration_ms = 5000;
        let json = log.to_json().unwrap();
        let restored = InputLog::from_json(&json).unwrap();
        assert_eq!(restored.events.len(), 1);
        assert_eq!(restored.duration_ms, 5000);
        assert_eq!(restored.events[0].kind, InputKind::Release);
    }
}
