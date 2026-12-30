import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { HELP_LANGUAGES, HELP_TOPICS, helpAttempts, helpFound, helpTopic, topicLabel } from "./help.js";
import { findLinks, LINK_FORMAT, staticLinks } from "./links.js";

export function helpRoot() {
  return join(dirname(fileURLToPath(import.meta.url)), "help");
}

function tryRead(path) {
  try {
    return readFileSync(path, "utf8");
  } catch (_err) {
    return "";
  }
}

export function readHelpFile(language, topicId, root = helpRoot()) {
  const topic = helpTopic(topicId);
  for (const lang of helpAttempts(language)) {
    const markdown = tryRead(join(root, lang, topic.file));
    if (helpFound(markdown)) return { language: lang, topic: topic.id, file: topic.file, markdown };
  }
  throw new Error(`Missing help page: ${topic.file}`);
}

export function listHelpTopics(language, root = helpRoot()) {
  return HELP_TOPICS.map((topic) => {
    const page = readHelpFile(language, topic.id, root);
    return { id: topic.id, file: topic.file, title: topicLabel(page.markdown, topic.id), language: page.language };
  });
}

const TOOLS = [
  {
    name: "list_help",
    description: "List the Markdown help topics shipped with the app.",
    inputSchema: {
      type: "object",
      properties: { language: { type: "string", enum: [...HELP_LANGUAGES] } },
    },
  },
  {
    name: "read_help",
    description: "Read one shipped help Markdown file.",
    inputSchema: {
      type: "object",
      required: ["topic"],
      properties: {
        topic: { type: "string" },
        language: { type: "string", enum: [...HELP_LANGUAGES] },
      },
    },
  },
  {
    name: "find_link",
    description: "Look up in-app links (storyloom://screen/...) to screens, settings, profile sections, model parts, and Help sections. Replace PROFILE_ID, MODEL_ID, and other placeholders with saved ids.",
    inputSchema: {
      type: "object",
      properties: {
        query: { type: "string" },
        kind: { type: "string", enum: ["screens", "settings", "profiles", "gallery", "chats", "memory", "models", "help"] },
        language: { type: "string", enum: [...HELP_LANGUAGES] },
      },
    },
  },
];

export function handleHelpMcp(message, root = helpRoot()) {
  if (!message || typeof message !== "object") return null;
  if (message.method === "notifications/initialized" || message.method === "notifications/cancelled") return null;
  const id = message.id ?? null;
  if (message.method === "initialize") {
    return {
      jsonrpc: "2.0",
      id,
      result: {
        protocolVersion: "2024-11-05",
        capabilities: { tools: {} },
        serverInfo: { name: "storyloom-help", version: "0.1.0" },
      },
    };
  }
  if (message.method === "ping") return { jsonrpc: "2.0", id, result: {} };
  if (message.method === "tools/list") return { jsonrpc: "2.0", id, result: { tools: TOOLS } };
  if (message.method === "tools/call") {
    const name = message.params?.name;
    const args = message.params?.arguments || {};
    try {
      if (name === "list_help") {
        return toolResult(id, listHelpTopics(args.language, root));
      }
      if (name === "read_help") {
        if (!HELP_TOPICS.some((topic) => topic.id === args.topic)) {
          return toolError(id, `Unknown help topic: ${args.topic || ""}`);
        }
        return toolResult(id, readHelpFile(args.language, args.topic, root));
      }
      if (name === "find_link") {
        const items = staticLinks(args.language, (topic) => readHelpFile(args.language, topic, root).markdown);
        return toolResult(id, { format: LINK_FORMAT, ...findLinks(items, { query: args.query, kind: args.kind }) });
      }
      return toolError(id, `Unknown tool: ${name || ""}`);
    } catch (err) {
      return toolError(id, String(err.message || err));
    }
  }
  if (id === null) return null;
  return { jsonrpc: "2.0", id, error: { code: -32601, message: `Unknown method: ${message.method || ""}` } };
}

function toolResult(id, value) {
  return {
    jsonrpc: "2.0",
    id,
    result: { content: [{ type: "text", text: JSON.stringify(value, null, 2) }] },
  };
}

function toolError(id, message) {
  return {
    jsonrpc: "2.0",
    id,
    result: { isError: true, content: [{ type: "text", text: message }] },
  };
}

export function encodeMcp(message) {
  const body = JSON.stringify(message);
  return `Content-Length: ${Buffer.byteLength(body, "utf8")}\r\n\r\n${body}`;
}

export function takeMcpMessages(buffer) {
  const messages = [];
  let rest = buffer;
  while (rest.length) {
    const headerEnd = rest.indexOf("\r\n\r\n");
    if (headerEnd < 0) break;
    const header = rest.slice(0, headerEnd).toString("utf8");
    const match = /Content-Length:\s*(\d+)/i.exec(header);
    if (!match) {
      rest = rest.slice(headerEnd + 4);
      continue;
    }
    const length = Number(match[1]);
    const start = headerEnd + 4;
    if (rest.length < start + length) break;
    messages.push(JSON.parse(rest.slice(start, start + length).toString("utf8")));
    rest = rest.slice(start + length);
  }
  return { messages, rest };
}

export function startHelpMcp(input = process.stdin, output = process.stdout) {
  let buffer = Buffer.alloc(0);
  input.on("data", (chunk) => {
    buffer = Buffer.concat([buffer, Buffer.from(chunk)]);
    const taken = takeMcpMessages(buffer);
    buffer = taken.rest;
    for (const message of taken.messages) {
      const reply = handleHelpMcp(message);
      if (reply) output.write(encodeMcp(reply));
    }
  });
}

const entry = process.argv[1] ? pathToFileURL(process.argv[1]).href : "";
if (entry === import.meta.url) startHelpMcp();
