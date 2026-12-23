export interface PassDefinition {
  /** Names of the input textures as the shader sees them. */
  inputs: readonly string[];
  /** Reads the video frame through the external texture `frame`. */
  external?: true;
  /** WGSL with a fragment entry point `main`. */
  code: string;
  constants?: Record<string, number>;
}

/** Tags WGSL so that editors can highlight it. */
export const wgsl = (parts: TemplateStringsArray, ...values: (string | number)[]): string =>
  String.raw({ raw: parts }, ...values);
