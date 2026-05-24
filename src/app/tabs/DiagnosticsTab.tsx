import type { AudioCaptureReport, AudioDeviceInfo, MicrophoneStreamReport } from "../types";

type DiagnosticsTabProps = {
  backendMessage: string;
  eventMessage: string;
  asrStatus: string;
  llmStatus: string;
  audioStatus: string;
  audioDevices: AudioDeviceInfo[];
  audioReport: AudioCaptureReport | null;
  microphoneStreamReport: MicrophoneStreamReport | null;
  onCheckBackend: () => void;
  onEmitTestEvent: () => void;
  onOpenOverlay: () => void;
  onStartMockAsr: () => void;
  onStartFunAsrDebugFile: () => void;
  onStartMockLlm: () => void;
  onStartDeepSeekLlm: () => void;
  onListAudioDevices: () => void;
  onRecordMicrophoneDebug: () => void;
  onTestMicrophoneStream: () => void;
  onTestSystemAudioStream: () => void;
};

export function DiagnosticsTab({
  backendMessage,
  eventMessage,
  asrStatus,
  llmStatus,
  audioStatus,
  audioDevices,
  audioReport,
  microphoneStreamReport,
  onCheckBackend,
  onEmitTestEvent,
  onOpenOverlay,
  onStartMockAsr,
  onStartFunAsrDebugFile,
  onStartMockLlm,
  onStartDeepSeekLlm,
  onListAudioDevices,
  onRecordMicrophoneDebug,
  onTestMicrophoneStream,
  onTestSystemAudioStream,
}: DiagnosticsTabProps) {
  return (
    <div className="tab-panel diagnostics-grid">
      <section className="workspace-panel">
        <div>
          <p className="eyebrow">Backend smoke</p>
          <h2>基础事件验证</h2>
        </div>
        <div className="actions">
          <button type="button" onClick={onCheckBackend}>Check backend</button>
          <button type="button" onClick={onEmitTestEvent}>Emit test event</button>
          <button type="button" onClick={onOpenOverlay}>Open overlay</button>
        </div>
        <p className="backend-status">Backend: {backendMessage}</p>
        <p className="backend-status">Event: {eventMessage}</p>
      </section>

      <section className="workspace-panel">
        <div>
          <p className="eyebrow">Provider smoke</p>
          <h2>ASR / LLM 验证</h2>
        </div>
        <div className="actions">
          <button type="button" onClick={onStartMockAsr}>Start mock ASR</button>
          <button type="button" onClick={onStartFunAsrDebugFile}>Start Fun-ASR WAV</button>
          <button type="button" onClick={onStartMockLlm}>Start mock LLM</button>
          <button type="button" onClick={onStartDeepSeekLlm}>Start DeepSeek</button>
        </div>
        <p className="backend-status">ASR: {asrStatus}</p>
        <p className="backend-status">LLM: {llmStatus}</p>
      </section>

      <section className="workspace-panel">
        <div>
          <p className="eyebrow">Audio diagnostics</p>
          <h2>音频采样验证</h2>
        </div>
        <div className="actions">
          <button type="button" onClick={onListAudioDevices}>List input devices</button>
          <button type="button" onClick={onRecordMicrophoneDebug}>Record 3s WAV</button>
          <button type="button" onClick={onTestMicrophoneStream}>Test realtime stream</button>
          <button type="button" onClick={onTestSystemAudioStream}>Test system audio</button>
        </div>
        <p className="backend-status">Audio: {audioStatus}</p>
        {audioDevices.length > 0 ? (
          <ul className="device-list">
            {audioDevices.map((device) => (
              <li key={device.name}>
                {device.name}
                {device.is_default ? " · default" : ""}
              </li>
            ))}
          </ul>
        ) : null}
        {audioReport ? (
          <dl className="audio-report">
            <div>
              <dt>WAV</dt>
              <dd>{audioReport.output_path}</dd>
            </div>
            <div>
              <dt>Input</dt>
              <dd>{audioReport.input_sample_rate}Hz · {audioReport.input_channels} channel(s)</dd>
            </div>
            <div>
              <dt>Output</dt>
              <dd>
                {audioReport.output_sample_rate}Hz · {audioReport.output_channels} channel ·{" "}
                {audioReport.output_samples} samples
              </dd>
            </div>
            <div>
              <dt>Levels</dt>
              <dd>peak {audioReport.peak.toFixed(3)} · rms {audioReport.rms.toFixed(3)}</dd>
            </div>
          </dl>
        ) : null}
        {microphoneStreamReport ? (
          <dl className="audio-report">
            <div>
              <dt>Stream</dt>
              <dd>
                {microphoneStreamReport.frames} frame(s) · {microphoneStreamReport.samples} samples
                · {microphoneStreamReport.duration_seconds}s
              </dd>
            </div>
            <div>
              <dt>Format</dt>
              <dd>
                {microphoneStreamReport.sample_rate}Hz · {microphoneStreamReport.channels} channel
              </dd>
            </div>
            <div>
              <dt>Levels</dt>
              <dd>
                peak {microphoneStreamReport.peak.toFixed(3)} · rms{" "}
                {microphoneStreamReport.rms.toFixed(3)}
              </dd>
            </div>
          </dl>
        ) : null}
      </section>
    </div>
  );
}
