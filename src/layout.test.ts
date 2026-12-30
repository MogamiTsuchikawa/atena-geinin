import { expect, test } from "vitest";
import { fit, matches, problems, recipient, searchText, splitNames, toVertical, zipDigits } from "./layout";
import { emptyContact } from "./types";

test("郵便番号は全角やハイフンを含んでも7桁の数字になる", () => {
  expect(zipDigits("〒９９９-0001")).toBe("9990001");
});

test("縦書き変換は番地の横棒だけを置き換え、長音は残す", () => {
  expect(toVertical("1-20-3 タワーA", true)).toBe("一―二〇―三　タワーＡ");
  expect(toVertical("１－２", false)).toBe("１―２");
});

test("連名は姓を省いた形で主氏名に揃える", () => {
  expect(splitNames("見本　一郎", "花子、別姓 次郎")).toEqual([
    { family: "見本", given: "一郎" },
    { family: "", given: "花子" },
    { family: "別姓", given: "次郎" },
  ]);
  expect(splitNames("", "")).toEqual([]);
});

test("長い文字列は収まるサイズに縮む", () => {
  expect(fit("あ".repeat(10), 5, 100)).toBe(5);
  expect(fit("あ".repeat(40), 5, 100)).toBe(2.5);
});

test("会社宛は会社の住所を使い、個人名がなければ御中になる", () => {
  const c = { ...emptyContact(), title: "", address_kind: "office" as const, office_name: "見本商事", office_zip: "9990001", office_address1: "架空県" };
  expect(recipient(c)).toMatchObject({ zip: "9990001", address: ["架空県"], company: "見本商事", title: "御中" });
  expect(problems(c)).toEqual([]);
  expect(problems(emptyContact())).toHaveLength(3);
});

test("検索はかな種別・全半角・ハイフンを無視したAND検索", () => {
  const h = searchText({ ...emptyContact(), furigana: "みほん いちろう", home_zip: "999-0001" });
  expect(matches(h, "ミホンイチ 9990001")).toBe(true);
  expect(matches(h, "みほん じろう")).toBe(false);
  expect(matches(h, "")).toBe(true);
});
