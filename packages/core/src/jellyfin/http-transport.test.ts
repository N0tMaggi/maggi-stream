import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, HttpTransport } from "../index.ts";

const answer = (response: Response | Error) => {
  const fetchMock = vi.fn(() => (response instanceof Error ? Promise.reject(response) : Promise.resolve(response)));
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
};
afterEach(() => vi.unstubAllGlobals());

describe("HttpTransport", () => {
  const transport = new HttpTransport();

  it("builds same-origin addresses and leaves out undefined values", () => {
    expect(transport.url("/Items", { Genres: "A & B", Limit: 0, ParentId: undefined })).toBe("/api/jf/Items?Genres=A+%26+B&Limit=0");
    expect(transport.url("/Items")).toBe("/api/jf/Items");
  });

  it("passes keepalive on and accepts empty answers", async () => {
    const fetchMock = answer(new Response(null, { status: 204 }));
    await expect(transport.request("POST", "/Sessions/Playing/Stopped", { body: { a: 1 }, keepalive: true })).resolves.toBeUndefined();
    expect(fetchMock).toHaveBeenCalledWith("/api/jf/Sessions/Playing/Stopped", expect.objectContaining({ keepalive: true, body: '{"a":1}' }));
  });

  it.each([
    [new Response('{"error":{"code":"rate-limited","message":"Wait."}}', { status: 429 }), "rate-limited", "Wait."],
    [new Response("<html>", { status: 502 }), "unreachable", "The server answered with status 502."],
    [new Response('{"error":{"code":"odd"}}', { status: 500 }), "unknown", "The server answered with status 500."],
    [new TypeError("failed"), "unreachable", "The server does not respond."],
  ])("turns failures into ApiError (%#)", async (response, code, message) => {
    answer(response);
    const error = await transport.session().catch((cause: unknown) => cause);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ code, message });
  });
});
