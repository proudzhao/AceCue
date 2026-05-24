import type { SessionState } from "./types";

export function formatSessionState(state: SessionState): string {
  if (state.status === "listening") {
    return `listening via ${state.provider} · ${state.audio_source} · history ${state.history_session_id.slice(0, 8)}`;
  }

  if (state.status === "error") {
    const history = state.history_session_id
      ? ` · history ${state.history_session_id.slice(0, 8)}`
      : "";
    return `error: ${state.message}${history}`;
  }

  return state.status;
}

export function formatHistoryStart(timestampSeconds: number): string {
  return new Date(timestampSeconds * 1000).toLocaleString(undefined, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatDuration(durationSeconds?: number | null): string {
  if (durationSeconds === null || durationSeconds === undefined) {
    return "running";
  }

  if (durationSeconds < 60) {
    return `${durationSeconds}s`;
  }

  const minutes = Math.floor(durationSeconds / 60);
  const seconds = durationSeconds % 60;
  return `${minutes}m ${seconds}s`;
}
