export type AudioDeviceInfo = {
  name: string;
  is_default: boolean;
};

export type AudioCaptureReport = {
  output_path: string;
  duration_seconds: number;
  input_sample_rate: number;
  input_channels: number;
  output_sample_rate: number;
  output_channels: number;
  output_samples: number;
  peak: number;
  rms: number;
};

export type MicrophoneStreamReport = {
  duration_seconds: number;
  frames: number;
  samples: number;
  sample_rate: number;
  channels: number;
  peak: number;
  rms: number;
};

export type AudioSource = "microphone" | "system";

export type Speaker = "interviewer" | "me";

export type ConnectionState =
  | { status: "connecting" }
  | { status: "connected" }
  | { status: "reconnecting"; attempt: number }
  | { status: "disconnected" };

export type AsrEvent =
  | {
      kind: "partial";
      text: string;
      timestamp_ms: number;
      speaker: Speaker;
    }
  | {
      kind: "final";
      text: string;
      timestamp_ms: number;
      confidence: number;
      speaker: Speaker;
    }
  | {
      kind: "sentence_end";
      text: string;
      timestamp_ms: number;
      speaker: Speaker;
    }
  | {
      kind: "connection_state";
      state: ConnectionState;
    }
  | {
      kind: "error";
      message: string;
    };

export type SessionState =
  | { status: "idle" }
  | { status: "listening"; provider: string; audio_source: string; history_session_id: string }
  | { status: "stopping"; history_session_id?: string | null }
  | { status: "error"; message: string; history_session_id?: string | null };

export type LlmEvent =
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

export type ErrorArea = "session" | "asr" | "llm" | "audio" | "keychain" | "config";
export type RetryAction = "start_session" | "check_keys" | "test_audio" | "rerun_answer";

export type ErrorNotice = {
  area: ErrorArea;
  title: string;
  detail: string;
  recovery: string;
  retryAction?: RetryAction;
};

export type HistorySessionSummary = {
  id: string;
  started_at: number;
  ended_at?: number | null;
  job_title?: string | null;
  mode: string;
  config_snapshot_json: string;
  duration_seconds?: number | null;
  transcript_count: number;
  answer_count: number;
};

export type TranscriptRecord = {
  id: string;
  timestamp_ms: number;
  speaker: string;
  text: string;
  is_final: boolean;
  confidence?: number | null;
};

export type AnswerRecord = {
  id: string;
  trigger_timestamp_ms: number;
  context_snapshot: string;
  answer_text: string;
  llm_provider: string;
  llm_model: string;
  usage_input_tokens?: number | null;
  usage_output_tokens?: number | null;
};

export type HistorySessionDetail = {
  session: HistorySessionSummary;
  transcripts: TranscriptRecord[];
  answers: AnswerRecord[];
};

export type ShortcutBinding = {
  action: string;
  accelerator: string;
  description: string;
};

export type ShortcutStatus = {
  registered: ShortcutBinding[];
  failures: string[];
};

export type OverlayVisibilityStatus = {
  exists: boolean;
  visible: boolean;
  always_on_top: boolean;
  opacity: number;
};

export type KeyInfo = {
  stored: boolean;
  preview: string;
};

export type KeychainStatus = {
  dashscope: KeyInfo;
  deepseek: KeyInfo;
};

export type KeyValidation = {
  valid: boolean;
  message: string;
};

export type InterviewConfig = {
  role_title: string;
  interview_type: string;
  job_description: string;
  candidate_background: string;
  answer_style: string;
  llm_model: string;
  temperature: number;
};

export type OnboardingState = {
  completed: boolean;
  completed_at?: number | null;
  skipped_steps: string[];
};

export type AppTab = "session" | "config" | "history" | "settings" | "diagnostics";
