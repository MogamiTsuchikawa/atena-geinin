import type { Contact } from "./types";
import { honorific, splitJointField, toStored } from "./contacts";

/** はがき（100×148mm）の宛先郵便番号枠の左端[mm]。右端は92mm */
export const ZIP_LEFT = [44.3, 51.3, 58.3, 65.9, 72.7, 79.5, 86.3];
/** 差出人郵便番号枠の左端[mm]（目安。設定で微調整できる） */
export const SENDER_ZIP_LEFT = [6, 10, 14, 19, 23, 27, 31];

/** 左右3mmの余白に収めるため94%に縮めるプリンター向けの補正[%] */
export const SHRINK_CORRECTION = 106.4;

/**
 * 印刷位置の補正。はがきの中央を基準に拡大する。
 * 先に移動してから拡大するので、縮小後の紙の上ではoffsetがそのまま実寸[mm]になる
 */
export function printTransform(scale: number, offsetX: number, offsetY: number): string {
  // 入力途中の極端な値で印刷が崩れないようにする
  const k = Math.min(120, Math.max(80, scale)) / 100;
  return `scale(${k}) translate(${offsetX}mm, ${offsetY}mm)`;
}

export const zipDigits = (zip: string) => zip.normalize("NFKC").replace(/\D/g, "").slice(0, 7);

const KANJI = "〇一二三四五六七八九";
const DASH = "[-‐‑‒–—―−ー]";

/** 縦書き用に整える。半角英数は全角（正立）、数字は設定により漢数字にする */
export function toVertical(text: string, kanjiNumbers: boolean): string {
  let s = text.normalize("NFKC").trim();
  // 数字に隣接する横棒だけを縦棒になる記号へ（「タワー」等の長音は残す）
  s = s.replace(new RegExp(`(?<=\\d)${DASH}|${DASH}(?=\\d)`, "g"), "―");
  if (kanjiNumbers) s = s.replace(/\d/g, (d) => KANJI[+d]);
  return s.replace(/[!-~]/g, (c) => String.fromCharCode(c.charCodeAt(0) + 0xfee0)).replace(/\s+/g, "　");
}

/** 長さlength[mm]に収まる文字サイズ[mm] */
export const fit = (text: string, base: number, length: number) =>
  Math.min(base, length / Math.max(1, [...text].length));

export interface PersonName {
  family: string;
  given: string;
}

const splitName = (full: string): PersonName => {
  const [family, ...rest] = full.normalize("NFKC").trim().split(/\s+/);
  return rest.length ? { family, given: rest.join("") } : { family: "", given: family };
};

/** 主たる氏名と連名。連名が名だけなら姓は空にし、主氏名の名の位置に揃える */
export function splitNames(name: string, joint: string): PersonName[] {
  const main = splitName(name);
  const others = splitJointField(joint).map(splitName);
  return [main, ...others].filter((n) => n.given);
}

export function recipient(c: Contact) {
  const office = c.address_kind === "office";
  const address = office
    ? [c.office_address1, c.office_address2, c.office_address3]
    : [c.home_address1, c.home_address2, c.home_address3];
  return {
    zip: zipDigits(office ? c.office_zip : c.home_zip),
    address: address.filter((s) => s.trim()),
    company: office ? c.office_name.trim() : "",
    names: [c, ...c.joints].filter((person) => person.name.trim())
      .map((person) => ({ ...splitName(person.name), title: honorific(person) })),
    title: honorific(c),
  };
}

/** 印刷前に知らせるべき不備 */
export function problems(c: Contact): string[] {
  const r = recipient(c);
  const out: string[] = [];
  if (r.zip.length !== 7) out.push("郵便番号が7桁ではありません");
  if (!r.address.length) out.push("住所がありません");
  if (!r.names.length && !r.company) out.push("氏名がありません");
  return out;
}

/** 検索用の正規化。全角半角・カタカナ/ひらがな・大文字小文字・空白・ハイフンを区別しない */
export const fold = (s: string) =>
  s.normalize("NFKC").toLowerCase()
    .replace(/[ァ-ヶ]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0x60))
    .replace(/[\s\-‐‑–—―−]/g, "");

export const searchText = (c: Contact) =>
  Object.entries(toStored(c))
    .filter(([k, v]) => typeof v === "string" && k !== "address_kind" && k !== "printed_at")
    .map(([, v]) => fold(v as string)).join("\n");

export const matches = (haystack: string, query: string) =>
  query.split(/\s+/).map(fold).filter(Boolean).every((q) => haystack.includes(q));
