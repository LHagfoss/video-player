import { expect, test } from "bun:test";
import { formatTime } from "./time";

test.each([
  [0, "0:00"],
  [9.9, "0:09"],
  [65, "1:05"],
  [3600, "1:00:00"],
  [7384, "2:03:04"],
  [-1, "0:00"],
  [Number.NaN, "0:00"],
])("formatTime(%p) = %p", (input, expected) => {
  expect(formatTime(input)).toBe(expected);
});
