/** The browser's own context menu ("Reload", "Save as") only makes sense for text. */
export function hideBrowserMenu(): void {
  window.addEventListener("contextmenu", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    if (!target?.closest("input, textarea, [contenteditable]") && !getSelection()?.toString()) event.preventDefault();
  });
}
