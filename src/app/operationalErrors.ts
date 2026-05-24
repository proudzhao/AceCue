import type { ErrorArea, ErrorNotice, RetryAction } from "./types";

export function classifyOperationalError(
  message: string,
  area: ErrorArea,
  retryAction?: RetryAction,
): ErrorNotice {
  const normalized = message.toLowerCase();

  if (
    normalized.includes("api key not found") ||
    normalized.includes("key must not be empty") ||
    normalized.includes("not stored")
  ) {
    return {
      area: "keychain",
      title: "API Key 缺失",
      detail: "DashScope 或 DeepSeek key 尚未配置，session 无法启动完整 ASR/LLM 链路。",
      recovery: "在 API Key 管理中保存 key 后，再点击 Retry 或重新启动 session。",
      retryAction: retryAction ?? "check_keys",
    };
  }

  if (
    normalized.includes("401") ||
    normalized.includes("403") ||
    normalized.includes("unauthorized") ||
    normalized.includes("forbidden") ||
    normalized.includes("invalid api key") ||
    normalized.includes("rejected the key")
  ) {
    return {
      area: "keychain",
      title: "API Key 无效",
      detail: "Provider 拒绝了当前 key，请确认 key 没有填错、过期或缺少对应服务权限。",
      recovery: "重新保存正确 key，并使用 Test 按钮验证后再重试。",
      retryAction: retryAction ?? "check_keys",
    };
  }

  if (
    normalized.includes("no default input device") ||
    normalized.includes("microphone") ||
    normalized.includes("system audio") ||
    normalized.includes("screencapturekit") ||
    normalized.includes("audio source") ||
    normalized.includes("helper exited")
  ) {
    return {
      area: "audio",
      title: "音频源不可用",
      detail: "当前选择的麦克风或系统音频无法启动，可能是设备不存在、权限未授权或系统音频 helper 异常。",
      recovery: "检查 macOS 麦克风/屏幕录制权限，或切换另一种音频源后重试。",
      retryAction: retryAction ?? "test_audio",
    };
  }

  if (
    normalized.includes("timed out") ||
    normalized.includes("timeout") ||
    normalized.includes("failed to connect") ||
    normalized.includes("failed to resolve") ||
    normalized.includes("network") ||
    normalized.includes("dns") ||
    normalized.includes("websocket handshake") ||
    normalized.includes("request failed")
  ) {
    return {
      area,
      title: "网络或 provider 连接失败",
      detail: "AceCue 没能连接到云端 provider，可能是网络、DNS、代理或 provider 服务暂时不可用。",
      recovery: "检查网络和代理后点击 Retry；如果持续失败，再测试对应 API Key 连通性。",
      retryAction: retryAction ?? "start_session",
    };
  }

  if (
    normalized.includes("websocket read failed") ||
    normalized.includes("task failed") ||
    normalized.includes("channel is closed") ||
    normalized.includes("provider")
  ) {
    return {
      area,
      title: "Provider task failed",
      detail: "云端 provider 任务异常结束，当前 session 已停止接收这条失败链路的事件。",
      recovery: "点击 Retry 重新建立 session；如果重复出现，请保留日志用于定位 provider 返回。",
      retryAction: retryAction ?? "start_session",
    };
  }

  return {
    area,
    title: "操作失败",
    detail: message,
    recovery: "请根据上方状态重试；如果重复出现，保留当前错误信息继续排查。",
    retryAction,
  };
}
