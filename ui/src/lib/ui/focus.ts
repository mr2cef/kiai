/**
 * Where Tab goes at the edge of a dialog with `count` controls, the focus
 * being on number `at` (-1: on none of them). `null`: the browser moves it.
 * -1: there is no control, the dialog itself keeps the focus.
 */
export function nextFocus(
  count: number,
  at: number,
  back: boolean,
): number | null {
  if (count === 0) return -1;
  if (back) return at <= 0 ? count - 1 : null;
  return at === -1 || at === count - 1 ? 0 : null;
}
