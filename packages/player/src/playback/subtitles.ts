/** Vertical text position in percent of the picture height, `null` for the usual place. */
export function cueTop({ line, snapToLines }: Pick<VTTCue, "line" | "snapToLines">): number | null {
  if (line === "auto") return null;
  if (!snapToLines) return Math.min(90, Math.max(0, line));
  // Line numbers count from the top; negative ones count from the bottom, where text goes anyway.
  return line >= 0 && line < 8 ? 4 + line * 6 : null;
}

const ALIGNMENT: Record<AlignSetting, string> = {
  start: "left", left: "left", center: "center", end: "right", right: "right",
};

/**
 * Draws WebVTT cues above the picture. The browser parses the file through a
 * hidden track; showing it natively would put the text below the canvas.
 *
 * Styling hooks: `--subtitle-scale` and `--subtitle-bottom` on any ancestor.
 */
export class SubtitleOverlay {
  readonly #video: HTMLVideoElement;
  readonly #layer: HTMLElement;
  #release: (() => void) | null = null;

  constructor(video: HTMLVideoElement, layer: HTMLElement) {
    this.#video = video;
    this.#layer = layer;
    layer.style.containerType = "size";
  }

  async load(url: string, signal: AbortSignal): Promise<void> {
    this.clear();
    const response = await fetch(url, { signal });
    if (!response.ok) throw new Error(`Subtitles failed with status ${response.status}.`);
    const text = await response.blob();
    signal.throwIfAborted();

    const objectUrl = URL.createObjectURL(new Blob([text], { type: "text/vtt" }));
    const element = document.createElement("track");
    element.kind = "subtitles";
    element.src = objectUrl;
    this.#video.append(element);
    const { track } = element;
    track.mode = "hidden";
    const draw = (): void => this.#draw(track);
    track.addEventListener("cuechange", draw);
    this.#release = () => {
      track.removeEventListener("cuechange", draw);
      track.mode = "disabled";
      element.remove();
      URL.revokeObjectURL(objectUrl);
    };
  }

  clear(): void {
    this.#release?.();
    this.#release = null;
    this.#layer.replaceChildren();
  }

  #draw(track: TextTrack): void {
    const cues = [...(track.activeCues ?? [])].filter((cue) => cue instanceof VTTCue);
    const bottom = document.createElement("div");
    bottom.style.cssText = "position:absolute;left:5%;right:5%;bottom:var(--subtitle-bottom,6%);";
    const boxes = cues.map((cue) => {
      const box = this.#createBox(cue);
      const top = cueTop(cue);
      if (top === null) {
        bottom.append(box);
        return null;
      }
      box.style.cssText += `position:absolute;left:5%;right:5%;top:${top}%;`;
      return box;
    });
    this.#layer.replaceChildren(...boxes.filter((box) => box !== null), ...(bottom.hasChildNodes() ? [bottom] : []));
  }

  #createBox(cue: VTTCue): HTMLElement {
    const box = document.createElement("div");
    box.style.cssText = "font-size:calc(max(4.6cqmin, 14px) * var(--subtitle-scale, 1));line-height:1.3;"
      + "font-weight:500;color:#fff;white-space:pre-line;"
      + "text-shadow:0 0 .12em #000,0 0 .12em #000,0 .06em .2em #000;";
    box.style.textAlign = ALIGNMENT[cue.align];
    box.append(cue.getCueAsHTML());
    return box;
  }
}
