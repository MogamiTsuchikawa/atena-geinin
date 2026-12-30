import { gzipSync, strToU8 } from "fflate";
import { afterEach, expect, it, vi } from "vitest";
import { normalizePostalCode } from "./postalAddress";

afterEach(() => vi.unstubAllGlobals());

it("accepts a complete postal code with leading zeroes and an optional hyphen", () => {
  expect(normalizePostalCode(" ０１２－３４５６ ")).toBe("0123456");
  expect(normalizePostalCode("0123456")).toBe("0123456");
  for (const invalid of ["012-345", "012-34567", "012x3456", "0123-456"]) {
    expect(normalizePostalCode(invalid)).toBeUndefined();
  }
});

it("loads the bundled index once without passing the entered postal code to fetch", async () => {
  vi.resetModules();
  const fixture = { "0123456": "架空県見本市試験町" };
  const bytes = gzipSync(strToU8(JSON.stringify(fixture)));
  const fetchIndex = vi.fn(async () => new Response(Uint8Array.from(bytes)));
  vi.stubGlobal("fetch", fetchIndex);
  const { findPostalAddress } = await import("./postalAddress");

  expect(await findPostalAddress("012-345")).toBeUndefined();
  expect(fetchIndex).not.toHaveBeenCalled();
  expect(await findPostalAddress("０１２－３４５６")).toBe(fixture["0123456"]);
  expect(await findPostalAddress("0000000")).toBeUndefined();
  expect(fetchIndex).toHaveBeenCalledExactlyOnceWith("/postal-addresses.dat");
});
