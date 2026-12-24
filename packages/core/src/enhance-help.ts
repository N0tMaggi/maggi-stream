import type { EnhanceGroup, EnhanceKey, EnhanceSettings } from "./enhance.ts";

/** Settings that offer named choices instead of a number or a switch. */
type ChoiceKey = { [K in EnhanceKey]: EnhanceSettings[K] extends string ? K : never }[EnhanceKey];

/** What each group is for, in one sentence. */
export const GROUP_HELP: Readonly<Record<EnhanceGroup, string>> = {
  frame: "Decides how the film sits on your screen. Works with both engines. Presets leave it as it is.",
  engine: "Decides who works on the picture: your graphics driver or maggi-stream.",
  scaling: "Enlarges the film. The target resolution decides how far.",
  cleanup: "Removes damage from compression before the picture is enlarged.",
  detail: "Makes the enlarged picture look crisper.",
  grain: "Adds the fine, moving texture of real film.",
  color: "Adjusts light and color to your screen and taste.",
};

/** Explains every setting to people who have never heard of it: effect, use and drawbacks. */
export const ENHANCE_HELP: Readonly<Record<EnhanceKey, string>> = {
  fit:
    "An old 4:3 film does not have the shape of a wide screen, and a cinema film is often wider than it. Here you choose between bars, cut off edges and distortion. If black bars stay visible with Fill, they are part of the file: use Zoom then.",
  aspect:
    "Only needed when faces or circles look too wide or too narrow because the file stores the wrong shape. The whole picture is brought into the chosen shape. It has no effect with Stretch. To get rid of bars around a film that looks right, use Framing instead.",
  zoom:
    "Some files contain black bars as part of the picture. Raise the zoom until they are gone. The picture grows evenly from the center, and whatever leaves the screen is cut off. A 2.39:1 film inside a 16:9 file needs about 1.35 on an equally wide screen. Subtitles that the player draws itself always stay fully visible.",
  engine:
    "This is the main switch. Most settings in the groups below only work with Custom. Picture format works with both, and Target resolution also works with RTX Super Resolution. Everything runs live on your own graphics card, the file on the server is never changed.",
  rtxSuperResolution:
    "NVIDIA's own AI upscaling. It enlarges the picture and smooths compression damage. It works with both engines: with Custom it runs first and the settings below refine its result. It has no effect when the film already has the target resolution.",
  rtxHdr:
    "Makes normal films use the brightness and colors of an HDR screen. The result is an estimate and can look stronger than the director intended. Films that are already HDR stay as they are.",
  targetResolution:
    "Automatic calculates exactly as many pixels as the film takes up on your screen. A screen cannot show more pixels than it has: a higher target is calculated larger and then reduced, which gives smoother edges but no extra detail. A lower target saves graphics power and looks softer. The picture keeps its shape and is fitted into the target, and only the part you see counts. Works with the Custom engine and with RTX Super Resolution. The website lowers it by itself if your graphics card cannot keep up.",
  upscaler:
    "A 720p film has far fewer pixels than your screen. The upscaler decides how the missing ones are calculated. It has no effect when the film is not enlarged.",
  antiRinging:
    "Upscaling and sharpening can leave thin bright or dark outlines next to hard edges, for example around subtitles in the picture. Higher values suppress them, lower values look a little crisper. It has no effect on the Bilinear upscaler itself.",
  deblock:
    "Strongly compressed films show small squares, mostly in dark or fast scenes. This smooths the borders of those squares. Around 25 suits most films, 80 is meant for very poor files. Too much makes surfaces look soft.",
  denoise:
    "Calms flickering noise while keeping edges. Useful for old or dark recordings. Too much makes skin and fabric look like plastic, so start at about 20.",
  deband:
    "Turns visible stripes in skies, fog and dark walls back into an even gradient. Usually harmless up to about 60. Very fine texture can get lost above that.",
  sharpen:
    "Raises the contrast along edges so that they look crisper. It cannot bring back detail the file does not contain. It holds back where it detects compression blocks. Around 30 is subtle, above 70 is clearly visible.",
  sharpenRadius:
    "How wide the area around an edge is that gets sharpened, in screen pixels. Small values bring out hair and fabric. Larger values help blurry films, but can look harsh.",
  clarity:
    "Works on larger shapes than Sharpen, such as faces, clouds and walls, and gives them more depth. High values can look unnatural, 10 to 25 is a good start.",
  grain:
    "Fine moving grain makes a smoothed picture look more natural and hides leftover blocks and stripes. It is a matter of taste: 15 to 20 is discreet, 35 is clearly visible.",
  grainSize:
    "Small grain looks like modern film, large grain like old, narrow film. Measured in screen pixels.",
  grainColor:
    "At 0 the grain only changes brightness, like black and white film. Higher values add colored specks, like a camera in low light.",
  grainShadows:
    "At 0 the grain is spread evenly. At 100 it is strongest in dark areas and hardly visible in bright ones.",
  brightness:
    "Makes the whole picture lighter or darker. Black turns gray if you raise it far. To make only dark scenes easier to see, use Gamma.",
  contrast:
    "Positive values make bright areas brighter and dark ones darker. Very high values lose detail at both ends.",
  saturation:
    "0 is the original, -100 is black and white. High values make skin look orange.",
  gamma:
    "1 is the original. Higher values brighten dark scenes while black and white stay in place. Good for dark films in a bright room.",
  temperature:
    "Negative values shift the picture towards blue, positive values towards orange. Useful if your screen has a tint.",
  vignette:
    "Darkens the picture towards the corners and draws the eye to the center. Purely a style effect.",
};

/** Explains every choice of the settings that have some. */
export const OPTION_HELP: { readonly [K in ChoiceKey]: Readonly<Record<EnhanceSettings[K], string>> } = {
  fit: {
    fit: "Shows the whole picture. Black bars fill the rest of the screen.",
    fill: "Fills the screen without distortion. Edges that do not fit are cut off.",
    stretch: "Fills the screen with the whole picture. Faces look too wide or too narrow.",
  },
  aspect: {
    "file": "The shape the file asks for. Right for almost every film.",
    "4:3": "Old television and early cinema.",
    "5:4": "Almost square, from old computer screens.",
    "16:9": "Television and most series today.",
    "1.85:1": "Cinema format, slightly wider than 16:9.",
    "2.39:1": "Very wide cinema format.",
  },
  engine: {
    native: "Your graphics driver shows the picture. maggi-stream only applies the picture format, and the driver can add its own upscaling, such as RTX Video. Needs the least power.",
    custom: "maggi-stream improves every frame live on your graphics card, with all the settings below. Needs more power.",
  },
  targetResolution: {
    "auto": "Exactly the size on your screen. The best choice for most people.",
    "1080p": "1920 × 1080. Needs the least power. Softer on larger screens.",
    "1440p": "2560 × 1440. Needs almost twice the graphics power of 1080p.",
    "4k": "3840 × 2160. Needs about four times the graphics power of 1080p. On a smaller screen it only smooths edges.",
  },
  upscaler: {
    bilinear: "Simple blending of neighboring pixels. Fastest and softest.",
    lanczos: "Proven all-round method. Neutral and clean.",
    fsr: "Follows edges, so lines look sharper than with Lanczos. Good for most films.",
    ai: "Analyzes the direction of every line and redraws it. Sharpest, best for anime and drawings, needs the most power. Not a neural network.",
  },
};

/** The explanation of one choice, if the setting has choices. */
export function optionHelp(key: EnhanceKey, value: string): string | null {
  const choices: Readonly<Partial<Record<EnhanceKey, Readonly<Record<string, string>>>>> = OPTION_HELP;
  return choices[key]?.[value] ?? null;
}
