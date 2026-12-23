import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { ServerAddressField } from "./ServerAddressField.tsx";

it("accepts an address without a scheme and shows the completed one", async () => {
  const user = userEvent.setup();
  let stored: string | null = null;
  const set = vi.fn(async () => {
    stored = "http://192.168.1.5:8096";
  });
  const onChange = vi.fn();
  render(
    <QueryClientProvider client={new QueryClient()}>
      <ServerAddressField address={{ get: () => stored, set }} onChange={onChange} />
    </QueryClientProvider>,
  );
  const field = screen.getByLabelText<HTMLInputElement>("Jellyfin address");
  await user.type(field, "192.168.1.5:8096/web/#/home{Enter}");
  expect(await screen.findByRole("button", { name: "Connected" })).toBeTruthy();
  expect(set).toHaveBeenCalledWith("192.168.1.5:8096/web/#/home");
  expect(field.value).toBe("http://192.168.1.5:8096");
  expect(field.validity.valid).toBe(true);
  expect(onChange).toHaveBeenLastCalledWith(true);
});
