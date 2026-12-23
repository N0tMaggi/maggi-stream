/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Development only: `1` runs the UI against an in-memory server and player. */
  readonly VITE_FAKE?: string;
}
