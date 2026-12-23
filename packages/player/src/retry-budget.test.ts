import { expect, it } from "vitest";
import { RetryBudget } from "./retry-budget.ts";

it("counts attempts and recovers after the window", () => {
  const budget = new RetryBudget(2, 1000);
  expect([budget.take(0), budget.take(100), budget.take(200)]).toEqual([1, 2, null]);
  expect(budget.take(1050)).toBe(2);
});
