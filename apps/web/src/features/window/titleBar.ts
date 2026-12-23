/** Height of the headers. This part of every page moves the window. */
const HEIGHT = 56;

const INTERACTIVE = [
  "a", "button", "input", "select", "textarea", "label", "summary", "[contenteditable]",
  "[tabindex]:not([tabindex='-1'])", "[role=menu]", "[role=listbox]", "[role=dialog]",
].join();

/** Whether a press there grips the window, as on a native title bar. */
export function isTitleBarArea({ target, clientX, clientY }: MouseEvent): boolean {
  if (clientY >= HEIGHT || !(target instanceof Element)) return false;
  const onScrollbar = target === document.documentElement && clientX >= target.clientWidth && target.clientWidth > 0;
  return !onScrollbar && !target.closest(INTERACTIVE);
}
