import {
  BUILT_IN_PRESETS, DEFAULT_ENHANCE, ENHANCE_CONTROLS, sanitizeEnhance,
  type EnhanceSettings, type PlaybackSource,
} from "@maggi-stream/core";
import { createWebPlayer } from "../src/index.ts";

const CLIPS = [
  "film-720.mp4", "film-720-low.mp4", "film-720-blocky.mp4", "pattern-720.mp4", "bars-720.mp4",
  "gradient-720.mp4", "shape-4x3.mp4", "shape-239.mp4", "shape-239-bars.mp4", "shape-anamorphic.mp4",
  "hdr-720.mp4", "hls/index.m3u8", "missing.mp4",
];

const element = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;

const player = createWebPlayer({
  onCapabilitiesChange: () => void player.capabilities().then((value) => console.info("capabilities", value)),
});
let settings: EnhanceSettings = { ...DEFAULT_ENHANCE, engine: "custom" };

function apply(change: Partial<EnhanceSettings>): void {
  settings = sanitizeEnhance({ ...settings, ...change });
  player.setEnhance(settings);
  renderControls();
}

function load(url: string, startSeconds = 0): Promise<void> {
  const source: PlaybackSource = {
    itemId: url, versionId: url, playSessionId: "demo", method: "direct",
    protocol: url.endsWith(".m3u8") ? "hls" : "file",
    url, startSeconds, durationSeconds: null, audioIndex: null, subtitleIndex: null,
    subtitleUrl: url.startsWith("blob:") ? null : "media/subtitles.vtt",
    version: {
      id: url, name: url, container: null, sizeBytes: null, bitrate: null, video: null, audio: [], subtitles: [],
    },
  };
  return player.load(source);
}

function renderControls(): void {
  element("controls").replaceChildren(...ENHANCE_CONTROLS
    .filter((control) => control.targets.includes("webgpu"))
    .map((control) => {
      const label = document.createElement("label");
      const value = settings[control.key];
      label.title = control.description;
      label.append(control.label);
      if (control.type === "range") {
        const input = document.createElement("input");
        Object.assign(input, { type: "range", min: control.min, max: control.max, step: control.step });
        input.value = String(value);
        const output = document.createElement("output");
        output.value = input.value;
        input.addEventListener("input", () => {
          output.value = input.value;
          settings = { ...settings, [control.key]: input.valueAsNumber };
          player.setEnhance(settings);
        });
        label.append(output, input);
      } else if (control.type === "select") {
        const select = document.createElement("select");
        select.append(...control.options.map((option) => new Option(option.label, option.value)));
        select.value = String(value);
        select.addEventListener("change", () => apply({ [control.key]: select.value }));
        label.append(select);
      }
      return label;
    }));
}

const clips = element<HTMLSelectElement>("clips");
clips.append(...CLIPS.map((name) => new Option(name)));
clips.addEventListener("change", () => void load(`media/${clips.value}`));

const presets = element<HTMLSelectElement>("presets");
presets.append(...BUILT_IN_PRESETS.map(({ id, name }) => new Option(name, id)));
presets.addEventListener("change", () => {
  const preset = BUILT_IN_PRESETS.find(({ id }) => id === presets.value);
  if (preset) apply(preset.settings);
});

const openFile = (file: File | undefined): void => { if (file) void load(URL.createObjectURL(file)); };
const file = element<HTMLInputElement>("file");
file.addEventListener("change", () => openFile(file.files?.[0]));
document.addEventListener("dragover", (event) => event.preventDefault());
document.addEventListener("drop", (event) => {
  event.preventDefault();
  openFile(event.dataTransfer?.files[0]);
});

element("toggle").addEventListener("click", () => {
  void (player.getState().status === "paused" ? player.play() : player.pause());
});
element("back").addEventListener("click", () => void player.seek(0));
const split = element<HTMLInputElement>("split");
split.addEventListener("input", () => {
  const value = split.valueAsNumber;
  element<HTMLOutputElement>("split-value").value = value < 0 ? "off" : `${value}%`;
  player.setCompare(value < 0 ? null : value / 100);
});

setInterval(() => {
  void player.stats().then((stats) => {
    element("stats").textContent = JSON.stringify({ ...player.getState(), ...stats }, null, 1);
  });
}, 500);

// For scripted checks from the browser console.
Object.assign(window, { player, apply, load, defaults: DEFAULT_ENHANCE });

renderControls();
await player.mount(element("stage"));
player.setMuted(true);
player.setEnhance(settings);
await load(`media/${CLIPS[0]}`);
