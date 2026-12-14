// Where a small window under a field fits.

/** Whether one `rems` wide has to line up with the field's right side, because
    from its left side it would leave the pane. */
export function lineUpRight(field: HTMLElement, rems: number): boolean {
  const at = field.getBoundingClientRect();
  const pane = field.closest('[role="tabpanel"]')?.getBoundingClientRect();
  const width = rems * parseFloat(getComputedStyle(document.documentElement).fontSize || "16");
  return !!pane && at.left + width > pane.right && at.right - width >= pane.left;
}
