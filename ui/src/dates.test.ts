import { expect, test } from "vitest";

import { datePlaceholder, readDate, showDate, useLocale } from "./format";

test("dates are written and read in the regional order", () => {
  useLocale("de-AT");
  expect(datePlaceholder()).toBe("DD.MM.YYYY");
  expect(showDate("2026-12-05")).toBe("05.12.2026");
  const year = new Date().getFullYear();
  expect(["5.12.2026", "05.12.26", "5.12", "2026-12-05"].map(readDate)).toEqual([
    "2026-12-05",
    "2026-12-05",
    `${year}-12-05`,
    "2026-12-05",
  ]);
  expect(["31.02.2026", "5", "5.12.2", "soon"].map(readDate)).toEqual([null, null, null, null]);
  useLocale("en-US");
  expect(readDate("12/5/2026")).toBe("2026-12-05");
  useLocale(null);
});
