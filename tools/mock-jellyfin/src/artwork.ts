import { createHash } from "node:crypto";

const BLACK = "#0D0D0D";
const CHARCOAL = "#1C1C1C";
const GRAY = "#484848";
const YELLOW = "#FFD522";
const GOLD = "#B89A16";
const WHITE = "#F5F5F5";

const escape = (text: string): string => text.replace(/[&<>"]/g, (character) => `&#${character.charCodeAt(0)};`);

function wrap(text: string, maxLength: number): string[] {
  return text.split(" ").reduce<string[]>((lines, word) => {
    const last = lines.at(-1);
    if (last !== undefined && last.length + word.length < maxLength) return [...lines.slice(0, -1), `${last} ${word}`];
    return [...lines, word];
  }, []);
}

/** One of four simple scenes, chosen and varied by the seed. */
function scene(seed: string, width: number, height: number): string {
  const bytes = createHash("sha256").update(seed).digest();
  const value = (index: number): number => (bytes[index] ?? 0) / 255;
  const horizon = height * (0.5 + value(1) * 0.2);
  const disc = (color: string): string =>
    `<circle cx="${width * (0.25 + value(2) * 0.5)}" cy="${horizon - height * 0.12}" r="${Math.min(width, height) * (0.14 + value(3) * 0.12)}" fill="${color}"/>`;
  switch ((bytes[0] ?? 0) % 4) {
    case 0: {
      const ridge = (offset: number, color: string): string => {
        const points = Array.from({ length: 9 }, (_, index) =>
          `${(width / 8) * index},${horizon + offset - value(index + 4 + (offset > 0 ? 9 : 0)) * height * 0.18}`);
        return `<polygon points="0,${height} ${points.join(" ")} ${width},${height}" fill="${color}"/>`;
      };
      return disc(YELLOW) + ridge(0, GRAY) + ridge(height * 0.14, CHARCOAL);
    }
    case 1:
      return Array.from({ length: 12 }, (_, index) => {
        const barHeight = height * (0.15 + value(index + 4) * 0.45);
        return `<rect x="${(width / 12) * index + 3}" y="${horizon + height * 0.12 - barHeight}" width="${width / 12 - 6}" height="${barHeight}" fill="${index === (bytes[20] ?? 0) % 12 ? YELLOW : GRAY}"/>`;
      }).join("");
    case 2:
      return Array.from({ length: 7 }, (_, index) =>
        `<circle cx="${width / 2}" cy="${horizon - height * 0.1}" r="${(Math.min(width, height) * (index + 1)) / 13}" fill="none" stroke="${index === (bytes[21] ?? 0) % 7 ? YELLOW : GRAY}" stroke-width="${6 + value(index + 4) * 8}"/>`).join("");
    default:
      return `${disc(GOLD)}${Array.from({ length: 6 }, (_, index) =>
        `<path d="M0 ${horizon + index * height * 0.045} Q ${width / 4} ${horizon + index * height * 0.045 - height * 0.05 * value(index + 4)} ${width / 2} ${horizon + index * height * 0.045} T ${width} ${horizon + index * height * 0.045}" fill="none" stroke="${index === 0 ? YELLOW : GRAY}" stroke-width="5"/>`).join("")}`;
  }
}

function svg(width: number, height: number, content: string): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="Inter, Segoe UI, sans-serif"><rect width="100%" height="100%" fill="${BLACK}"/>${content}</svg>`;
}

export function poster(title: string, caption: string): string {
  const lines = wrap(title, 14);
  const top = 830 - lines.length * 68;
  const text = lines.map((line, index) => `<text x="44" y="${top + index * 68}" font-size="60" font-weight="700" fill="${WHITE}">${escape(line)}</text>`).join("");
  return svg(600, 900, `${scene(title, 600, 900)}<rect y="${top - 90}" width="600" height="${990 - top}" fill="${BLACK}" opacity="0.86"/>${text}<rect x="44" y="${842 - 20}" width="56" height="6" fill="${YELLOW}"/><text x="44" y="868" font-size="26" fill="#A3A3A3">${escape(caption)}</text>`);
}

export const backdrop = (title: string): string => svg(1920, 1080, scene(title, 1920, 1080));

export function portrait(name: string): string {
  const initials = name.split(" ").map((part) => part[0] ?? "").join("");
  return svg(400, 400, `<circle cx="200" cy="200" r="190" fill="${CHARCOAL}" stroke="${GRAY}" stroke-width="4"/><text x="200" y="240" font-size="120" font-weight="700" text-anchor="middle" fill="${YELLOW}">${escape(initials)}</text>`);
}
