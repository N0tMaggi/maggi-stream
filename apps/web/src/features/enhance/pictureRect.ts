export interface PictureRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Where a video sits inside its surface when black bars fill the rest. */
export function pictureRect(surfaceWidth: number, surfaceHeight: number, aspect: number): PictureRect {
  const width = Math.min(surfaceWidth, surfaceHeight * aspect);
  const height = Math.min(surfaceHeight, surfaceWidth / aspect);
  return { left: (surfaceWidth - width) / 2, top: (surfaceHeight - height) / 2, width, height };
}
