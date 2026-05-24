type InterviewConfigTabProps = {
  configRole: string;
  configType: string;
  configJD: string;
  configBackground: string;
  configStatus: string;
  onConfigRoleChange: (value: string) => void;
  onConfigTypeChange: (value: string) => void;
  onConfigJDChange: (value: string) => void;
  onConfigBackgroundChange: (value: string) => void;
  onFetchConfig: () => void;
  onSaveConfig: () => void;
};

export function InterviewConfigTab({
  configRole,
  configType,
  configJD,
  configBackground,
  configStatus,
  onConfigRoleChange,
  onConfigTypeChange,
  onConfigJDChange,
  onConfigBackgroundChange,
  onFetchConfig,
  onSaveConfig,
}: InterviewConfigTabProps) {
  return (
    <section className="tab-panel workspace-panel">
      <div>
        <p className="eyebrow">Interview config</p>
        <h2>面试配置</h2>
        <p>这些信息会进入 LLM prompt，用于生成更贴合岗位的问题回答提示。</p>
      </div>
      <div className="form-grid">
        <label>
          <span>职位</span>
          <input
            type="text"
            placeholder="Senior Frontend Engineer"
            value={configRole}
            onChange={(event) => onConfigRoleChange(event.target.value)}
          />
        </label>
        <label>
          <span>面试类型</span>
          <select value={configType} onChange={(event) => onConfigTypeChange(event.target.value)}>
            <option value="technical">Technical</option>
            <option value="behavioural">Behavioural</option>
            <option value="system-design">System Design</option>
            <option value="general">General</option>
          </select>
        </label>
        <label className="span-all">
          <span>职位描述 / JD</span>
          <textarea
            rows={6}
            placeholder="粘贴本次面试的 JD 或关键要求"
            value={configJD}
            onChange={(event) => onConfigJDChange(event.target.value)}
          />
        </label>
        <label className="span-all">
          <span>个人背景</span>
          <textarea
            rows={4}
            placeholder="例如：5 年前端，React / TypeScript，负责过性能优化和组件库"
            value={configBackground}
            onChange={(event) => onConfigBackgroundChange(event.target.value)}
          />
        </label>
      </div>
      <div className="actions">
        <button type="button" onClick={onFetchConfig}>
          Load config
        </button>
        <button className="primary-action" type="button" onClick={onSaveConfig}>
          Save config
        </button>
      </div>
      <p className="backend-status">Config: {configStatus}</p>
    </section>
  );
}
