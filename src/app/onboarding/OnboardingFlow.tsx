import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  AudioSource,
  KeychainStatus,
  KeyValidation,
  OnboardingState,
  SessionState,
} from "../types";

type OnboardingStepId =
  | "privacy"
  | "permissions"
  | "dashscope"
  | "deepseek"
  | "provider-test"
  | "stealth"
  | "config";

type OnboardingFlowProps = {
  onboardingState: OnboardingState | null;
  dashscopeKey: string;
  deepseekKey: string;
  keyStatus: string;
  keychainStatus: KeychainStatus | null;
  audioStatus: string;
  sessionState: SessionState;
  configRole: string;
  configType: string;
  configJD: string;
  configBackground: string;
  configStatus: string;
  audioSource: AudioSource;
  onDashscopeKeyChange: (value: string) => void;
  onDeepseekKeyChange: (value: string) => void;
  onSaveDashscopeKey: () => Promise<void>;
  onSaveDeepseekKey: () => Promise<void>;
  onCheckKeyStatus: () => Promise<void>;
  onListAudioDevices: () => Promise<void>;
  onTestMicrophoneStream: () => Promise<void>;
  onTestSystemAudioStream: () => Promise<void>;
  onOpenOverlay: () => Promise<void>;
  onAudioSourceChange: (value: AudioSource) => void;
  onConfigRoleChange: (value: string) => void;
  onConfigTypeChange: (value: string) => void;
  onConfigJDChange: (value: string) => void;
  onConfigBackgroundChange: (value: string) => void;
  onSaveConfig: () => Promise<void>;
  onComplete: (skippedSteps: string[]) => Promise<void>;
};

const steps: Array<{ id: OnboardingStepId; title: string; optional: boolean }> = [
  { id: "privacy", title: "欢迎与隐私承诺", optional: false },
  { id: "permissions", title: "macOS 权限检查", optional: true },
  { id: "dashscope", title: "DashScope Keychain", optional: false },
  { id: "deepseek", title: "DeepSeek Keychain", optional: false },
  { id: "provider-test", title: "provider 连通性测试", optional: true },
  { id: "stealth", title: "stealth 演练", optional: true },
  { id: "config", title: "第一份 interview config", optional: false },
];

export function OnboardingFlow({
  onboardingState,
  dashscopeKey,
  deepseekKey,
  keyStatus,
  keychainStatus,
  audioStatus,
  sessionState,
  configRole,
  configType,
  configJD,
  configBackground,
  configStatus,
  audioSource,
  onDashscopeKeyChange,
  onDeepseekKeyChange,
  onSaveDashscopeKey,
  onSaveDeepseekKey,
  onCheckKeyStatus,
  onListAudioDevices,
  onTestMicrophoneStream,
  onTestSystemAudioStream,
  onOpenOverlay,
  onAudioSourceChange,
  onConfigRoleChange,
  onConfigTypeChange,
  onConfigJDChange,
  onConfigBackgroundChange,
  onSaveConfig,
  onComplete,
}: OnboardingFlowProps) {
  const [localSkippedSteps, setLocalSkippedSteps] = useState<string[]>(
    onboardingState?.skipped_steps ?? [],
  );
  const [dashscopeTestPassed, setDashscopeTestPassed] = useState(false);
  const [deepseekTestPassed, setDeepseekTestPassed] = useState(false);
  const [providerTestStatus, setProviderTestStatus] = useState("Not tested");
  const skipped = new Set(localSkippedSteps);
  const dashscopeReady = Boolean(keychainStatus?.dashscope.stored);
  const deepseekReady = Boolean(keychainStatus?.deepseek.stored);
  const configReady = Boolean(configRole.trim());
  const minimalReady = dashscopeReady && deepseekReady && configReady;

  function skipStep(stepId: OnboardingStepId) {
    setLocalSkippedSteps([...new Set([...localSkippedSteps, stepId])]);
  }

  async function testDashscopeProvider() {
    setProviderTestStatus("Testing DashScope...");
    const result = await invoke<KeyValidation>("test_dashscope_connectivity", {
      key: dashscopeKey,
    });
    setDashscopeTestPassed(result.valid);
    setProviderTestStatus(
      result.valid ? `DashScope OK: ${result.message}` : `DashScope FAILED: ${result.message}`,
    );
  }

  async function testDeepseekProvider() {
    setProviderTestStatus("Testing DeepSeek...");
    const result = await invoke<KeyValidation>("test_deepseek_connectivity", {
      key: deepseekKey,
    });
    setDeepseekTestPassed(result.valid);
    setProviderTestStatus(
      result.valid ? `DeepSeek OK: ${result.message}` : `DeepSeek FAILED: ${result.message}`,
    );
  }

  async function finish() {
    const requiredMissing: string[] = [];
    if (!dashscopeReady) {
      requiredMissing.push("dashscope");
    }
    if (!deepseekReady) {
      requiredMissing.push("deepseek");
    }
    if (!configReady) {
      requiredMissing.push("config");
    }
    await onComplete([...new Set([...localSkippedSteps, ...requiredMissing])]);
  }

  return (
    <main className="onboarding-shell">
      <aside className="onboarding-rail">
        <div className="brand-block">
          <p className="eyebrow">AceCue Setup</p>
          <h1>首次启动引导</h1>
          <p>
            完成最小可用配置：本地加密存储、Keychain、provider 检查和一份面试上下文。
          </p>
        </div>
        <ol className="onboarding-steps">
          {steps.map((step) => (
            <li
              key={step.id}
              className={stepStatusClass(step.id, skipped, {
                dashscopeReady,
                deepseekReady,
                configReady,
                providerTestPassed: dashscopeTestPassed || deepseekTestPassed,
              })}
            >
              <span>{step.title}</span>
              <strong>{step.optional ? "可跳过" : "必需"}</strong>
            </li>
          ))}
        </ol>
      </aside>

      <section className="onboarding-workspace">
        <section className="workspace-panel onboarding-panel">
          <div>
            <p className="eyebrow">Privacy</p>
            <h2>欢迎与隐私承诺</h2>
            <p>
              AceCue 会把面试配置和历史复盘写入本机 SQLCipher 数据库；API Key 只保存到
              macOS Keychain。音频与模型请求会发送到你选择的云端 provider。
            </p>
          </div>
          <div className="readiness-grid">
            <ReadinessItem label="本地数据库" value="SQLCipher 加密" tone="ok" />
            <ReadinessItem label="API Key" value="Keychain 存储" tone="ok" />
            <ReadinessItem
              label="云端请求"
              value="ASR / LLM 需要外部 provider"
              tone="warning"
            />
          </div>
        </section>

        <section className="workspace-panel onboarding-panel">
          <div className="panel-heading-row">
            <div>
              <p className="eyebrow">Permissions</p>
              <h2>macOS 权限检查</h2>
              <p>
                麦克风和系统音频权限需要由 macOS 授权；如果测试失败，请到系统设置里允许
                AceCue / 当前开发进程访问对应权限。
              </p>
            </div>
            <button type="button" onClick={() => skipStep("permissions")}>
              稍后自测
            </button>
          </div>
          <div className="action-grid">
            <button type="button" onClick={onListAudioDevices}>
              List devices
            </button>
            <button type="button" onClick={onTestMicrophoneStream}>
              Test microphone
            </button>
            <button type="button" onClick={onTestSystemAudioStream}>
              Test system audio
            </button>
          </div>
          <p className="backend-status">Audio: {audioStatus}</p>
        </section>

        <section className="workspace-panel onboarding-panel">
          <div className="panel-heading-row">
            <div>
              <p className="eyebrow">Keychain</p>
              <h2>DashScope 与 DeepSeek</h2>
              <p>
                DashScope 用于 Fun-ASR 实时转写，DeepSeek 用于 ANSWER CUE。缺少任意一项时，
                AceCue 不会标记为 ready。
              </p>
            </div>
            <div className="actions">
              <button type="button" onClick={() => skipStep("provider-test")}>
                跳过连通性测试
              </button>
              <button type="button" onClick={onCheckKeyStatus}>
                Check status
              </button>
            </div>
          </div>
          <div className="key-row">
            <input
              type="password"
              placeholder="DashScope API Key (sk-...)"
              value={dashscopeKey}
              onChange={(event) => onDashscopeKeyChange(event.target.value)}
            />
            <button type="button" onClick={testDashscopeProvider}>
              Test
            </button>
            <button type="button" onClick={onSaveDashscopeKey}>
              Save
            </button>
          </div>
          <div className="key-row">
            <input
              type="password"
              placeholder="DeepSeek API Key (sk-...)"
              value={deepseekKey}
              onChange={(event) => onDeepseekKeyChange(event.target.value)}
            />
            <button type="button" onClick={testDeepseekProvider}>
              Test
            </button>
            <button type="button" onClick={onSaveDeepseekKey}>
              Save
            </button>
          </div>
          <div className="readiness-grid">
            <ReadinessItem
              label="DashScope"
              value={dashscopeReady ? keychainStatus?.dashscope.preview ?? "stored" : "未配置"}
              tone={dashscopeReady ? "ok" : "error"}
            />
            <ReadinessItem
              label="DeepSeek"
              value={deepseekReady ? keychainStatus?.deepseek.preview ?? "stored" : "未配置"}
              tone={deepseekReady ? "ok" : "error"}
            />
          </div>
          <p className="backend-status">Keys: {keyStatus}</p>
          <p className="backend-status">Provider test: {providerTestStatus}</p>
        </section>

        <section className="workspace-panel onboarding-panel">
          <div className="panel-heading-row">
            <div>
              <p className="eyebrow">Stealth</p>
              <h2>overlay 演练</h2>
              <p>
                打开 overlay 后请用真实会议软件和录屏工具自测。stealth 能降低被会议捕捉的概率，
                但不同软件、系统版本和录屏路径可能表现不同。
              </p>
            </div>
            <button type="button" onClick={() => skipStep("stealth")}>
              稍后演练
            </button>
          </div>
          <div className="control-row">
            <label>
              <span>Audio source</span>
              <select
                value={audioSource}
                onChange={(event) => onAudioSourceChange(event.currentTarget.value as AudioSource)}
              >
                <option value="microphone">Microphone</option>
                <option value="system">System audio</option>
              </select>
            </label>
          </div>
          <div className="actions">
            <button type="button" onClick={onOpenOverlay}>
              Open overlay
            </button>
          </div>
          <p className="backend-status">Session: {sessionState.status}</p>
        </section>

        <section className="workspace-panel onboarding-panel">
          <div>
            <p className="eyebrow">Interview Config</p>
            <h2>第一份 interview config</h2>
            <p>
              至少填写目标岗位，AceCue 才能让 prompt 和历史复盘带上正确上下文。
            </p>
          </div>
          <div className="form-grid">
            <label>
              <span>目标岗位</span>
              <input
                placeholder="例如：Java 后端工程师"
                value={configRole}
                onChange={(event) => onConfigRoleChange(event.target.value)}
              />
            </label>
            <label>
              <span>面试类型</span>
              <select
                value={configType}
                onChange={(event) => onConfigTypeChange(event.target.value)}
              >
                <option value="technical">Technical</option>
                <option value="system-design">System Design</option>
                <option value="behavioural">Behavioural</option>
              </select>
            </label>
            <label className="span-all">
              <span>JD / 问题方向</span>
              <textarea
                rows={4}
                placeholder="粘贴岗位要求、项目方向或高频考点"
                value={configJD}
                onChange={(event) => onConfigJDChange(event.target.value)}
              />
            </label>
            <label className="span-all">
              <span>个人背景</span>
              <textarea
                rows={4}
                placeholder="项目经历、技术栈、希望强调的亮点"
                value={configBackground}
                onChange={(event) => onConfigBackgroundChange(event.target.value)}
              />
            </label>
          </div>
          <div className="actions">
            <button type="button" onClick={onSaveConfig}>
              Save config
            </button>
          </div>
          <p className="backend-status">Config: {configStatus}</p>
        </section>

        <section className="onboarding-footer">
          <div>
            <strong>{minimalReady ? "已达到最小可用配置" : "尚未 ready"}</strong>
            <span>
              {minimalReady
                ? "可以结束引导并进入 AceCue。"
                : "缺少 Key 或岗位配置时，可以先进入应用，但状态会记录为跳过。"}
            </span>
          </div>
          <button className="primary-action" type="button" onClick={finish}>
            {minimalReady ? "完成引导" : "仍然进入应用"}
          </button>
        </section>
      </section>
    </main>
  );
}

type ReadinessTone = "ok" | "warning" | "error";

function ReadinessItem({
  label,
  value,
  tone,
}: {
  label: string;
  value: string;
  tone: ReadinessTone;
}) {
  return (
    <div className={`readiness-item tone-${tone}`}>
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

function stepStatusClass(
  stepId: OnboardingStepId,
  skipped: Set<string>,
  readiness: {
    dashscopeReady: boolean;
    deepseekReady: boolean;
    configReady: boolean;
    providerTestPassed: boolean;
  },
) {
  if (skipped.has(stepId)) {
    return "is-skipped";
  }
  if (stepId === "dashscope" && readiness.dashscopeReady) {
    return "is-ready";
  }
  if (stepId === "deepseek" && readiness.deepseekReady) {
    return "is-ready";
  }
  if (stepId === "config" && readiness.configReady) {
    return "is-ready";
  }
  if (stepId === "provider-test" && readiness.providerTestPassed) {
    return "is-ready";
  }
  if (stepId === "privacy") {
    return "is-ready";
  }
  return "";
}
