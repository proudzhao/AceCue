import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { CSSProperties } from "react";
import { useEffect, useState } from "react";
import { OverlayPreview } from "../features/overlay/OverlayPreview";
import { MainLayout } from "./MainLayout";
import { OnboardingFlow } from "./onboarding/OnboardingFlow";
import { DiagnosticsTab } from "./tabs/DiagnosticsTab";
import { HistoryTab } from "./tabs/HistoryTab";
import { InterviewConfigTab } from "./tabs/InterviewConfigTab";
import { SessionTab } from "./tabs/SessionTab";
import { SettingsTab } from "./tabs/SettingsTab";
import { classifyOperationalError } from "./operationalErrors";
import type {
  AppTab,
  AsrEvent,
  AudioSource,
  AudioCaptureReport,
  AudioDeviceInfo,
  ErrorArea,
  ErrorNotice,
  HistorySessionDetail,
  HistorySessionSummary,
  InterviewConfig,
  KeychainStatus,
  KeyValidation,
  LlmEvent,
  MicrophoneStreamReport,
  OnboardingState,
  OverlayVisibilityStatus,
  RetryAction,
  SessionState,
  ShortcutStatus,
} from "./types";

type OverlayStyle = CSSProperties & {
  "--overlay-opacity": number;
};

export function App() {
  const [activeTab, setActiveTab] = useState<AppTab>("session");
  const [backendMessage, setBackendMessage] = useState<string>("Not checked yet");
  const [eventMessage, setEventMessage] = useState<string>("No events yet");
  const [overlayOpacity, setOverlayOpacity] = useState<number>(0.86);
  const [audioDevices, setAudioDevices] = useState<AudioDeviceInfo[]>([]);
  const [audioReport, setAudioReport] = useState<AudioCaptureReport | null>(null);
  const [microphoneStreamReport, setMicrophoneStreamReport] =
    useState<MicrophoneStreamReport | null>(null);
  const [audioStatus, setAudioStatus] = useState<string>("Not checked yet");
  const [asrEvents, setAsrEvents] = useState<AsrEvent[]>([]);
  const [asrStatus, setAsrStatus] = useState<string>("Not started");
  const [llmEvents, setLlmEvents] = useState<LlmEvent[]>([]);
  const [llmStatus, setLlmStatus] = useState<string>("Not started");
  const [sessionState, setSessionState] = useState<SessionState>({ status: "idle" });
  const [triggerPaused, setTriggerPaused] = useState<boolean>(false);
  const [audioSource, setAudioSource] = useState<AudioSource>("microphone");
  const [dashscopeKey, setDashscopeKey] = useState<string>("");
  const [deepseekKey, setDeepseekKey] = useState<string>("");
  const [keyStatus, setKeyStatus] = useState<string>("Not checked");
  const [keychainStatus, setKeychainStatus] = useState<KeychainStatus | null>(null);
  const [configRole, setConfigRole] = useState<string>("");
  const [configType, setConfigType] = useState<string>("technical");
  const [configJD, setConfigJD] = useState<string>("");
  const [configBackground, setConfigBackground] = useState<string>("");
  const [configStatus, setConfigStatus] = useState<string>("Not saved");
  const [historySessions, setHistorySessions] = useState<HistorySessionSummary[]>([]);
  const [historyStatus, setHistoryStatus] = useState<string>("Not loaded");
  const [selectedHistoryId, setSelectedHistoryId] = useState<string | null>(null);
  const [historyDetail, setHistoryDetail] = useState<HistorySessionDetail | null>(null);
  const [historyExportPath, setHistoryExportPath] = useState<string>("");
  const [historySearchQuery, setHistorySearchQuery] = useState<string>("");
  const [shortcutStatus, setShortcutStatus] = useState<ShortcutStatus | null>(null);
  const [overlayVisibility, setOverlayVisibility] = useState<OverlayVisibilityStatus | null>(null);
  const [stealthRehearsalStatus, setStealthRehearsalStatus] =
    useState<string>("Not checked");
  const [lastErrorNotice, setLastErrorNotice] = useState<ErrorNotice | null>(null);
  const [onboardingState, setOnboardingState] = useState<OnboardingState | null>(null);
  const [onboardingLoaded, setOnboardingLoaded] = useState<boolean>(false);
  const currentWindow = getCurrentWindow();
  const isOverlay = currentWindow.label === "overlay";

  useEffect(() => {
    const unlisten = listen<string>("acecue://test-event", (event) => {
      setEventMessage(event.payload);
    });
    const unlistenAsr = listen<AsrEvent>("acecue://asr-event", (event) => {
      setAsrEvents((current) => {
        if (isNewFinalInterviewerQuestion(current, event.payload)) {
          setLlmEvents([]);
        }

        return [...current.slice(-24), event.payload];
      });

      if (event.payload.kind === "connection_state") {
        setAsrStatus(event.payload.state.status);
      } else if (event.payload.kind === "error") {
        const notice = classifyOperationalError(event.payload.message, "asr");
        setAsrStatus(notice.title);
        setLastErrorNotice(notice);
      } else {
        setAsrStatus(event.payload.kind);
      }
    });
    const unlistenSession = listen<SessionState>("acecue://session-state", (event) => {
      setSessionState(event.payload);
      if (event.payload.status === "error") {
        setLastErrorNotice(classifyOperationalError(event.payload.message, "session"));
      }
    });
    const unlistenTrigger = listen<{ paused: boolean }>("acecue://trigger-state", (event) => {
      setTriggerPaused(event.payload.paused);
    });
    const unlistenLlm = listen<LlmEvent>("acecue://llm-event", (event) => {
      setLlmEvents((current) => {
        if (event.payload.kind === "started") {
          return [event.payload];
        }

        if (event.payload.kind === "delta" && hasTerminalLlmEvent(current)) {
          return [event.payload];
        }

        return [...current, event.payload];
      });

      if (event.payload.kind === "started") {
        setLlmStatus("thinking...");
      } else if (event.payload.kind === "delta") {
        setLlmStatus("streaming");
      } else if (event.payload.kind === "done") {
        setLlmStatus(
          `done · ${event.payload.usage.input_tokens}/${event.payload.usage.output_tokens} tokens`,
        );
      } else if (event.payload.kind === "cancelled") {
        setLlmStatus(`cancelled: ${event.payload.reason}`);
      } else {
        const notice = classifyOperationalError(event.payload.message, "llm");
        setLlmStatus(notice.title);
        setLastErrorNotice(notice);
      }
    });

    invoke<SessionState>("get_session_state")
      .then(setSessionState)
      .catch(() => {
        const message = "failed to read session state";
        setSessionState({ status: "error", message });
        setLastErrorNotice(classifyOperationalError(message, "session"));
      });
    refreshHistory();
    refreshShortcutStatus();
    fetchConfig();
    checkKeyStatus();
    if (!isOverlay) {
      refreshOnboardingState();
    }

    return () => {
      unlisten.then((dispose) => dispose());
      unlistenAsr.then((dispose) => dispose());
      unlistenSession.then((dispose) => dispose());
      unlistenTrigger.then((dispose) => dispose());
      unlistenLlm.then((dispose) => dispose());
    };
  }, []);

  async function checkBackend() {
    const message = await invoke<string>("ping");
    setBackendMessage(message);
  }

  async function openOverlay() {
    await invoke("open_overlay_window");
    await applyOverlayOpacity(overlayOpacity);
    await checkOverlayVisibility();
  }

  async function emitTestEvent() {
    await invoke("emit_test_event");
  }

  async function listAudioDevices() {
    try {
      setAudioStatus("Reading input devices...");
      const devices = await invoke<AudioDeviceInfo[]>("list_audio_input_devices");
      setAudioDevices(devices);
      setAudioStatus(`Found ${devices.length} input device(s)`);
    } catch (error) {
      recordError(error, "audio", "test_audio");
    }
  }

  async function recordMicrophoneDebug() {
    try {
      setAudioStatus("Recording microphone for 3 seconds...");
      const report = await invoke<AudioCaptureReport>("record_microphone_debug", {
        seconds: 3,
      });
      setAudioReport(report);
      setAudioStatus("Microphone debug WAV written");
    } catch (error) {
      recordError(error, "audio", "test_audio");
    }
  }

  async function testMicrophoneStream() {
    try {
      setAudioStatus("Streaming microphone frames for 3 seconds...");
      const report = await invoke<MicrophoneStreamReport>("test_microphone_stream", {
        seconds: 3,
      });
      setMicrophoneStreamReport(report);
      setAudioStatus(`Microphone stream received ${report.frames} frame(s)`);
    } catch (error) {
      recordError(error, "audio", "test_audio");
    }
  }

  async function testSystemAudioStream() {
    try {
      setAudioStatus("Streaming system audio for 3 seconds...");
      const report = await invoke<MicrophoneStreamReport>("test_system_audio_stream", {
        seconds: 3,
      });
      setMicrophoneStreamReport(report);
      setAudioStatus(`System audio stream received ${report.frames} frame(s)`);
    } catch (error) {
      recordError(error, "audio", "test_audio");
    }
  }

  async function startMockAsr() {
    setAsrEvents([]);
    setAsrStatus("starting mock stream...");
    try {
      await invoke("start_mock_asr_stream");
    } catch (error) {
      recordError(error, "asr", "start_session");
    }
  }

  async function startFunAsrDebugFile() {
    setAsrEvents([]);
    setAsrStatus("starting Fun-ASR debug file...");
    try {
      await invoke("start_fun_asr_debug_file");
    } catch (error) {
      recordError(error, "asr", "start_session");
    }
  }

  async function startMockLlm() {
    setLlmEvents([]);
    setLlmStatus("starting mock LLM...");
    try {
      await invoke("start_mock_llm_stream");
    } catch (error) {
      recordError(error, "llm", "rerun_answer");
    }
  }

  async function startDeepSeekLlm() {
    setLlmEvents([]);
    setLlmStatus("starting DeepSeek...");
    try {
      await invoke("start_deepseek_llm_stream");
    } catch (error) {
      recordError(error, "llm", "rerun_answer");
    }
  }

  async function startSession() {
    setAsrEvents([]);
    setAsrStatus("starting session...");
    setLastErrorNotice(null);
    try {
      await invoke("start_session", { audioSource });
      await openOverlay();
    } catch (error) {
      recordError(error, "session", "start_session");
    }
  }

  async function stopSession() {
    try {
      await invoke("stop_session");
      await refreshHistory();
    } catch (error) {
      recordError(error, "session", "start_session");
    }
  }

  async function pauseTrigger() {
    try {
      await invoke("pause_trigger");
    } catch (error) {
      recordError(error, "session", "start_session");
    }
  }

  async function resumeTrigger() {
    try {
      await invoke("resume_trigger");
    } catch (error) {
      recordError(error, "session", "start_session");
    }
  }

  async function rerunAnswer() {
    setLlmEvents([]);
    setLlmStatus("rerunning answer...");
    try {
      await invoke("rerun_answer");
    } catch (error) {
      recordError(error, "llm", "rerun_answer");
    }
  }

  async function checkKeyStatus() {
    try {
      const status = await invoke<KeychainStatus>("get_keychain_status");
      setKeychainStatus(status);
      const ds = status.dashscope.stored
        ? `DashScope: ${status.dashscope.preview}`
        : "DashScope: not stored";
      const ds2 = status.deepseek.stored
        ? `DeepSeek: ${status.deepseek.preview}`
        : "DeepSeek: not stored";
      setKeyStatus(`${ds} · ${ds2}`);
    } catch (error) {
      recordError(error, "keychain", "check_keys");
    }
  }

  async function saveDashscopeKey() {
    try {
      if (!dashscopeKey.trim()) {
        setKeyStatus("DashScope key is empty");
        return;
      }
      setKeyStatus("Saving DashScope key...");
      await invoke("save_keychain_dashscope", { key: dashscopeKey });
      setDashscopeKey("");
      setKeyStatus("DashScope key saved to Keychain");
      await checkKeyStatus();
    } catch (error) {
      recordError(error, "keychain", "check_keys");
    }
  }

  async function saveDeepseekKey() {
    try {
      if (!deepseekKey.trim()) {
        setKeyStatus("DeepSeek key is empty");
        return;
      }
      setKeyStatus("Saving DeepSeek key...");
      await invoke("save_keychain_deepseek", { key: deepseekKey });
      setDeepseekKey("");
      setKeyStatus("DeepSeek key saved to Keychain");
      await checkKeyStatus();
    } catch (error) {
      recordError(error, "keychain", "check_keys");
    }
  }

  async function deleteDeepseekKey() {
    try {
      await invoke("delete_keychain_deepseek");
      setKeyStatus("DeepSeek key deleted");
      await checkKeyStatus();
    } catch (error) {
      recordError(error, "keychain", "check_keys");
    }
  }

  async function testDashscopeKey() {
    try {
      setKeyStatus("Testing DashScope key...");
      const result = await invoke<KeyValidation>("test_dashscope_connectivity", {
        key: dashscopeKey,
      });
      setKeyStatus(
        result.valid
          ? `DashScope: ${result.message}`
          : `DashScope FAILED: ${result.message}`,
      );
    } catch (error) {
      recordError(error, "keychain", "check_keys");
    }
  }

  async function testDeepseekKey() {
    try {
      setKeyStatus("Testing DeepSeek key...");
      const result = await invoke<KeyValidation>("test_deepseek_connectivity", {
        key: deepseekKey,
      });
      setKeyStatus(
        result.valid
          ? `DeepSeek: ${result.message}`
          : `DeepSeek FAILED: ${result.message}`,
      );
    } catch (error) {
      recordError(error, "keychain", "check_keys");
    }
  }

  async function deleteDashscopeKey() {
    try {
      await invoke("delete_keychain_dashscope");
      setKeyStatus("DashScope key deleted");
      await checkKeyStatus();
    } catch (error) {
      recordError(error, "keychain", "check_keys");
    }
  }

  async function fetchConfig() {
    try {
      const config = await invoke<InterviewConfig>("get_interview_config");
      setConfigRole(config.role_title);
      setConfigType(config.interview_type);
      setConfigJD(config.job_description);
      setConfigBackground(config.candidate_background);
      setConfigStatus("Loaded from memory");
    } catch (error) {
      recordError(error, "config");
    }
  }

  async function saveConfig() {
    try {
      setConfigStatus("Saving...");
      await invoke("update_interview_config", {
        config: {
          role_title: configRole,
          interview_type: configType,
          job_description: configJD,
          candidate_background: configBackground,
          answer_style: "concise_bullets",
          llm_model: "deepseek-chat",
          temperature: 0.3,
        },
      });
      setConfigStatus("Config saved ✓");
    } catch (error) {
      recordError(error, "config");
    }
  }

  async function refreshHistory() {
    try {
      setHistoryStatus("Loading history...");
      const sessions = await invoke<HistorySessionSummary[]>("list_history_sessions", {
        limit: 20,
      });
      setHistorySessions(sessions);
      if (selectedHistoryId && !sessions.some((session) => session.id === selectedHistoryId)) {
        setSelectedHistoryId(null);
        setHistoryDetail(null);
      }
      setHistoryStatus(
        sessions.length === 0
          ? "No history yet"
          : `Loaded ${sessions.length} session(s)`,
      );
    } catch (error) {
      setHistoryStatus(`History failed: ${String(error)}`);
    }
  }

  async function openHistoryDetail(historySessionId: string) {
    try {
      setSelectedHistoryId(historySessionId);
      setHistoryExportPath("");
      setHistoryStatus("Loading history detail...");
      const detail = await invoke<HistorySessionDetail | null>("get_history_detail", {
        historySessionId,
      });
      setHistoryDetail(detail);
      setHistoryStatus(detail ? "History detail loaded" : "History session not found");
    } catch (error) {
      setHistoryStatus(`Detail failed: ${String(error)}`);
    }
  }

  async function exportSelectedHistory() {
    if (!selectedHistoryId) {
      return;
    }

    try {
      setHistoryStatus("Exporting markdown...");
      const path = await invoke<string>("export_history_markdown", {
        historySessionId: selectedHistoryId,
      });
      setHistoryExportPath(path);
      setHistoryStatus("Markdown exported");
    } catch (error) {
      setHistoryStatus(`Export failed: ${String(error)}`);
    }
  }

  async function renameHistorySession(historySessionId: string, currentTitle: string) {
    const nextTitle = currentTitle.trim();

    try {
      setHistoryStatus("Renaming history session...");
      await invoke("rename_history_session", {
        historySessionId,
        title: nextTitle,
      });
      await refreshHistory();
      if (selectedHistoryId === historySessionId) {
        await openHistoryDetail(historySessionId);
      }
      setHistoryStatus("History session renamed");
    } catch (error) {
      setHistoryStatus(`Rename failed: ${String(error)}`);
    }
  }

  async function deleteHistorySession(historySessionId: string) {
    try {
      setHistoryStatus("Deleting history session...");
      await invoke("delete_history_session", { historySessionId });
      if (selectedHistoryId === historySessionId) {
        setSelectedHistoryId(null);
        setHistoryDetail(null);
        setHistoryExportPath("");
      }
      await refreshHistory();
      setHistoryStatus("History session deleted");
    } catch (error) {
      setHistoryStatus(`Delete failed: ${String(error)}`);
    }
  }

  async function refreshShortcutStatus() {
    try {
      const status = await invoke<ShortcutStatus>("get_global_shortcut_status");
      setShortcutStatus(status);
    } catch {
      setShortcutStatus({
        registered: [],
        failures: ["Failed to read global shortcut status"],
      });
    }
  }

  async function checkOverlayVisibility() {
    try {
      const status = await invoke<OverlayVisibilityStatus>("get_overlay_visibility");
      setOverlayVisibility(status);
      setStealthRehearsalStatus(
        status.visible
          ? `Overlay visible · opacity ${Math.round(status.opacity * 100)}%`
          : status.exists
            ? "Overlay exists but hidden"
            : "Overlay window not created",
      );
    } catch (error) {
      setStealthRehearsalStatus(`Visibility check failed: ${String(error)}`);
    }
  }

  async function emergencyHideOverlay(pauseTriggerAfterHide: boolean) {
    try {
      await invoke("emergency_hide_overlay", { pauseTrigger: pauseTriggerAfterHide });
      await checkOverlayVisibility();
      setStealthRehearsalStatus(
        pauseTriggerAfterHide
          ? "Emergency hide applied · trigger paused"
          : "Emergency hide applied",
      );
    } catch (error) {
      setStealthRehearsalStatus(`Emergency hide failed: ${String(error)}`);
    }
  }

  async function updateOverlayOpacity(nextOpacity: number) {
    setOverlayOpacity(nextOpacity);
    await applyOverlayOpacity(nextOpacity);
  }

  async function applyOverlayOpacity(nextOpacity: number) {
    try {
      await invoke("set_overlay_opacity", { opacity: nextOpacity });
    } catch (error) {
      if (!String(error).includes("overlay window is not open")) {
        recordError(error, "session");
      }
    }
  }

  async function refreshOnboardingState() {
    try {
      const state = await invoke<OnboardingState>("get_onboarding_state");
      setOnboardingState(state);
    } catch (error) {
      setLastErrorNotice(classifyOperationalError(String(error), "config"));
      setOnboardingState({ completed: false, completed_at: null, skipped_steps: [] });
    } finally {
      setOnboardingLoaded(true);
    }
  }

  async function completeOnboarding(skippedSteps: string[]) {
    const state = await invoke<OnboardingState>("complete_onboarding", {
      request: {
        skipped_steps: skippedSteps,
      },
    });
    setOnboardingState(state);
    setOnboardingLoaded(true);
  }

  function recordError(error: unknown, area: ErrorArea, retryAction?: RetryAction) {
    const notice = classifyOperationalError(String(error), area, retryAction);
    setLastErrorNotice(notice);

    if (area === "audio") {
      setAudioStatus(notice.title);
    } else if (area === "asr") {
      setAsrStatus(notice.title);
    } else if (area === "llm") {
      setLlmStatus(notice.title);
    } else if (area === "keychain") {
      setKeyStatus(notice.title);
    } else if (area === "config") {
      setConfigStatus(notice.title);
    } else {
      setSessionState({ status: "error", message: notice.title });
    }
  }

  async function retryLastError() {
    if (!lastErrorNotice?.retryAction) {
      return;
    }

    if (lastErrorNotice.retryAction === "start_session") {
      await startSession();
    } else if (lastErrorNotice.retryAction === "check_keys") {
      await checkKeyStatus();
    } else if (lastErrorNotice.retryAction === "test_audio") {
      if (audioSource === "system") {
        await testSystemAudioStream();
      } else {
        await testMicrophoneStream();
      }
    } else if (lastErrorNotice.retryAction === "rerun_answer") {
      await rerunAnswer();
    }
  }

  if (isOverlay) {
    return (
      <main
        className="overlay-window"
        style={{ "--overlay-opacity": overlayOpacity } as OverlayStyle}
      >
        <OverlayPreview
          mode="window"
          opacity={overlayOpacity}
          onOpacityChange={updateOverlayOpacity}
          asrEvents={asrEvents}
          asrStatus={asrStatus}
          llmEvents={llmEvents}
          llmStatus={llmStatus}
          triggerPaused={triggerPaused}
        />
      </main>
    );
  }

  if (!onboardingLoaded) {
    return (
      <main className="onboarding-shell onboarding-loading">
        <section className="workspace-panel">
          <p className="eyebrow">AceCue Setup</p>
          <h1>正在读取首次启动状态</h1>
          <p className="backend-status">Loading encrypted local settings...</p>
        </section>
      </main>
    );
  }

  if (!onboardingState?.completed) {
    return (
      <OnboardingFlow
        onboardingState={onboardingState}
        dashscopeKey={dashscopeKey}
        deepseekKey={deepseekKey}
        keyStatus={keyStatus}
        keychainStatus={keychainStatus}
        audioStatus={audioStatus}
        sessionState={sessionState}
        configRole={configRole}
        configType={configType}
        configJD={configJD}
        configBackground={configBackground}
        configStatus={configStatus}
        audioSource={audioSource}
        onDashscopeKeyChange={setDashscopeKey}
        onDeepseekKeyChange={setDeepseekKey}
        onSaveDashscopeKey={saveDashscopeKey}
        onSaveDeepseekKey={saveDeepseekKey}
        onCheckKeyStatus={checkKeyStatus}
        onListAudioDevices={listAudioDevices}
        onTestMicrophoneStream={testMicrophoneStream}
        onTestSystemAudioStream={testSystemAudioStream}
        onOpenOverlay={openOverlay}
        onAudioSourceChange={setAudioSource}
        onConfigRoleChange={setConfigRole}
        onConfigTypeChange={setConfigType}
        onConfigJDChange={setConfigJD}
        onConfigBackgroundChange={setConfigBackground}
        onSaveConfig={saveConfig}
        onComplete={completeOnboarding}
      />
    );
  }

  return (
    <MainLayout
      activeTab={activeTab}
      onTabChange={setActiveTab}
      sessionState={sessionState}
      audioSource={audioSource}
      asrStatus={asrStatus}
      llmStatus={llmStatus}
      triggerPaused={triggerPaused}
    >
      {activeTab === "session" ? (
        <SessionTab
          audioSource={audioSource}
          onAudioSourceChange={setAudioSource}
          sessionState={sessionState}
          triggerPaused={triggerPaused}
          configRole={configRole}
          configType={configType}
          lastErrorNotice={lastErrorNotice}
          onStartSession={startSession}
          onStopSession={stopSession}
          onPauseTrigger={pauseTrigger}
          onResumeTrigger={resumeTrigger}
          onRerunAnswer={rerunAnswer}
          onOpenOverlay={openOverlay}
          onRetryLastError={retryLastError}
        />
      ) : null}

      {activeTab === "config" ? (
        <InterviewConfigTab
          configRole={configRole}
          configType={configType}
          configJD={configJD}
          configBackground={configBackground}
          configStatus={configStatus}
          onConfigRoleChange={setConfigRole}
          onConfigTypeChange={setConfigType}
          onConfigJDChange={setConfigJD}
          onConfigBackgroundChange={setConfigBackground}
          onFetchConfig={fetchConfig}
          onSaveConfig={saveConfig}
        />
      ) : null}

      {activeTab === "history" ? (
        <HistoryTab
          historySessions={historySessions}
          historyStatus={historyStatus}
          selectedHistoryId={selectedHistoryId}
          historyDetail={historyDetail}
          historyExportPath={historyExportPath}
          historySearchQuery={historySearchQuery}
          onHistorySearchQueryChange={setHistorySearchQuery}
          onRefreshHistory={refreshHistory}
          onOpenHistoryDetail={openHistoryDetail}
          onExportSelectedHistory={exportSelectedHistory}
          onRenameHistorySession={renameHistorySession}
          onDeleteHistorySession={deleteHistorySession}
        />
      ) : null}

      {activeTab === "settings" ? (
        <SettingsTab
          dashscopeKey={dashscopeKey}
          deepseekKey={deepseekKey}
          keyStatus={keyStatus}
          shortcutStatus={shortcutStatus}
          overlayVisibility={overlayVisibility}
          stealthRehearsalStatus={stealthRehearsalStatus}
          overlayOpacity={overlayOpacity}
          onDashscopeKeyChange={setDashscopeKey}
          onDeepseekKeyChange={setDeepseekKey}
          onTestDashscopeKey={testDashscopeKey}
          onSaveDashscopeKey={saveDashscopeKey}
          onDeleteDashscopeKey={deleteDashscopeKey}
          onTestDeepseekKey={testDeepseekKey}
          onSaveDeepseekKey={saveDeepseekKey}
          onDeleteDeepseekKey={deleteDeepseekKey}
          onCheckKeyStatus={checkKeyStatus}
          onRefreshShortcutStatus={refreshShortcutStatus}
          onOpenOverlay={openOverlay}
          onCheckOverlayVisibility={checkOverlayVisibility}
          onEmergencyHideOverlay={emergencyHideOverlay}
          onOverlayOpacityChange={updateOverlayOpacity}
        />
      ) : null}

      {activeTab === "diagnostics" ? (
        <DiagnosticsTab
          backendMessage={backendMessage}
          eventMessage={eventMessage}
          asrStatus={asrStatus}
          llmStatus={llmStatus}
          audioStatus={audioStatus}
          audioDevices={audioDevices}
          audioReport={audioReport}
          microphoneStreamReport={microphoneStreamReport}
          onCheckBackend={checkBackend}
          onEmitTestEvent={emitTestEvent}
          onOpenOverlay={openOverlay}
          onStartMockAsr={startMockAsr}
          onStartFunAsrDebugFile={startFunAsrDebugFile}
          onStartMockLlm={startMockLlm}
          onStartDeepSeekLlm={startDeepSeekLlm}
          onListAudioDevices={listAudioDevices}
          onRecordMicrophoneDebug={recordMicrophoneDebug}
          onTestMicrophoneStream={testMicrophoneStream}
          onTestSystemAudioStream={testSystemAudioStream}
        />
      ) : null}
    </MainLayout>
  );
}

function hasTerminalLlmEvent(events: LlmEvent[]): boolean {
  return events.some(
    (event) => event.kind === "done" || event.kind === "cancelled" || event.kind === "error",
  );
}

function isNewFinalInterviewerQuestion(events: AsrEvent[], nextEvent: AsrEvent): boolean {
  if (
    (nextEvent.kind !== "final" && nextEvent.kind !== "sentence_end") ||
    nextEvent.speaker !== "interviewer" ||
    !nextEvent.text.trim()
  ) {
    return false;
  }

  const previousQuestion = [...events]
    .reverse()
    .find((event): event is Extract<AsrEvent, { kind: "final" | "sentence_end" }> => {
      return (
        (event.kind === "final" || event.kind === "sentence_end") &&
        event.speaker === "interviewer" &&
        event.text.trim().length > 0
      );
    });

  return normalizeQuestionText(previousQuestion?.text ?? "") !== normalizeQuestionText(nextEvent.text);
}

function normalizeQuestionText(text: string): string {
  return text.replace(/\s+/g, "").replace(/[。,.，!?！？]$/g, "").toLowerCase();
}
