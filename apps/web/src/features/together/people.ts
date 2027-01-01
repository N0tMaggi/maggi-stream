import type { TogetherGroup } from "../../platform/platform.ts";

const MAX_LENGTH = 40;

/** For a name inside a sentence, which has to stay readable. */
export function shortName(name: string): string {
  const characters = [...name];
  return characters.length > MAX_LENGTH ? `${characters.slice(0, MAX_LENGTH).join("")}…` : name;
}

/** Everybody once, with the number of their devices. */
export function peopleIn({ participants }: TogetherGroup): { name: string; devices: number }[] {
  const devices = new Map<string, number>();
  for (const name of participants) devices.set(name, (devices.get(name) ?? 0) + 1);
  return [...devices].map(([name, count]) => ({ name, devices: count }));
}
