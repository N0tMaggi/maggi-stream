/** Shared by context menus and dropdown menus, which Radix keeps as separate components. */
export const menuContentClass =
  "z-50 max-h-(--radix-popper-available-height) min-w-52 overflow-y-auto rounded-lg border border-border bg-surface p-1 text-sm select-none";

export const menuItemClass =
  "relative flex min-h-8 cursor-default items-center gap-3 rounded-md py-1 pr-3 pl-8 outline-none data-[disabled]:text-muted data-[disabled]:opacity-60 data-[highlighted]:bg-raised data-[state=open]:bg-raised [&_svg]:size-4";

export const menuIndicatorClass = "absolute left-2 grid size-4 place-items-center text-accent";

export const menuLabelClass = "px-2 pt-2 pb-1 text-xs font-medium text-muted";

export const menuSeparatorClass = "-mx-1 my-1 h-px bg-line";
