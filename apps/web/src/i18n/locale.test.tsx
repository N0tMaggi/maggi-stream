import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { settingsStore } from "../features/settings/store.ts";
import { renderApp } from "../test/renderApp.tsx";
import { LOCALES } from "./locale.ts";

afterEach(() => vi.restoreAllMocks());

const systemLanguage = (tag: string) => vi.spyOn(navigator, "language", "get").mockReturnValue(tag);

it.each([["de-AT", "de", "Anmelden"], ["de", "de", "Anmelden"], ["fr-FR", "en", "Sign in"], ["den", "en", "Sign in"]])(
  "follows a system set to %s", async (tag, lang, submit) => {
    systemLanguage(tag);
    renderApp("/", { signedIn: false });
    expect(await screen.findByRole("button", { name: submit })).toBeTruthy();
    expect(document.documentElement.lang).toBe(lang);
  });

it("switches at once and remembers the choice", async () => {
  renderApp("/settings");
  await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Language" }), "Deutsch");

  expect(await screen.findByRole("heading", { name: "Einstellungen" })).toBeTruthy();
  expect(document.documentElement.lang).toBe("de");
  await waitFor(() => expect(document.title).toBe("Einstellungen - maggi-stream"));
  expect(settingsStore.get().language).toBe("de");
  expect(localStorage.getItem("maggi-stream.settings")).toContain('"language":"de"');
});

it("follows a system that changes while the app is open", async () => {
  const language = systemLanguage("en-US");
  renderApp("/settings");
  await screen.findByRole("heading", { name: "Settings" });
  language.mockReturnValue("de-DE");
  fireEvent(window, new Event("languagechange"));
  expect(await screen.findByRole("heading", { name: "Einstellungen" })).toBeTruthy();
});

describe("formats", () => {
  const plain = (text: string) => text.replace(/\s/g, " ");
  const { en, de } = LOCALES;

  it("writes values the way people do in each language", () => {
    expect([en, de].map(({ format }) => plain(format.runtime(8040)))).toEqual(["2 hr 14 min", "2 Std. 14 Min."]);
    expect([en, de].map(({ format }) => format.runtime(7200)).map(plain)).toEqual(["2 hr", "2 Std."]);
    expect([en, de].map(({ format }) => format.bitrate(4_600_000))).toEqual(["4.6 Mbps", "4,6 Mbit/s"]);
    expect([en, de].map(({ format }) => plain(format.size(3.2 * 1024 ** 3)))).toEqual(["3.2 GB", "3,2 GB"]);
    expect([en, de].map(({ format }) => plain(format.percent(0.34)))).toEqual(["34%", "34 %"]);
    expect([en, de].map(({ format }) => format.languageName("ger"))).toEqual(["German", "Deutsch"]);
    expect(de.format.languageName("not a tag")).toBe("not a tag");
  });

  it("counts titles", () => {
    expect([0, 1, 1200].map(en.t.library.count)).toEqual(["0 titles", "1 title", "1,200 titles"]);
    expect([1, 1200].map(de.t.library.count)).toEqual(["1 Titel", "1.200 Titel"]);
  });
});
