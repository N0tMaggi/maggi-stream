import { createHash } from "node:crypto";
import type { IncomingMessage } from "node:http";
import type { Duplex } from "node:stream";

const ACCEPT_SUFFIX = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const MAX_MESSAGE_BYTES = 64 * 1024;
/** How long the other side may take to answer a close frame. */
const CLOSE_TIMEOUT_MS = 2000;

const CONTINUATION = 0, TEXT = 1, BINARY = 2, CLOSE = 8, PING = 9, PONG = 10;
export const CLOSE_NORMAL = 1000;
const CLOSE_PROTOCOL_ERROR = 1002, CLOSE_NO_STATUS = 1005, CLOSE_INVALID_TEXT = 1007, CLOSE_TOO_BIG = 1009;

const isCloseCode = (code: number): boolean => (code >= 1000 && code <= 1014 && ![1004, 1005, 1006].includes(code)) || (code >= 3000 && code < 5000);

export const isWebSocketRequest = (request: IncomingMessage): boolean => request.headers.upgrade?.toLowerCase() === "websocket";

/** Answers a request for a web socket with a normal HTTP status instead. */
export function refuse(socket: Duplex, status: number, reason: string): void {
  socket.end(`HTTP/1.1 ${status} ${reason}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n`);
}

/** The server side of one web socket (RFC 6455), without extensions. */
export class WebSocketConnection {
  onMessage: (text: string) => void = () => {};
  /** Comes once, however the connection ends. */
  onClosed: () => void = () => {};
  readonly #socket: Duplex;
  #received: Buffer = Buffer.alloc(0);
  #fragments: Buffer[] = [];
  #fragmentBytes = 0;
  #isFragmented = false;
  #isMuted = false;
  #state: "open" | "closing" | "closed" = "open";

  /** Ends the handshake. `null` if the request was not a valid one, which has been answered then. */
  static accept(request: IncomingMessage, socket: Duplex, head: Buffer): WebSocketConnection | null {
    const key = request.headers["sec-websocket-key"] ?? "";
    const isValid = request.method === "GET" && request.headers["sec-websocket-version"] === "13" && /^[A-Za-z0-9+/]{22}==$/.test(key);
    if (!isValid) {
      refuse(socket, 400, "Bad Request");
      return null;
    }
    const accept = createHash("sha1").update(key + ACCEPT_SUFFIX).digest("base64");
    socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
    return new WebSocketConnection(socket, head);
  }

  private constructor(socket: Duplex, head: Buffer) {
    this.#socket = socket;
    socket.on("data", (chunk: Buffer) => this.#receive(chunk));
    socket.on("end", () => socket.end());
    // Every error is followed by "close".
    socket.on("error", () => {});
    socket.on("close", () => this.#end());
    // Later, so that the owner can set its handlers first.
    if (head.length > 0) setImmediate(() => this.#receive(head));
  }

  get isOpen(): boolean {
    return this.#state === "open";
  }

  send(text: string): void {
    if (this.#state === "open") this.#write(TEXT, Buffer.from(text));
  }

  close(code: number): void {
    if (this.#state !== "open") return;
    const payload = Buffer.alloc(2);
    payload.writeUInt16BE(code);
    this.#write(CLOSE, payload);
    this.#state = "closing";
    setTimeout(() => this.destroy(), CLOSE_TIMEOUT_MS).unref();
  }

  /** Cuts the connection without a word. */
  destroy(): void {
    this.#socket.destroy();
    this.#end();
  }

  /** From now on nothing gets through in either direction, and neither side is told. */
  mute(): void {
    this.#isMuted = true;
  }

  #end(): void {
    if (this.#state === "closed") return;
    this.#state = "closed";
    this.onClosed();
  }

  #write(opcode: number, payload: Buffer): void {
    if (this.#isMuted || !this.#socket.writable) return;
    const { length } = payload;
    const header = Buffer.alloc(length < 126 ? 2 : length < 65_536 ? 4 : 10);
    header[0] = 0x80 | opcode;
    if (length < 126) {
      header[1] = length;
    } else if (length < 65_536) {
      header[1] = 126;
      header.writeUInt16BE(length, 2);
    } else {
      header[1] = 127;
      header.writeBigUInt64BE(BigInt(length), 2);
    }
    this.#socket.write(Buffer.concat([header, payload]));
  }

  #receive(chunk: Buffer): void {
    if (this.#isMuted || this.#state === "closed") return;
    this.#received = Buffer.concat([this.#received, chunk]);
    // Each frame can close the connection. Then the rest does not matter.
    while (this.#readFrame());
  }

  /** False while the next frame is not complete. */
  #readFrame(): boolean {
    const data = this.#received;
    const [first, second] = data;
    if (first === undefined || second === undefined) return false;
    const isFinal = (first & 0x80) !== 0;
    const opcode = first & 0x0f;
    const isControl = opcode >= CLOSE;
    const shortLength = second & 0x7f;
    const isKnown = opcode <= BINARY || (opcode >= CLOSE && opcode <= PONG);
    // Clients have to mask everything, and no extension was agreed on that uses the reserved bits.
    if ((first & 0x70) !== 0 || (second & 0x80) === 0 || !isKnown || (isControl && (!isFinal || shortLength > 125))) {
      return this.#fail(CLOSE_PROTOCOL_ERROR);
    }

    let offset = 2;
    let length = shortLength;
    if (shortLength === 126) {
      if (data.length < 4) return false;
      length = data.readUInt16BE(2);
      offset = 4;
    } else if (shortLength === 127) {
      if (data.length < 10) return false;
      length = Number(data.readBigUInt64BE(2));
      offset = 10;
    }
    if (!isControl && this.#fragmentBytes + length > MAX_MESSAGE_BYTES) return this.#fail(CLOSE_TOO_BIG);
    if (data.length < offset + 4 + length) return false;

    const mask = data.subarray(offset, offset + 4);
    const payload = Buffer.from(data.subarray(offset + 4, offset + 4 + length));
    for (let index = 0; index < length; index++) payload[index] = (payload[index] ?? 0) ^ (mask[index % 4] ?? 0);
    this.#received = data.subarray(offset + 4 + length);
    return isControl ? this.#control(opcode, payload) : this.#data(opcode, isFinal, payload);
  }

  #control(opcode: number, payload: Buffer): boolean {
    if (opcode === PING && this.#state === "open") this.#write(PONG, payload);
    if (opcode !== CLOSE) return true;
    const code = payload.length >= 2 ? payload.readUInt16BE(0) : CLOSE_NO_STATUS;
    const isValid = payload.length === 0 || isCloseCode(code);
    if (!isValid) return this.#fail(CLOSE_PROTOCOL_ERROR);
    if (this.#state === "open") this.#write(CLOSE, payload.subarray(0, 2));
    return this.#finish();
  }

  #data(opcode: number, isFinal: boolean, payload: Buffer): boolean {
    // A new message may only start after the one before, and only a started one can go on.
    if ((opcode === CONTINUATION) !== this.#isFragmented) return this.#fail(CLOSE_PROTOCOL_ERROR);
    this.#fragments.push(payload);
    this.#fragmentBytes += payload.length;
    this.#isFragmented = !isFinal;
    if (!isFinal) return true;
    const message = Buffer.concat(this.#fragments);
    this.#fragments = [];
    this.#fragmentBytes = 0;
    let text: string;
    try {
      text = new TextDecoder("utf-8", { fatal: true }).decode(message);
    } catch {
      return this.#fail(CLOSE_INVALID_TEXT);
    }
    if (this.#state === "open") this.onMessage(text);
    return true;
  }

  #fail(code: number): false {
    this.close(code);
    return this.#finish();
  }

  /** Lets the last frame go out before the connection ends. */
  #finish(): false {
    this.#socket.end();
    this.#end();
    // A client that never closes its side would keep the connection forever.
    setTimeout(() => this.#socket.destroy(), CLOSE_TIMEOUT_MS).unref();
    return false;
  }
}
