import { letterbox, type Rect, type Size } from "./enhance/geometry.ts";

const FILL = "position:absolute;inset:0;width:100%;height:100%;";

/**
 * The stacked elements of the player: video, canvas and subtitles. Nothing
 * here may put filters, opacity or transforms on the video, because the
 * browser would then stop handing it to the GPU driver.
 */
export class Surface {
  readonly video = document.createElement("video");
  readonly canvas = document.createElement("canvas");
  readonly subtitles = document.createElement("div");
  /** Canvas size in device pixels. */
  size: Size = { width: 0, height: 0 };
  readonly #root = document.createElement("div");
  readonly #observer: ResizeObserver;
  readonly #onResize: () => void;

  constructor(onResize: () => void) {
    this.#onResize = onResize;
    this.#root.style.cssText = `${FILL}background:#000;overflow:hidden;`;
    this.video.style.cssText = `${FILL}object-fit:contain;`;
    this.video.playsInline = true;
    this.video.preload = "auto";
    this.canvas.style.cssText = `${FILL}display:none;pointer-events:none;`;
    this.canvas.setAttribute("aria-hidden", "true");
    this.subtitles.style.cssText = "position:absolute;pointer-events:none;";
    this.#root.append(this.video, this.canvas, this.subtitles);
    this.#observer = new ResizeObserver(([entry]) => { if (entry) this.#measure(entry); });
    this.video.addEventListener("resize", () => this.#placeSubtitles());
  }

  mount(host: HTMLElement): void {
    if (getComputedStyle(host).position === "static") host.style.position = "relative";
    host.append(this.#root);
    this.#observer.disconnect();
    try {
      this.#observer.observe(this.#root, { box: "device-pixel-content-box" });
    } catch {
      this.#observer.observe(this.#root); // Safari
    }
  }

  /** Picture area in device pixels. */
  pictureRect(): Rect {
    const { videoWidth, videoHeight } = this.video;
    return letterbox(this.size, videoWidth > 0 ? videoWidth / videoHeight : 16 / 9);
  }

  destroy(): void {
    this.#observer.disconnect();
    this.#root.remove();
  }

  #measure(entry: ResizeObserverEntry): void {
    const exact = entry.devicePixelContentBoxSize?.[0];
    this.size = exact
      ? { width: exact.inlineSize, height: exact.blockSize }
      : {
        width: Math.round(entry.contentRect.width * devicePixelRatio),
        height: Math.round(entry.contentRect.height * devicePixelRatio),
      };
    this.#placeSubtitles();
    this.#onResize();
  }

  #placeSubtitles(): void {
    if (this.size.width === 0 || this.size.height === 0) return;
    const { x, y, width, height } = this.pictureRect();
    const { style } = this.subtitles;
    style.left = `${(100 * x) / this.size.width}%`;
    style.top = `${(100 * y) / this.size.height}%`;
    style.width = `${(100 * width) / this.size.width}%`;
    style.height = `${(100 * height) / this.size.height}%`;
  }
}
