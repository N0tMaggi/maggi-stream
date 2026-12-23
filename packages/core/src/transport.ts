/** The signed-in user as both the server and the desktop shell report it. */
export interface SessionUser {
  id: string;
  name: string;
  avatarTag: string | null;
  canManageSubtitles: boolean;
}

/**
 * Carries requests to Jellyfin. Implementations add authentication on their
 * own side; client code never sees an access token.
 */
export interface Transport {
  /** `path` is a Jellyfin path such as `/Users/Me`, `query` is encoded by the transport. */
  request<T>(method: "GET" | "POST" | "DELETE", path: string, options?: RequestOptions): Promise<T>;
  /** URL that can be used directly in `src` attributes. Must not contain credentials. */
  url(path: string, query?: Query): string;
  session(): Promise<SessionUser | null>;
  login(username: string, password: string): Promise<SessionUser>;
  logout(): Promise<void>;
}

export type Query = Record<string, string | number | boolean | undefined>;

export interface RequestOptions {
  query?: Query;
  body?: unknown;
  /** Lets the request finish after the page has been closed. */
  keepalive?: boolean;
}
