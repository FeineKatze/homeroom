// Where a cursor belongs after the text around it was changed from elsewhere.

/** `position` in `before`, as a position in `after`. */
export function moveCursor(before: string, after: string, position: number): number {
  const shortest = Math.min(before.length, after.length);
  let start = 0;
  while (start < shortest && before[start] === after[start]) start++;
  // The change is behind the cursor.
  if (position <= start) return position;
  let end = 0;
  while (end < shortest - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  // In front of it: move along. Around it: go to the end of what is new.
  if (position >= before.length - end) return position + after.length - before.length;
  return after.length - end;
}
