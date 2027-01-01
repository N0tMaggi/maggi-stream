import type { IncomingMessage } from "node:http";
import type { Duplex } from "node:stream";
import type { Clock } from "./clock.ts";
import { idOf } from "./ids.ts";
import type { Journal } from "./journal.ts";
import { newId } from "./play-queue.ts";
import type { Settings } from "./settings.ts";
import type { User } from "./users.ts";
import { CLOSE_NORMAL, WebSocketConnection } from "./web-socket.ts";

/** Who sends a request. */
export interface Identity {
  user: User;
  client: string;
  deviceId: string;
  device: string;
}

export interface NowPlaying {
  itemId: string;
  queue: string[];
  positionTicks: number;
  isPaused: boolean;
}

/** One app on one device of one user. A new sign-in there continues the same session. */
export interface Session extends Identity {
  id: string;
  links: Set<Link>;
  /** What the app reports to `/Sessions/Playing`. */
  nowPlaying: NowPlaying | null;
}

export type CutMode = "close" | "drop" | "mute";

/** Shares of the keep-alive time: how often to look, and when to remind the client. */
const CHECK_SHARE = 0.2;
const REMIND_SHARE = 0.75;
const TICK_MS = 100;

/** A web socket together with its keep-alive and the delay of its messages. */
class Link {
  readonly connection: WebSocketConnection;
  lastKeepAlive: number;
  lastActivity: number;
  isWatched = true;
  readonly #queue: { text: string; due: number }[] = [];

  constructor(connection: WebSocketConnection, now: number) {
    this.connection = connection;
    this.lastKeepAlive = now;
    this.lastActivity = now;
  }

  /** Messages keep their order, so a delayed one holds up all after it. */
  send(text: string, delayMs: number): void {
    if (delayMs <= 0 && this.#queue.length === 0) return this.connection.send(text);
    this.#queue.push({ text, due: performance.now() + delayMs });
    if (this.#queue.length === 1) this.#sendNext();
  }

  #sendNext(): void {
    const [next] = this.#queue;
    if (!next) return;
    setTimeout(() => {
      this.#queue.shift();
      this.connection.send(next.text);
      this.#sendNext();
    }, Math.max(next.due - performance.now(), 0));
  }
}

/** Knows who is connected and brings messages to them. */
export class Sessions {
  onEnded: (session: Session) => void = () => {};
  readonly #clock: Clock;
  readonly #settings: Settings;
  readonly #journal: Journal;
  readonly #sessions = new Map<string, Session>();
  #lastCheck = 0;

  constructor(clock: Clock, settings: Settings, journal: Journal) {
    this.#clock = clock;
    this.#settings = settings;
    this.#journal = journal;
    setInterval(() => this.#checkKeepAlive(), TICK_MS).unref();
  }

  /** The session of whoever sent a request. Creates it if needed. */
  of({ user, client, deviceId, device }: Identity): Session {
    const id = idOf(`session:${client}${deviceId}${user.Id}`);
    const session = this.#sessions.get(id) ?? { id, user, client, deviceId, device, links: new Set(), nowPlaying: null };
    this.#sessions.set(id, session);
    return session;
  }

  connect(identity: Identity, request: IncomingMessage, socket: Duplex, head: Buffer): void {
    const connection = WebSocketConnection.accept(request, socket, head);
    if (!connection) return;
    const session = this.of(identity);
    const link = new Link(connection, this.#clock.monotonic());
    session.links.add(link);
    this.#note(session, "open");
    connection.onMessage = (text) => this.#receive(session, link, text);
    connection.onClosed = () => {
      session.links.delete(link);
      this.#note(session, "closed");
      // Another connection of the same app keeps the session alive.
      if (session.links.size === 0) this.end(session);
    };
    this.#remind(session, link);
  }

  end(session: Session): void {
    if (this.#sessions.get(session.id) !== session) return;
    this.#sessions.delete(session.id);
    for (const { connection } of session.links) connection.close(CLOSE_NORMAL);
    this.onEnded(session);
  }

  /** Goes to the connection that was used last. Without one the message is lost, as in Jellyfin. */
  send(sessionId: string, type: string, data: unknown): void {
    const session = this.#sessions.get(sessionId);
    if (!session) return;
    const [link] = [...session.links].filter(({ connection }) => connection.isOpen).sort((a, b) => b.lastActivity - a.lastActivity);
    this.#send(session, link, type, data);
  }

  /** Cuts the connections of a user or device, or all. Returns how many. */
  cut({ user, device, mode }: { user?: string | undefined; device?: string | undefined; mode: CutMode }): number {
    const links = [...this.#sessions.values()]
      .filter((session) => (!user || session.user.Name === user) && (!device || session.deviceId === device || session.device === device))
      .flatMap((session) => [...session.links]);
    for (const { connection } of links) {
      if (mode === "close") connection.close(CLOSE_NORMAL);
      else if (mode === "drop") connection.destroy();
      else connection.mute();
    }
    return links.length;
  }

  #receive(session: Session, link: Link, text: string): void {
    link.lastActivity = this.#clock.monotonic();
    let message: unknown;
    try {
      message = JSON.parse(text);
    } catch {
      return;
    }
    const type = (message as { MessageType?: unknown } | null)?.MessageType;
    if (typeof type !== "string") return;
    this.#journal.add({ kind: "received", user: session.user.Name, device: session.device, type });
    if (type.toLowerCase() !== "keepalive") return;
    link.lastKeepAlive = link.lastActivity;
    this.#send(session, link, "KeepAlive");
  }

  #send(session: Session, link: Link | undefined, type: string, data?: unknown): void {
    const { messageDelayMs, messageJitterMs } = this.#settings.values;
    const delayMs = Math.round(messageDelayMs + Math.random() * messageJitterMs);
    this.#journal.add({ kind: "message", user: session.user.Name, device: session.device, type, data, delayMs, isDelivered: link !== undefined });
    link?.send(JSON.stringify({ Data: data, MessageId: newId(), MessageType: type }), delayMs);
  }

  #remind(session: Session, link: Link): void {
    this.#send(session, link, "ForceKeepAlive", this.#settings.values.keepAliveSeconds);
  }

  #checkKeepAlive(): void {
    const now = this.#clock.monotonic();
    const timeoutMs = this.#settings.values.keepAliveSeconds * 1000;
    if (now - this.#lastCheck < timeoutMs * CHECK_SHARE) return;
    this.#lastCheck = now;
    for (const session of [...this.#sessions.values()]) {
      for (const link of [...session.links]) {
        const silentMs = now - link.lastKeepAlive;
        if (!link.isWatched) continue;
        if (silentMs >= timeoutMs) {
          // Older versions only stop to look after it, and the session stays in its group.
          link.isWatched = false;
          this.#note(session, "lost");
          if (this.#settings.rules.dropsSilent) link.connection.destroy();
        } else if (silentMs > timeoutMs * REMIND_SHARE) {
          this.#remind(session, link);
        }
      }
    }
  }

  #note(session: Session, event: "open" | "closed" | "lost"): void {
    this.#journal.add({ kind: "socket", user: session.user.Name, device: session.device, event });
  }
}
