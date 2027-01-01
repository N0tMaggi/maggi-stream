import { expect, test } from "vitest";
import { parseIso, toIso } from "./clock.ts";
import { ClockComparison } from "./viewer-clock.ts";

test("writes times like .NET", () => {
  const start = Date.UTC(2027, 0, 1, 10);
  expect(toIso(start)).toBe("2027-01-01T10:00:00.0000000Z");
  expect(toIso(start + 0.5)).toBe("2027-01-01T10:00:00.0005000Z");
  expect(toIso(start + 120)).toBe("2027-01-01T10:00:00.12Z");
  expect(toIso(start + 123.4567)).toMatch(/^2027-01-01T10:00:00\.12345[67]\dZ$/);
  expect(toIso(start + 999.99999)).toBe("2027-01-01T10:00:01.0000000Z");
});

test("reads times with any number of decimals and without a zone", () => {
  const start = Date.UTC(2027, 0, 1, 10);
  expect(parseIso("2027-01-01T10:00:00Z")).toBe(start);
  expect(parseIso("2027-01-01T10:00:00.1234567Z")).toBeCloseTo(start + 123.4567, 2);
  expect(parseIso("2027-01-01T11:00:00.5+01:00")).toBe(start + 500);
  expect(parseIso("2027-01-01T10:00:00")).toBe(start);
  expect(parseIso("yesterday")).toBeUndefined();
});

/** A question that takes `there` and `back` milliseconds, to a server that is `ahead`. */
const ask = (sent: number, ahead: number, there: number, back: number) =>
  ({ sent, received: sent + there + ahead, answered: sent + there + ahead, arrived: sent + there + back });

test("trusts the quickest answer about the time", () => {
  const comparison = new ClockComparison();
  comparison.add(ask(0, 5000, 300, 20));
  expect(comparison.offsetMs).toBe(5140);
  comparison.add(ask(1000, 5000, 10, 10));
  comparison.add(ask(2000, 5000, 20, 400));
  expect([comparison.offsetMs, comparison.pingMs]).toEqual([5000, 10]);
});

test("notices that a clock was set", () => {
  const comparison = new ClockComparison();
  comparison.add(ask(0, 5000, 10, 10));
  comparison.add(ask(1000, 9000, 50, 50));
  expect(comparison.offsetMs).toBe(9000);
});
