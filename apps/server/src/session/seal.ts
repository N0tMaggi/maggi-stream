import { createCipheriv, createDecipheriv, hkdfSync, randomBytes } from "node:crypto";

const ALGORITHM = "aes-256-gcm";
const KEY_BYTES = 32;
const IV_BYTES = 12;
const TAG_BYTES = 16;

/** Encrypts and authenticates small JSON values with a key derived from the server secret. */
export class Sealer {
  readonly #key: Buffer;
  readonly #purpose: Buffer;

  /** Values sealed for one purpose cannot be opened for another one. */
  constructor(secret: string, purpose: string) {
    this.#purpose = Buffer.from(purpose);
    this.#key = Buffer.from(hkdfSync("sha256", secret, "maggi-stream", this.#purpose, KEY_BYTES));
  }

  seal(value: unknown): string {
    const iv = randomBytes(IV_BYTES);
    const cipher = createCipheriv(ALGORITHM, this.#key, iv, { authTagLength: TAG_BYTES }).setAAD(this.#purpose);
    const encrypted = Buffer.concat([cipher.update(JSON.stringify(value), "utf8"), cipher.final()]);
    return Buffer.concat([iv, cipher.getAuthTag(), encrypted]).toString("base64url");
  }

  /** Returns `null` for anything that was not sealed with the same secret and purpose. */
  open(sealed: string): unknown {
    const data = Buffer.from(sealed, "base64url");
    if (data.length <= IV_BYTES + TAG_BYTES) return null;
    try {
      const decipher = createDecipheriv(ALGORITHM, this.#key, data.subarray(0, IV_BYTES), { authTagLength: TAG_BYTES })
        .setAAD(this.#purpose)
        .setAuthTag(data.subarray(IV_BYTES, IV_BYTES + TAG_BYTES));
      const decrypted = Buffer.concat([decipher.update(data.subarray(IV_BYTES + TAG_BYTES)), decipher.final()]);
      return JSON.parse(decrypted.toString("utf8"));
    } catch {
      return null;
    }
  }
}
