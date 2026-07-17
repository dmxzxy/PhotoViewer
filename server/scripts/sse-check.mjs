const baseUrl = process.env.PHOTOVIEWER_E2E_BASE_URL ?? "http://127.0.0.1:8787";
const username = process.env.PHOTOVIEWER_E2E_EDITOR_USERNAME ?? "editor-e2e";
const password = process.env.PHOTOVIEWER_E2E_EDITOR_PASSWORD;

if (!password) throw new Error("PHOTOVIEWER_E2E_EDITOR_PASSWORD is required");

const loginResponse = await fetch(`${baseUrl}/api/v1/auth/login`, {
  method: "POST",
  headers: { "content-type": "application/json" },
  body: JSON.stringify({ username, password }),
});
if (!loginResponse.ok) throw new Error(`login failed with HTTP ${loginResponse.status}`);
const login = await loginResponse.json();
const headers = { Authorization: `Bearer ${login.token}` };
const pageResponse = await fetch(`${baseUrl}/api/v1/media?offset=0&limit=20`, { headers });
if (!pageResponse.ok) throw new Error(`media list failed with HTTP ${pageResponse.status}`);
const page = await pageResponse.json();
const media = page.items.find((item) => item.mediaType === "image");
if (!media) throw new Error("no image media found");

const controller = new AbortController();
const eventResponse = await fetch(`${baseUrl}/api/v1/events`, {
  headers,
  signal: controller.signal,
});
if (!eventResponse.ok || !eventResponse.body) {
  throw new Error(`SSE connection failed with HTTP ${eventResponse.status}`);
}

const write = fetch(`${baseUrl}/api/v1/media/${media.id}/favorite`, {
  method: "PATCH",
  headers: { ...headers, "content-type": "application/json" },
  body: JSON.stringify({ favorite: !media.favorite, expectedVersion: media.version }),
});
const reader = eventResponse.body.getReader();
const decoder = new TextDecoder();
let payload = "";
const timeoutAt = Date.now() + 7_000;
while (Date.now() < timeoutAt && !payload.includes("media.favorite.changed")) {
  const result = await Promise.race([
    reader.read(),
    new Promise((_, reject) => setTimeout(() => reject(new Error("SSE read timeout")), 7_000)),
  ]);
  if (result.done) break;
  payload += decoder.decode(result.value, { stream: true });
}
const writeResponse = await write;
controller.abort();
if (!writeResponse.ok) throw new Error(`event-producing write failed with HTTP ${writeResponse.status}`);
if (!payload.includes("media.favorite.changed")) throw new Error("media event was not received");
console.log(JSON.stringify({ status: eventResponse.status, received: true, event: "media.favorite.changed" }));
