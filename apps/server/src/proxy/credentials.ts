/** Spellings under which Jellyfin or Emby accept an access token in a query. */
const CREDENTIAL_PARAMETERS: ReadonlySet<string> = new Set([
  "apikey", "token", "accesstoken", "xembytoken", "xmediabrowsertoken", "xembyauthorization", "authorization",
]);

const isCredential = (name: string): boolean => CREDENTIAL_PARAMETERS.has(name.toLowerCase().replace(/[-_]/g, ""));

/** Drops tokens from a query sent by the browser. Only the session decides who is signed in. */
export function cleanQuery(search: string): URLSearchParams {
  return new URLSearchParams([...new URLSearchParams(search)].filter(([name]) => !isCredential(name)));
}

/** Removes `ApiKey` and `api_key` from every URL in a text, such as an HLS playlist. */
export function stripCredentials(text: string): string {
  return text.replace(/(?<=[?&])api_?key=[^&\s"']*&?/gi, "");
}

/** Same for a JSON document, whose strings may contain escaped characters. */
export function stripCredentialsFromJson(json: string): string {
  return JSON.stringify(JSON.parse(json, (_key, value: unknown) => (typeof value === "string" ? stripCredentials(value) : value)));
}
