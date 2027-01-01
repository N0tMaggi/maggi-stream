import type { IncomingMessage, ServerResponse } from "node:http";
import { setTimeout as sleep } from "node:timers/promises";
import { Clock, toIso } from "./clock.ts";
import { Journal } from "./journal.ts";
import { Sessions } from "./sessions.ts";
import type { CutMode, Identity } from "./sessions.ts";
import { Settings } from "./settings.ts";
import { BadRequest, Fields, REQUESTS, WITHOUT_BODY } from "./sync-play-requests.ts";
import { SyncPlay } from "./sync-play.ts";

const MAX_NAME_LENGTH = 200;
const CUT_MODES: readonly CutMode[] = ["close", "drop", "mute"];
const REQUESTS_BY_NAME = new Map(Object.entries(REQUESTS).map(([name, read]) => [name.toLowerCase(), { name, read }]));

interface Answer {
  status: number;
  body?: unknown;
}

/** Without a delay there is no timer either, which would make measurements of the clock worse. */
const wait = async (ms: number): Promise<void> => {
  if (ms > 0) await sleep(ms);
};

const answer = (response: ServerResponse, { status, body }: Answer): void => {
  if (body === undefined) response.writeHead(status).end();
  else response.writeHead(status, { "Content-Type": "application/json; charset=utf-8" }).end(JSON.stringify(body));
};

async function readText(request: IncomingMessage): Promise<string> {
  let body = "";
  for await (const chunk of request.setEncoding("utf8")) body += String(chunk);
  return body;
}

/** Everything about watching together: groups, sessions, the clock, and trouble on request. */
export class SyncPlayServer {
  readonly settings: Settings;
  readonly sessions: Sessions;
  readonly #clock = new Clock();
  readonly #journal = new Journal(this.#clock);
  readonly #syncPlay: SyncPlay;

  constructor(environment: Readonly<Record<string, string | undefined>>) {
    this.settings = new Settings(this.#clock, environment);
    this.sessions = new Sessions(this.#clock, this.settings, this.#journal);
    this.#syncPlay = new SyncPlay(this.#clock, this.settings, this.sessions);
  }

  async utcTime(response: ServerResponse): Promise<void> {
    await this.#delayRequest();
    const now = toIso(this.#clock.now());
    await wait(this.settings.values.responseDelayMs);
    answer(response, { status: 200, body: { RequestReceptionTime: now, ResponseTransmissionTime: toIso(this.#clock.now()) } });
  }

  async handle(request: IncomingMessage, response: ServerResponse, path: string, identity: Identity): Promise<void> {
    const text = await readText(request);
    await this.#delayRequest();
    let body: unknown;
    let result: Answer;
    try {
      body = text ? JSON.parse(text) : undefined;
      result = this.#answer(request, path, body, identity);
    } catch (error) {
      if (!(error instanceof BadRequest) && !(error instanceof SyntaxError)) throw error;
      result = { status: 400, body: { title: "One or more validation errors occurred.", status: 400, detail: error.message } };
    }
    this.#journal.add({
      kind: "request", user: identity.user.Name, device: identity.device, method: request.method ?? "", path: `/SyncPlay/${path}`, body, status: result.status,
    });
    await wait(this.settings.values.responseDelayMs);
    answer(response, result);
  }

  /** `/__mock/...`, which no real server has. */
  async control(request: IncomingMessage, response: ServerResponse, name: string, after: number): Promise<void> {
    const text = await readText(request);
    const call = `${request.method} ${name}`;
    if (call === "GET settings") return answer(response, { status: 200, body: this.settings.values });
    if (call === "GET groups") return answer(response, { status: 200, body: this.#syncPlay.details() });
    if (call === "GET log") return answer(response, { status: 200, body: this.#journal.after(after) });
    if (call === "DELETE log") {
      this.#journal.clear();
      return answer(response, { status: 204 });
    }
    if (call === "POST reset") {
      this.settings.reset();
      this.#journal.clear();
      return answer(response, { status: 204 });
    }
    let body: unknown;
    try {
      body = JSON.parse(text || "{}");
    } catch {
      return answer(response, { status: 400, body: { error: "The body is not JSON." } });
    }
    if (call === "POST settings") {
      const error = this.settings.change(body);
      return answer(response, error ? { status: 400, body: { error } } : { status: 200, body: this.settings.values });
    }
    if (call === "POST cut") {
      const { user, device, mode = "drop" } = (body ?? {}) as { user?: string; device?: string; mode?: CutMode };
      if (!CUT_MODES.includes(mode)) return answer(response, { status: 400, body: { error: `mode has to be one of ${CUT_MODES.join(", ")}.` } });
      return answer(response, { status: 200, body: { cut: this.sessions.cut({ user, device, mode }) } });
    }
    answer(response, { status: 404 });
  }

  #delayRequest(): Promise<void> {
    const { requestDelayMs, requestJitterMs } = this.settings.values;
    return wait(requestDelayMs + Math.random() * requestJitterMs);
  }

  #answer(request: IncomingMessage, path: string, body: unknown, identity: Identity): Answer {
    const name = path.toLowerCase();
    const isPost = request.method === "POST";
    const access = identity.user.Policy.SyncPlayAccess;
    const isActive = this.#syncPlay.isActive(identity.user.Id);
    const forbidden: Answer = { status: 403 };
    const known = isPost ? name === "new" || name === "join" || name === "leave" || REQUESTS_BY_NAME.has(name) : name === "list" || this.#isGroupId(name);
    if (!known) return { status: 404 };

    // As in Jellyfin: requests to the group ask whether any device of the user is in one.
    const needsGroup = isPost && !["new", "join", "ping"].includes(name);
    if (access === "None" && !isActive) return forbidden;
    if (name === "new" && access !== "CreateAndJoinGroups") return forbidden;
    if ((name === "join" || !isPost) && access === "None") return forbidden;
    if (needsGroup && !isActive) return forbidden;

    const session = this.sessions.of(identity);
    if (!isPost) return this.#find(name, session);
    if (name === "leave") {
      this.#syncPlay.leave(session);
      return { status: 204 };
    }
    const asked = REQUESTS_BY_NAME.get(name);
    if (asked && WITHOUT_BODY.includes(asked.name)) {
      this.#syncPlay.handle(session, asked.read(new Fields({})));
      return { status: 204 };
    }

    if (!/^(application|text)\/([\w.-]+\+)?json\b/i.test(request.headers["content-type"] ?? "")) return { status: 415 };
    const fields = new Fields(body);
    if (asked) {
      this.#syncPlay.handle(session, asked.read(fields));
    } else if (name === "join") {
      this.#syncPlay.join(session, fields.id("GroupId"));
    } else {
      const groupName = fields.text("GroupName");
      if (groupName.length > MAX_NAME_LENGTH) throw new BadRequest("Group name must not exceed 200 characters.");
      const group = this.#syncPlay.create(session, groupName.trim());
      if (this.settings.rules.returnsGroup) return { status: 200, body: group.info() };
    }
    return { status: 204 };
  }

  #isGroupId(name: string): boolean {
    return this.settings.rules.returnsGroup && /^[0-9a-f-]{32,36}$/.test(name);
  }

  #find(name: string, session: ReturnType<Sessions["of"]>): Answer {
    const groups = this.#syncPlay.list(session);
    if (name === "list") return { status: 200, body: groups.map((group) => group.info()) };
    const group = groups.find(({ id }) => id === name.replaceAll("-", ""));
    return group ? { status: 200, body: group.info() } : { status: 404 };
  }
}
