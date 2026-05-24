import { formatSessionState } from "./formatters";
import type { SessionState } from "./types";

type StatusStripProps = {
  sessionState: SessionState;
  audioSource: string;
  asrStatus: string;
  llmStatus: string;
  triggerPaused: boolean;
};

export function StatusStrip({
  sessionState,
  audioSource,
  asrStatus,
  llmStatus,
  triggerPaused,
}: StatusStripProps) {
  return (
    <header className="status-strip" aria-label="Current status">
      <StatusPill label="Session" value={formatSessionState(sessionState)} tone={sessionState.status} />
      <StatusPill label="Audio" value={audioSource} />
      <StatusPill label="ASR" value={asrStatus} />
      <StatusPill label="LLM" value={llmStatus} />
      <StatusPill
        label="Trigger"
        value={triggerPaused ? "paused" : "active"}
        tone={triggerPaused ? "warning" : "ok"}
      />
    </header>
  );
}

function StatusPill({
  label,
  value,
  tone = "neutral",
}: {
  label: string;
  value: string;
  tone?: string;
}) {
  return (
    <div className={`status-pill tone-${tone}`}>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}
