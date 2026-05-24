type Speaker = "interviewer" | "me";

type AsrEvent =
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

export type OverlayQuestion = {
  id: string;
  speaker: Speaker;
  text: string;
  kind: "partial" | "final" | "sentence_end";
};

export type OverlayTranscriptView = {
  currentQuestion: OverlayQuestion | null;
};

export type OverlayAnswerSection = {
  title: string;
  items: string[];
};

export type OverlayAnswerView = {
  status: "empty" | "streaming" | "done" | "error" | "cancelled";
  headline: string | null;
  bullets: string[];
  sections: OverlayAnswerSection[];
  rawText: string;
};

export function selectOverlayTranscript(asrEvents: AsrEvent[]): OverlayTranscriptView {
  const spokenEvents = asrEvents.filter(
    (event): event is Extract<AsrEvent, { kind: "partial" | "final" | "sentence_end" }> =>
      event.kind === "partial" || event.kind === "final" || event.kind === "sentence_end",
  );
  const currentQuestion = [...spokenEvents]
    .reverse()
    .find((event) => event.speaker === "interviewer" && event.text.trim().length > 0);

  return {
    currentQuestion: currentQuestion ? toTranscriptLine(currentQuestion) : null,
  };
}

export function selectOverlayAnswer(llmEvents: LlmEvent[]): OverlayAnswerView {
  const terminal = [...llmEvents].reverse().find((event) => event.kind !== "delta");
  const rawText = llmEvents
    .filter((event): event is Extract<LlmEvent, { kind: "delta" }> => event.kind === "delta")
    .map((event) => event.text)
    .join("")
    .trim();

  if (terminal?.kind === "error") {
    return {
      status: "error",
      headline: "答案生成失败",
      bullets: [terminal.message],
      sections: [],
      rawText,
    };
  }

  if (terminal?.kind === "cancelled") {
    return {
      status: "cancelled",
      headline: "答案生成已取消",
      bullets: [terminal.reason],
      sections: [],
      rawText,
    };
  }

  if (!rawText) {
    return {
      status: "empty",
      headline: null,
      bullets: [],
      sections: [],
      rawText: "",
    };
  }

  const protocolAnswer = parseProtocolAnswer(rawText);
  if (protocolAnswer) {
    return {
      status: terminal?.kind === "done" ? "done" : "streaming",
      headline: protocolAnswer.headline,
      bullets: protocolAnswer.points,
      sections:
        protocolAnswer.details.length > 0
          ? [{ title: "补充", items: protocolAnswer.details }]
          : [],
      rawText,
    };
  }

  const lines = rawText
    .split(/\n+/)
    .map((line) => line.trim())
    .filter(Boolean);
  const rawBulletLines = lines.filter((line) => /^[-*•]\s+/.test(line) || /^\d+[.)]\s+/.test(line));
  const bulletLines = rawBulletLines
    .map(stripAnswerLineMarker)
    .filter(Boolean);
  const headline = pickHeadline(lines, rawText);
  const normalizedHeadline = normalizeAnswerText(headline);
  const plainLines = lines.filter(
    (line) => !rawBulletLines.includes(line) && normalizeAnswerText(line) !== normalizedHeadline,
  );
  const fallbackBullets =
    bulletLines.length > 0 ? bulletLines : splitIntoShortPoints(rawText).slice(1, 5);
  const bullets = dedupeAnswerItems(fallbackBullets, headline);

  return {
    status: terminal?.kind === "done" ? "done" : "streaming",
    headline,
    bullets: bullets.slice(0, 4),
    sections: buildSections(plainLines, bullets, headline),
    rawText,
  };
}

function toTranscriptLine(
  event: Extract<AsrEvent, { kind: "partial" | "final" | "sentence_end" }>,
): OverlayQuestion {
  return {
    id: `${event.kind}-${event.timestamp_ms}-${event.speaker}-${normalizeText(event.text).slice(0, 24)}`,
    kind: event.kind,
    speaker: event.speaker,
    text: event.text.trim(),
  };
}

function normalizeText(text: string): string {
  return text.replace(/\s+/g, "").replace(/[。,.，!?！？]$/g, "").toLowerCase();
}

function pickHeadline(lines: string[], rawText: string): string {
  const firstLine = lines[0] ?? rawText;
  return trimSentence(stripAnswerLineMarker(firstLine), 96);
}

function splitIntoShortPoints(text: string): string[] {
  return text
    .split(/(?<=[。！？.!?])\s+|[；;]/)
    .map((item) => trimSentence(stripAnswerLineMarker(item), 88))
    .filter((item) => item.length > 0);
}

function buildSections(lines: string[], bullets: string[], headline: string): OverlayAnswerSection[] {
  const normalizedHeadline = normalizeAnswerText(headline);
  const normalizedBullets = new Set(bullets.map(normalizeAnswerText));
  const sectionCandidates = lines
    .map(stripAnswerLineMarker)
    .filter((line) => normalizeAnswerText(line) !== normalizedHeadline)
    .filter((line) => !normalizedBullets.has(normalizeAnswerText(line)))
    .slice(0, 4);

  if (sectionCandidates.length === 0) {
    return [];
  }

  return [
    {
      title: "展开思路",
      items: sectionCandidates.map((line) => trimSentence(line, 120)),
    },
  ];
}

function trimSentence(text: string, maxLength: number): string {
  const trimmed = text.trim();
  if (trimmed.length <= maxLength) {
    return trimmed;
  }
  return `${trimmed.slice(0, maxLength - 1)}…`;
}

function stripAnswerLineMarker(text: string): string {
  return text
    .trim()
    .replace(/^#{1,6}\s+/, "")
    .replace(/^[-*•]\s+/, "")
    .replace(/^\d+[.)]\s+/, "")
    .trim();
}

function dedupeAnswerItems(items: string[], headline: string): string[] {
  const seen = new Set<string>([normalizeAnswerText(headline)]);
  return items.filter((item) => {
    const normalized = normalizeAnswerText(item);
    if (!normalized || seen.has(normalized)) {
      return false;
    }
    seen.add(normalized);
    return true;
  });
}

function normalizeAnswerText(text: string): string {
  return stripAnswerLineMarker(text)
    .replace(/\s+/g, "")
    .replace(/[。,.，!?！？:：]$/g, "")
    .toLowerCase();
}

function parseProtocolAnswer(
  rawText: string,
): { headline: string; points: string[]; details: string[] } | null {
  const headlineMatch = rawText.match(/(?:^|\n)\s*HEADLINE\s*[:：]\s*(.+)/i);
  if (!headlineMatch?.[1]?.trim()) {
    return null;
  }

  const headline = trimSentence(stripAnswerLineMarker(headlineMatch[1]), 120);
  const pointsBlock = extractProtocolBlock(rawText, "POINTS", ["DETAILS"]);
  const detailsBlock = extractProtocolBlock(rawText, "DETAILS", []);
  const points = dedupeAnswerItems(parseProtocolItems(pointsBlock), headline);
  const details = dedupeAnswerItems(parseProtocolItems(detailsBlock), headline)
    .filter((item) => !points.map(normalizeAnswerText).includes(normalizeAnswerText(item)))
    .slice(0, 2);

  return {
    headline,
    points,
    details,
  };
}

function extractProtocolBlock(text: string, title: string, stopTitles: string[]): string {
  const startPattern = new RegExp(`(?:^|\\n)\\s*${title}\\s*[:：]\\s*`, "i");
  const startMatch = startPattern.exec(text);
  if (!startMatch) {
    return "";
  }

  const start = startMatch.index + startMatch[0].length;
  const rest = text.slice(start);
  const stopIndexes = stopTitles
    .map((stopTitle) => {
      const stopPattern = new RegExp(`(?:^|\\n)\\s*${stopTitle}\\s*[:：]`, "i");
      const match = stopPattern.exec(rest);
      return match?.index ?? -1;
    })
    .filter((index) => index >= 0);
  const end = stopIndexes.length > 0 ? Math.min(...stopIndexes) : rest.length;
  return rest.slice(0, end);
}

function parseProtocolItems(block: string): string[] {
  return block
    .split(/\n+/)
    .map(stripAnswerLineMarker)
    .map((item) => trimSentence(item, 360))
    .filter(Boolean);
}
