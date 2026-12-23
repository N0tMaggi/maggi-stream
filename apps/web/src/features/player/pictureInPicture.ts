/** `PlayerBackend` has no picture in picture, so this works with the video element inside `host`. */
function findVideo(host: HTMLElement | null): HTMLVideoElement | null {
  return host?.querySelector("video") ?? null;
}

export function pictureInPictureAvailable(host: HTMLElement | null): boolean {
  return document.pictureInPictureEnabled === true && findVideo(host) !== null;
}

/** Rejects when the browser refuses, for example before the video has loaded. */
export async function togglePictureInPicture(host: HTMLElement | null): Promise<void> {
  if (document.pictureInPictureElement) await document.exitPictureInPicture();
  else await findVideo(host)?.requestPictureInPicture();
}
