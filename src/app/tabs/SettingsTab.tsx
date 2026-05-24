import type { OverlayVisibilityStatus, ShortcutStatus } from "../types";

type SettingsTabProps = {
  dashscopeKey: string;
  deepseekKey: string;
  keyStatus: string;
  shortcutStatus: ShortcutStatus | null;
  overlayVisibility: OverlayVisibilityStatus | null;
  stealthRehearsalStatus: string;
  overlayOpacity: number;
  onDashscopeKeyChange: (value: string) => void;
  onDeepseekKeyChange: (value: string) => void;
  onTestDashscopeKey: () => void;
  onSaveDashscopeKey: () => void;
  onDeleteDashscopeKey: () => void;
  onTestDeepseekKey: () => void;
  onSaveDeepseekKey: () => void;
  onDeleteDeepseekKey: () => void;
  onCheckKeyStatus: () => void;
  onRefreshShortcutStatus: () => void;
  onOpenOverlay: () => void;
  onCheckOverlayVisibility: () => void;
  onEmergencyHideOverlay: (pauseTrigger: boolean) => void;
  onOverlayOpacityChange: (opacity: number) => void;
};

export function SettingsTab({
  dashscopeKey,
  deepseekKey,
  keyStatus,
  shortcutStatus,
  overlayVisibility,
  stealthRehearsalStatus,
  overlayOpacity,
  onDashscopeKeyChange,
  onDeepseekKeyChange,
  onTestDashscopeKey,
  onSaveDashscopeKey,
  onDeleteDashscopeKey,
  onTestDeepseekKey,
  onSaveDeepseekKey,
  onDeleteDeepseekKey,
  onCheckKeyStatus,
  onRefreshShortcutStatus,
  onOpenOverlay,
  onCheckOverlayVisibility,
  onEmergencyHideOverlay,
  onOverlayOpacityChange,
}: SettingsTabProps) {
  return (
    <div className="tab-panel settings-grid">
      <section className="workspace-panel">
        <div>
          <p className="eyebrow">Keychain</p>
          <h2>API Key 管理</h2>
          <p>Key 只保存到 macOS Keychain。</p>
        </div>
        <div className="key-row">
          <input
            type="password"
            placeholder="DashScope API Key (sk-...)"
            value={dashscopeKey}
            onChange={(event) => onDashscopeKeyChange(event.target.value)}
          />
          <button type="button" onClick={onTestDashscopeKey}>Test</button>
          <button type="button" onClick={onSaveDashscopeKey}>Save</button>
          <button type="button" onClick={onDeleteDashscopeKey}>Delete</button>
        </div>
        <div className="key-row">
          <input
            type="password"
            placeholder="DeepSeek API Key (sk-...)"
            value={deepseekKey}
            onChange={(event) => onDeepseekKeyChange(event.target.value)}
          />
          <button type="button" onClick={onTestDeepseekKey}>Test</button>
          <button type="button" onClick={onSaveDeepseekKey}>Save</button>
          <button type="button" onClick={onDeleteDeepseekKey}>Delete</button>
        </div>
        <div className="actions">
          <button type="button" onClick={onCheckKeyStatus}>
            Check key status
          </button>
        </div>
        <p className="backend-status">Keys: {keyStatus}</p>
      </section>

      <section className="workspace-panel">
        <div className="panel-heading-row">
          <div>
            <p className="eyebrow">Shortcuts</p>
            <h2>全局快捷键</h2>
          </div>
          <button type="button" onClick={onRefreshShortcutStatus}>
            Refresh
          </button>
        </div>
        {shortcutStatus ? (
          <>
            <ul className="shortcut-list">
              {shortcutStatus.registered.map((shortcut) => (
                <li key={shortcut.action}>
                  <kbd>{shortcut.accelerator}</kbd>
                  <span>{shortcut.description}</span>
                </li>
              ))}
            </ul>
            {shortcutStatus.failures.length > 0 ? (
              <div className="error-notice" role="status">
                <strong>Shortcut registration warning</strong>
                {shortcutStatus.failures.map((failure) => (
                  <span key={failure}>{failure}</span>
                ))}
              </div>
            ) : (
              <p className="backend-status">Shortcuts: all registered</p>
            )}
          </>
        ) : (
          <p className="backend-status">Shortcuts: loading...</p>
        )}
        <label className="opacity-control">
          <span>Overlay opacity</span>
          <input
            min="0.3"
            max="1"
            step="0.01"
            type="range"
            value={overlayOpacity}
            onChange={(event) => onOverlayOpacityChange(Number(event.currentTarget.value))}
          />
          <strong>{Math.round(overlayOpacity * 100)}%</strong>
        </label>
      </section>

      <section className="workspace-panel stealth-rehearsal-panel">
        <div>
          <p className="eyebrow">Stealth rehearsal</p>
          <h2>录屏与紧急隐藏演练</h2>
          <p>
            在真实面试前，用 QuickTime、腾讯会议、飞书等实际工具自测 overlay 是否会被捕捉。
            AceCue 会设置 macOS overlay 保护，但不承诺任何环境下绝对不可见。
          </p>
        </div>
        <ol className="rehearsal-steps">
          <li>打开 overlay，并把它移动到你面试时计划放置的位置。</li>
          <li>分别用会议软件共享屏幕、会议内录制和 QuickTime 录屏验证。</li>
          <li>点击可见性检查，确认 AceCue 当前认为 overlay 是 visible 还是 hidden。</li>
          <li>按 <kbd>Command+Shift+H</kbd> 或点击 emergency hide，确认 overlay 立即隐藏。</li>
        </ol>
        <div className="action-grid">
          <button type="button" onClick={onOpenOverlay}>
            Open overlay
          </button>
          <button type="button" onClick={onCheckOverlayVisibility}>
            Check visibility
          </button>
          <button type="button" onClick={() => onEmergencyHideOverlay(false)}>
            Emergency hide
          </button>
          <button type="button" onClick={() => onEmergencyHideOverlay(true)}>
            Hide + pause trigger
          </button>
        </div>
        <div className="rehearsal-status-grid">
          <div>
            <span>Window</span>
            <strong>
              {overlayVisibility
                ? overlayVisibility.visible
                  ? "Visible"
                  : overlayVisibility.exists
                    ? "Hidden"
                    : "Not created"
                : "Unknown"}
            </strong>
          </div>
          <div>
            <span>Opacity</span>
            <strong>
              {overlayVisibility ? `${Math.round(overlayVisibility.opacity * 100)}%` : "--"}
            </strong>
          </div>
          <div>
            <span>Shortcut</span>
            <strong>Command+Shift+H</strong>
          </div>
        </div>
        <p className="backend-status">Rehearsal: {stealthRehearsalStatus}</p>
      </section>
    </div>
  );
}
