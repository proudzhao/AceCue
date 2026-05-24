import { getCurrentWindow } from "@tauri-apps/api/window";
import type { CSSProperties } from "react";
import { selectOverlayAnswer, selectOverlayTranscript } from "./overlaySelectors";

type OverlayPreviewProps = {
  mode: "preview" | "window";
  opacity: number;
  onOpacityChange?: (opacity: number) => void;
  asrEvents?: AsrEvent[];
  asrStatus?: string;
  llmEvents?: LlmEvent[];
  llmStatus?: string;
  triggerPaused?: boolean;
};

type OverlayStyle = CSSProperties & {
  "--overlay-opacity": number;
};

type AsrEvent =
  | {
      kind: "partial";
      text: string;
      timestamp_ms: number;
      speaker: "interviewer" | "me";
    }
  | {
      kind: "final";
      text: string;
      timestamp_ms: number;
      confidence: number;
      speaker: "interviewer" | "me";
    }
  | {
      kind: "sentence_end";
      text: string;
      timestamp_ms: number;
      speaker: "interviewer" | "me";
    }
  | {
      kind: "connection_state";
      state: { status: string; attempt?: number };
    }
  | {
      kind: "error";
      message: string;
    };

type LlmEvent =
  | {
      kind: "started";
      trigger_timestamp_ms: number;
    }
  | {
      kind: "delta";
      text: string;
    }
  | {
      kind: "done";
      usage: {
        input_tokens: number;
        output_tokens: number;
      };
    }
  | {
      kind: "cancelled";
      reason: string;
    }
  | {
      kind: "error";
      message: string;
    };

export function OverlayPreview({
  mode,
  opacity,
  onOpacityChange,
  asrEvents = [],
  asrStatus = "Not started",
  llmEvents = [],
  llmStatus = "Not started",
  triggerPaused = false,
}: OverlayPreviewProps) {
  const isWindow = mode === "window";
  const transcript = selectOverlayTranscript(asrEvents);
  const answer = selectOverlayAnswer(llmEvents);
  const titleStatus = formatTitleStatus(asrStatus);

  async function startDrag() {
    if (isWindow) {
      await getCurrentWindow().startDragging();
    }
  }

  return (
    <section
      className="overlay-preview"
      aria-label={isWindow ? "AceCue overlay" : "Overlay preview"}
      style={{ "--overlay-opacity": opacity } as OverlayStyle}
    >
      <div
        className="overlay-titlebar"
        onMouseDown={startDrag}
        role={isWindow ? "toolbar" : undefined}
      >
        <div className="recording-cluster">
          <span className="recording-dot" />
          <span>{titleStatus}</span>
        </div>
        <span className="session-name">Backend Engineer · Technical</span>
        <span className="stealth-badge">Stealth</span>
      </div>
      <div className="transcript-pane">
        <div className="pane-heading">
          <span>Current question</span>
          <span>{asrStatus}</span>
        </div>
        {transcript.currentQuestion ? (
          <p className="transcript-line" key={transcript.currentQuestion.id}>
            <strong>面试官</strong>
            {transcript.currentQuestion.text}
          </p>
        ) : (
          <p className="transcript-empty">等待面试官问题。</p>
        )}
      </div>
      <div className="answer-pane">
        <div className="pane-heading">
          <span>Answer cue{triggerPaused ? " (paused)" : ""}</span>
          <span>{llmStatus}</span>
        </div>
        {answer.status === "empty" ? (
          <div className="answer-empty">
            <strong>等待问题触发</strong>
            <span>答案会以结论、要点和展开思路显示。</span>
          </div>
        ) : (
          <div className={`answer-cue answer-${answer.status}`}>
            {answer.headline ? <p className="answer-headline">{answer.headline}</p> : null}
            {answer.bullets.length > 0 ? (
              <ul className="answer-bullets">
                {answer.bullets.map((item, index) => (
                  <li key={`${index}-${item.slice(0, 28)}`}>{item}</li>
                ))}
              </ul>
            ) : null}
            {answer.sections.map((section) => (
              <section className="answer-section" key={section.title}>
                <strong>{section.title}</strong>
                {section.items.map((item, index) => (
                  <p key={`${section.title}-${index}-${item.slice(0, 24)}`}>{item}</p>
                ))}
              </section>
            ))}
            {answer.bullets.length === 0 && answer.sections.length === 0 ? (
              <p className="answer-text">{answer.rawText}</p>
            ) : null}
          </div>
        )}
      </div>
      {!isWindow ? (
        <div className="overlay-controls">
          <label htmlFor="overlay-opacity">Opacity</label>
          <input
            id="overlay-opacity"
            min="0.3"
            max="1"
            step="0.01"
            type="range"
            value={opacity}
            onChange={(event) => onOpacityChange?.(Number(event.currentTarget.value))}
          />
          <span>{Math.round(opacity * 100)}%</span>
        </div>
      ) : null}
    </section>
  );
}

function formatTitleStatus(status: string): string {
  if (status === "partial" || status === "final" || status === "sentence_end") {
    return "ASR live";
  }

  if (status.length > 18) {
    return status.slice(0, 17).trimEnd() + "...";
  }

  return status;
}
