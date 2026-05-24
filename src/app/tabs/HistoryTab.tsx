import { useState } from "react";
import { formatDuration, formatHistoryStart } from "../formatters";
import type { HistorySessionDetail, HistorySessionSummary } from "../types";

type HistoryTabProps = {
  historySessions: HistorySessionSummary[];
  historyStatus: string;
  selectedHistoryId: string | null;
  historyDetail: HistorySessionDetail | null;
  historyExportPath: string;
  historySearchQuery: string;
  onHistorySearchQueryChange: (value: string) => void;
  onRefreshHistory: () => void;
  onOpenHistoryDetail: (historySessionId: string) => void;
  onExportSelectedHistory: () => void;
  onRenameHistorySession: (historySessionId: string, currentTitle: string) => void;
  onDeleteHistorySession: (historySessionId: string) => void;
};

export function HistoryTab({
  historySessions,
  historyStatus,
  selectedHistoryId,
  historyDetail,
  historyExportPath,
  historySearchQuery,
  onHistorySearchQueryChange,
  onRefreshHistory,
  onOpenHistoryDetail,
  onExportSelectedHistory,
  onRenameHistorySession,
  onDeleteHistorySession,
}: HistoryTabProps) {
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameTitle, setRenameTitle] = useState<string>("");
  const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);
  const filteredSessions = historySessions.filter((session) =>
    matchesHistorySearch(session, historySearchQuery),
  );

  function startRename(sessionId: string, title: string) {
    setRenamingId(sessionId);
    setRenameTitle(title);
    setDeleteConfirmId(null);
  }

  function submitRename(sessionId: string) {
    onRenameHistorySession(sessionId, renameTitle);
    setRenamingId(null);
    setRenameTitle("");
  }

  function requestDelete(sessionId: string) {
    if (deleteConfirmId === sessionId) {
      onDeleteHistorySession(sessionId);
      setDeleteConfirmId(null);
      return;
    }

    setDeleteConfirmId(sessionId);
    setRenamingId(null);
  }

  return (
    <section className="tab-panel workspace-panel history-panel">
      <div className="panel-heading-row">
        <div>
          <p className="eyebrow">Local history</p>
          <h2>历史会话</h2>
          <p>本机加密保存的 session，可打开详情并导出 markdown。</p>
        </div>
        <button type="button" onClick={onRefreshHistory}>
          Refresh
        </button>
      </div>
      <p className="backend-status">History: {historyStatus}</p>
      <div className="history-layout">
        <div>
          <div className="history-tools">
            <input
              type="search"
              placeholder="搜索标题、模式、时间或 session id"
              value={historySearchQuery}
              onChange={(event) => onHistorySearchQueryChange(event.currentTarget.value)}
            />
            <span>{filteredSessions.length}/{historySessions.length}</span>
          </div>
          {filteredSessions.length > 0 ? (
            <ul className="history-list">
              {filteredSessions.map((session) => {
                const title = session.job_title?.trim() || "未命名面试";
                return (
                  <li
                    key={session.id}
                    className={`history-item${selectedHistoryId === session.id ? " is-selected" : ""}`}
                  >
                    <div className="history-item-main">
                      {renamingId === session.id ? (
                        <div className="history-rename-row">
                          <input
                            aria-label="History session title"
                            value={renameTitle}
                            onChange={(event) => setRenameTitle(event.currentTarget.value)}
                            onKeyDown={(event) => {
                              if (event.key === "Enter") {
                                submitRename(session.id);
                              } else if (event.key === "Escape") {
                                setRenamingId(null);
                              }
                            }}
                          />
                          <button type="button" onClick={() => submitRename(session.id)}>
                            Save
                          </button>
                          <button type="button" onClick={() => setRenamingId(null)}>
                            Cancel
                          </button>
                        </div>
                      ) : (
                        <strong>{title}</strong>
                      )}
                      <span>{formatHistoryStart(session.started_at)} · {session.mode}</span>
                    </div>
                    <div className="history-metrics" aria-label="history session metrics">
                      <span>{formatDuration(session.duration_seconds)}</span>
                      <span>{session.transcript_count} transcript</span>
                      <span>{session.answer_count} answer</span>
                      <button type="button" onClick={() => onOpenHistoryDetail(session.id)}>
                        View
                      </button>
                      <button type="button" onClick={() => startRename(session.id, title)}>
                        Rename
                      </button>
                      <button
                        className="danger-button"
                        type="button"
                        onClick={() => requestDelete(session.id)}
                      >
                        {deleteConfirmId === session.id ? "Confirm delete" : "Delete"}
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p className="history-empty">
              {historySessions.length > 0 ? "没有匹配的历史记录。" : "完成一次 session 后，这里会出现历史记录。"}
            </p>
          )}
        </div>
        <div>
          {historyDetail ? (
            <div className="history-detail">
              <div className="panel-heading-row">
                <div>
                  <p className="eyebrow">History detail</p>
                  <h3>{historyDetail.session.job_title?.trim() || "未命名面试"}</h3>
                </div>
                <div className="history-detail-actions">
                  <button
                    type="button"
                    onClick={() =>
                      startRename(
                        historyDetail.session.id,
                        historyDetail.session.job_title?.trim() || "未命名面试",
                      )
                    }
                  >
                    Rename
                  </button>
                  <button type="button" onClick={onExportSelectedHistory}>
                    Export Markdown
                  </button>
                  <button
                    className="danger-button"
                    type="button"
                    onClick={() => requestDelete(historyDetail.session.id)}
                  >
                    {deleteConfirmId === historyDetail.session.id ? "Confirm delete" : "Delete"}
                  </button>
                </div>
              </div>
              {renamingId === historyDetail.session.id ? (
                <div className="history-rename-row history-detail-rename">
                  <input
                    aria-label="History detail title"
                    value={renameTitle}
                    onChange={(event) => setRenameTitle(event.currentTarget.value)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") {
                        submitRename(historyDetail.session.id);
                      } else if (event.key === "Escape") {
                        setRenamingId(null);
                      }
                    }}
                  />
                  <button type="button" onClick={() => submitRename(historyDetail.session.id)}>
                    Save
                  </button>
                  <button type="button" onClick={() => setRenamingId(null)}>
                    Cancel
                  </button>
                </div>
              ) : null}
              <div className="history-detail-meta">
                <span>{historyDetail.session.mode}</span>
                <span>{formatHistoryStart(historyDetail.session.started_at)}</span>
                <span>{formatDuration(historyDetail.session.duration_seconds)}</span>
              </div>
              {historyExportPath ? (
                <p className="backend-status">Export: {historyExportPath}</p>
              ) : null}
              <div className="history-detail-grid">
                <div>
                  <h4>Transcript</h4>
                  {historyDetail.transcripts.length > 0 ? (
                    <ol className="history-timeline">
                      {historyDetail.transcripts.map((item) => (
                        <li key={item.id}>
                          <span>{item.timestamp_ms}ms · {item.speaker}</span>
                          <p>{item.text}</p>
                        </li>
                      ))}
                    </ol>
                  ) : (
                    <p className="history-empty">暂无 transcript。</p>
                  )}
                </div>
                <div>
                  <h4>Answers</h4>
                  {historyDetail.answers.length > 0 ? (
                    <ol className="history-answer-list">
                      {historyDetail.answers.map((answer, index) => (
                        <li key={answer.id}>
                          <strong>Answer {index + 1} · {answer.trigger_timestamp_ms}ms</strong>
                          <p>{answer.answer_text}</p>
                          <details>
                            <summary>Context snapshot</summary>
                            <pre>{answer.context_snapshot}</pre>
                          </details>
                        </li>
                      ))}
                    </ol>
                  ) : (
                    <p className="history-empty">暂无 answer。</p>
                  )}
                </div>
              </div>
            </div>
          ) : (
            <p className="history-empty">选择左侧历史记录查看详情。</p>
          )}
        </div>
      </div>
    </section>
  );
}

function matchesHistorySearch(session: HistorySessionSummary, query: string): boolean {
  const normalizedQuery = query.trim().toLowerCase();
  if (!normalizedQuery) {
    return true;
  }

  return [
    session.job_title ?? "",
    session.mode,
    session.id,
    formatHistoryStart(session.started_at),
  ]
    .join(" ")
    .toLowerCase()
    .includes(normalizedQuery);
}
