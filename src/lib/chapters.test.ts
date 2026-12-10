import { expect, test } from "bun:test";
import { chapterAt } from "./chapters";

test("finds the chapter a time falls in", () => {
  const chapters = [
    { title: "A", time: 5 },
    { title: "B", time: 30 },
  ];
  expect(chapterAt(chapters, 0)).toBe(-1);
  expect(chapterAt(chapters, 5)).toBe(0);
  expect(chapterAt(chapters, 99)).toBe(1);
  expect(chapterAt([], 1)).toBe(-1);
});
