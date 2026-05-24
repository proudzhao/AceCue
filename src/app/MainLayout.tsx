import type { ReactNode } from "react";
import { StatusStrip } from "./StatusStrip";
import type { AppTab, SessionState } from "./types";

type MainLayoutProps = {
  activeTab: AppTab;
  onTabChange: (tab: AppTab) => void;
  sessionState: SessionState;
  audioSource: string;
  asrStatus: string;
  llmStatus: string;
  triggerPaused: boolean;
  children: ReactNode;
};

const tabs: Array<{ id: AppTab; label: string; hint: string }> = [
  { id: "session", label: "会话", hint: "实时控制" },
  { id: "config", label: "面试配置", hint: "岗位上下文" },
  { id: "history", label: "历史", hint: "复盘导出" },
  { id: "settings", label: "设置", hint: "Key 与快捷键" },
  { id: "diagnostics", label: "诊断", hint: "开发排障" },
];

export function MainLayout({
  activeTab,
  onTabChange,
  sessionState,
  audioSource,
  asrStatus,
  llmStatus,
  triggerPaused,
  children,
}: MainLayoutProps) {
  return (
    <main className="app-shell">
      <aside className="app-sidebar" aria-label="AceCue navigation">
        <div className="brand-block">
          <p className="eyebrow">AceCue</p>
          <h1>Interview Console</h1>
        </div>
        <nav className="tab-nav" aria-label="Main sections">
          {tabs.map((tab) => (
            <button
              className={activeTab === tab.id ? "is-active" : ""}
              key={tab.id}
              type="button"
              onClick={() => onTabChange(tab.id)}
            >
              <strong>{tab.label}</strong>
              <span>{tab.hint}</span>
            </button>
          ))}
        </nav>
      </aside>

      <section className="workspace">
        <StatusStrip
          sessionState={sessionState}
          audioSource={audioSource}
          asrStatus={asrStatus}
          llmStatus={llmStatus}
          triggerPaused={triggerPaused}
        />
        {children}
      </section>
    </main>
  );
}
