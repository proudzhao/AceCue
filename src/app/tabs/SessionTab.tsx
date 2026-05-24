import { formatSessionState } from "../formatters";
import type { AudioSource, ErrorNotice, SessionState } from "../types";

type SessionTabProps = {
  audioSource: AudioSource;
  onAudioSourceChange: (audioSource: AudioSource) => void;
  sessionState: SessionState;
  triggerPaused: boolean;
  configRole: string;
  configType: string;
  lastErrorNotice: ErrorNotice | null;
  onStartSession: () => void;
  onStopSession: () => void;
  onPauseTrigger: () => void;
  onResumeTrigger: () => void;
  onRerunAnswer: () => void;
  onOpenOverlay: () => void;
  onRetryLastError: () => void;
};

export function SessionTab({
  audioSource,
  onAudioSourceChange,
  sessionState,
  triggerPaused,
  configRole,
  configType,
  lastErrorNotice,
  onStartSession,
  onStopSession,
  onPauseTrigger,
  onResumeTrigger,
  onRerunAnswer,
  onOpenOverlay,
  onRetryLastError,
}: SessionTabProps) {
  return (
    <div className="tab-panel session-shell">
      <section className="workspace-panel session-control-panel">
        <div>
          <p className="eyebrow">Current session</p>
          <h2>实时面试控制</h2>
          <p>启动、暂停触发、重新生成答案和控制 overlay 都集中在这里。</p>
        </div>
        <div className="control-row">
          <label>
            <span>Audio source</span>
            <select
              value={audioSource}
              onChange={(event) => onAudioSourceChange(event.target.value as AudioSource)}
              disabled={sessionState.status === "listening"}
            >
              <option value="microphone">Microphone</option>
              <option value="system">System audio</option>
            </select>
          </label>
        </div>
        <div className="action-grid">
          <button className="primary-action" type="button" onClick={onStartSession}>
            Start session
          </button>
          <button type="button" onClick={onStopSession}>
            Stop session
          </button>
          <button
            type="button"
            onClick={onPauseTrigger}
            disabled={!triggerPaused && sessionState.status !== "listening"}
          >
            Pause trigger
          </button>
          <button type="button" onClick={onResumeTrigger} disabled={!triggerPaused}>
            Resume trigger
          </button>
          <button
            type="button"
            onClick={onRerunAnswer}
            disabled={sessionState.status !== "listening"}
          >
            Rerun answer
          </button>
          <button type="button" onClick={onOpenOverlay}>
            Show overlay
          </button>
        </div>
        <dl className="session-facts">
          <div>
            <dt>岗位</dt>
            <dd>{configRole.trim() || "未配置"}</dd>
          </div>
          <div>
            <dt>面试类型</dt>
            <dd>{configType}</dd>
          </div>
          <div>
            <dt>当前状态</dt>
            <dd>
              {formatSessionState(sessionState)} {triggerPaused ? "· trigger paused" : ""}
            </dd>
          </div>
        </dl>
        {lastErrorNotice ? (
          <div className="error-notice" role="status">
            <strong>{lastErrorNotice.title}</strong>
            <span>{lastErrorNotice.detail}</span>
            <span>{lastErrorNotice.recovery}</span>
            {lastErrorNotice.retryAction ? (
              <button type="button" onClick={onRetryLastError}>
                Retry
              </button>
            ) : null}
          </div>
        ) : null}
      </section>
    </div>
  );
}
