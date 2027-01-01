import { createServer } from "node:http";
import { connect } from "node:net";
import type { AddressInfo, Socket } from "node:net";
import { afterAll, beforeAll, expect, test } from "vitest";
import { WebSocketConnection } from "./web-socket.ts";

const server = createServer();
const messages: string[] = [];
let closed = 0;
const open: Socket[] = [];

beforeAll(async () => {
  server.on("upgrade", (request, socket, head) => {
    const connection = WebSocketConnection.accept(request, socket, head);
    if (!connection) return;
    connection.onMessage = (text) => {
      messages.push(text);
      connection.send(text);
    };
    connection.onClosed = () => closed++;
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
});
afterAll(() => {
  for (const socket of open) socket.destroy();
  server.close();
});

const port = (): number => (server.address() as AddressInfo).port;

function frame(first: number, payload: Buffer | string, isMasked = true): Buffer {
  const data = typeof payload === "string" ? Buffer.from(payload) : payload;
  const mask = Buffer.from([1, 2, 3, 4]);
  const length = data.length < 126 ? [data.length] : data.length < 65_536 ? [126, data.length >> 8, data.length & 255]
    : [127, 0, 0, 0, 0, ...[24, 16, 8, 0].map((shift) => (data.length >> shift) & 255)];
  length[0] = (length[0] ?? 0) | (isMasked ? 0x80 : 0);
  return Buffer.concat([Buffer.from([first, ...length]), ...(isMasked ? [mask, Buffer.from(data.map((byte, index) => byte ^ (mask[index % 4] ?? 0)))] : [data])]);
}

/** Opens a connection by hand, so that it can send what a good client would not. */
async function raw(headers = "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13") {
  const socket = connect(port(), "127.0.0.1");
  open.push(socket);
  let received = Buffer.alloc(0);
  let isEnded = false;
  let look = (): void => {};
  socket.on("data", (chunk: Buffer) => {
    received = Buffer.concat([received, chunk]);
    look();
  });
  socket.on("close", () => {
    isEnded = true;
    look();
  });
  const until = (condition: () => boolean): Promise<void> => new Promise((resolve) => {
    look = () => condition() && resolve();
    look();
  });
  socket.write(`GET /socket HTTP/1.1\r\nHost: mock\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n${headers}\r\n\r\n`);
  await until(() => received.includes("\r\n\r\n"));
  const answer = received.subarray(0, received.indexOf("\r\n\r\n")).toString();
  received = received.subarray(received.indexOf("\r\n\r\n") + 4);
  return {
    socket, answer,
    /** The next bytes from the server. */
    read: async (length: number): Promise<Buffer> => {
      await until(() => received.length >= length || isEnded);
      const bytes = received.subarray(0, length);
      received = received.subarray(length);
      return bytes;
    },
    ended: () => until(() => isEnded),
  };
}

const closeFrame = (code: number): Buffer => Buffer.from([0x88, 2, code >> 8, code & 255]);

test("shakes hands as in the RFC", async () => {
  const { answer } = await raw();
  expect(answer).toContain("101 Switching Protocols");
  expect(answer).toContain("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
  expect((await raw("Sec-WebSocket-Version: 13")).answer).toContain("400");
  expect((await raw("Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 8")).answer).toContain("400");
});

test("works with a normal client, for short and long messages", async () => {
  const socket = new WebSocket(`ws://127.0.0.1:${port()}/socket`);
  await new Promise((resolve) => socket.addEventListener("open", resolve));
  for (const text of ["", "Grüße 🎬", "x".repeat(200), "y".repeat(65_536)]) {
    const answer = new Promise((resolve) => socket.addEventListener("message", ({ data }) => resolve(data), { once: true }));
    socket.send(text);
    expect(await answer).toBe(text);
  }
  const end = new Promise<CloseEvent>((resolve) => socket.addEventListener("close", resolve));
  socket.close(1000);
  expect((await end).wasClean).toBe(true);
});

test("puts fragments and single bytes together, with a ping in between", async () => {
  const { socket, read } = await raw();
  const bytes = Buffer.concat([frame(0x01, "Gr"), frame(0x89, "hi"), frame(0x00, "ü"), frame(0x80, "n")]);
  for (const byte of bytes) socket.write(Buffer.from([byte]));
  expect(await read(4)).toEqual(Buffer.from([0x8a, 2, 104, 105]));
  expect((await read(7)).subarray(2).toString()).toBe("Grün");
});

test("answers a close and tells its owner once", async () => {
  const before = closed;
  const { socket, read, ended } = await raw();
  socket.write(frame(0x88, Buffer.from([3, 232])));
  expect(await read(4)).toEqual(closeFrame(1000));
  await ended();
  expect(closed).toBe(before + 1);
});

test.each([
  ["a frame without mask", frame(0x81, "a", false), 1002],
  ["reserved bits", frame(0xc1, "a"), 1002],
  ["an unknown kind", frame(0x83, "a"), 1002],
  ["a ping in fragments", frame(0x09, "a"), 1002],
  ["a continuation of nothing", frame(0x80, "a"), 1002],
  ["a second start", Buffer.concat([frame(0x01, "a"), frame(0x81, "b")]), 1002],
  ["a broken close", frame(0x88, Buffer.from([1])), 1002],
  ["broken text", frame(0x81, Buffer.from([0xff, 0xfe])), 1007],
  ["a message that is too long", frame(0x81, Buffer.alloc(65_537)), 1009],
  ["fragments that are too long together", Buffer.concat([frame(0x01, Buffer.alloc(40_000)), frame(0x80, Buffer.alloc(40_000))]), 1009],
])("ends the connection after %s", async (_name, bytes, code) => {
  const count = messages.length;
  const { socket, read, ended } = await raw();
  socket.write(bytes);
  expect(await read(4)).toEqual(closeFrame(code));
  await ended();
  expect(messages).toHaveLength(count);
});
