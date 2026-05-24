use super::TRANSCRIPT_WINDOW_MS;

#[derive(Default)]
pub(super) struct TranscriptBuffer {
    entries: Vec<TranscriptEntry>,
}

struct TranscriptEntry {
    timestamp_ms: u64,
    text: String,
}

impl TranscriptBuffer {
    pub(super) fn push_sentence(&mut self, timestamp_ms: u64, text: String) {
        self.entries.push(TranscriptEntry { timestamp_ms, text });
        self.retain_recent(timestamp_ms);
    }

    pub(super) fn recent_context(&mut self, timestamp_ms: u64) -> String {
        self.retain_recent(timestamp_ms);
        self.entries
            .iter()
            .map(|entry| entry.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn recent_context_latest(&mut self) -> Option<(u64, String)> {
        let timestamp_ms = self.entries.last()?.timestamp_ms;
        let context = self.recent_context(timestamp_ms);
        if context.trim().is_empty() {
            None
        } else {
            Some((timestamp_ms, context))
        }
    }

    fn retain_recent(&mut self, timestamp_ms: u64) {
        let cutoff = timestamp_ms.saturating_sub(TRANSCRIPT_WINDOW_MS);
        self.entries.retain(|entry| entry.timestamp_ms >= cutoff);
    }
}
