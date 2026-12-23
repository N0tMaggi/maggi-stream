const LINES: Readonly<Record<string, readonly string[]>> = {
  eng: ["Did you hear that?", "It came from the other side.", "Nobody has been there for years.", "Then who switched on the light?"],
  ger: ["Hast du das gehört?", "Es kam von der anderen Seite.", "Da war seit Jahren niemand mehr.", "Und wer hat dann das Licht angemacht?"],
};
const CUE_EVERY = 5;
const CUE_LENGTH = 3.5;

const timestamp = (seconds: number): string => new Date(seconds * 1000).toISOString().slice(11, 23);

export function webVtt(language: string, seconds: number): string {
  const lines = LINES[language] ?? LINES["eng"] ?? [];
  const cues = Array.from({ length: Math.floor(seconds / CUE_EVERY) }, (_, index) => {
    const start = index * CUE_EVERY + 1;
    return `${timestamp(start)} --> ${timestamp(start + CUE_LENGTH)}\n${lines[index % lines.length] ?? ""}`;
  });
  return `WEBVTT\n\n${cues.join("\n\n")}\n`;
}
