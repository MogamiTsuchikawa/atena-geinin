import { expect, test } from "vitest";
import { fromStored, toStored } from "./contacts";
import { matches, recipient, searchText } from "./layout";
import { emptyContact } from "./types";

test("以前の住所録では共通の敬称を引き継ぎ、その後は個別に変更できる", () => {
  const c = fromStored({
    ...toStored(emptyContact()), name: "見本 太郎", title: "先生", joint_name: "花子、別姓 次郎",
  });
  expect(recipient(c).names.map((p) => p.title)).toEqual(["先生", "先生", "先生"]);
  c.title = "様";
  c.joints[1].title = "さん";
  expect(recipient(fromStored(toStored(c))).names).toEqual([
    { family: "見本", given: "太郎", title: "様" },
    { family: "", given: "花子", title: "先生" },
    { family: "別姓", given: "次郎", title: "さん" },
  ]);
  expect(matches(searchText(c), "花子 次郎")).toBe(true);
});

test("空行を詰めても連名の敬称がずれず、空の敬称は様になる", () => {
  const c = {
    ...emptyContact(), name: "太郎", title: "先生",
    joints: [{ name: " ", title: "殿" }, { name: "花子", title: "" }, { name: "次郎", title: "先生" }],
  };
  expect(toStored(c)).toMatchObject({ joint_name: "花子、次郎", joint_titles: "様、先生" });
  expect(recipient(c).names.map((p) => p.title)).toEqual(["先生", "様", "先生"]);
  expect(recipient(fromStored(toStored(c)))).toEqual(recipient(c));
});

test("CSVの空欄や異なる区切り文字でも同じ位置の敬称を使う", () => {
  const c = fromStored({
    ...toStored(emptyContact()), name: "太郎", title: "殿",
    joint_name: "花子,，次郎\r\n三郎", joint_titles: "先生、様、、さん",
  });
  expect(c.joints).toEqual([
    { name: "花子", title: "先生" },
    { name: "次郎", title: "殿" },
    { name: "三郎", title: "さん" },
  ]);
});
