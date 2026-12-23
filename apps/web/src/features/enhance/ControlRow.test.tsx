import { ENHANCE_CONTROLS, ENHANCE_HELP } from "@maggi-stream/core";
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { ControlRow } from "./ControlRow.tsx";

const engine = ENHANCE_CONTROLS.find(({ key }) => key === "engine")!;

it("explains the chosen option and all others on request", () => {
  render(<ControlRow control={engine} value="custom" resetValue="custom" disabled={false} reason={null} onChange={vi.fn()} />);
  expect(screen.getByText(/improves every frame live/)).toBeTruthy();
  expect(screen.queryByText(ENHANCE_HELP.engine)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "About Engine" }));
  expect(screen.getByText(ENHANCE_HELP.engine)).toBeTruthy();
  expect(screen.getByText(/Needs the least power/)).toBeTruthy();
});

it("can explain a setting that is switched off", () => {
  render(<ControlRow control={engine} value="native" resetValue="native" disabled reason="Not here." onChange={vi.fn()} />);
  expect(screen.getByText("Not here.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "About Engine" }));
  expect(screen.getByText(ENHANCE_HELP.engine)).toBeTruthy();
});
