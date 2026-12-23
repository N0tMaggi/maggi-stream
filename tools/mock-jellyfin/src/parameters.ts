/** Query parameters with case-insensitive names, as in ASP.NET. */
export class Parameters {
  readonly #values: ReadonlyMap<string, string>;

  constructor(search: string) {
    this.#values = new Map([...new URLSearchParams(search)].map(([name, value]) => [name.toLowerCase(), value]));
  }

  get(name: string): string | undefined {
    return this.#values.get(name.toLowerCase());
  }

  flag(name: string): boolean | undefined {
    const value = this.get(name)?.toLowerCase();
    return value === undefined ? undefined : value === "true";
  }

  list(name: string, separator = ","): string[] {
    return this.get(name)?.split(separator).filter(Boolean) ?? [];
  }
}
