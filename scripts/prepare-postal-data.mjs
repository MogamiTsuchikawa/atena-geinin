import { existsSync } from "node:fs";
import { mkdir, rename, rm, writeFile } from "node:fs/promises";
import { gzipSync } from "node:zlib";
import { parse } from "csv-parse/sync";
import { unzipSync } from "fflate";

const source = "https://www.post.japanpost.jp/service/search/zipcode/download/utf/zip/utf_ken_all.zip";
const publicDir = new URL("../public/", import.meta.url);
const destination = new URL("postal-addresses.dat", publicDir);

if (process.argv.includes("--refresh") || !existsSync(destination)) {
  const response = await fetch(source, { signal: AbortSignal.timeout(45_000) });
  if (!response.ok) throw new Error(`日本郵便のデータを取得できませんでした (${response.status})`);
  const archive = unzipSync(new Uint8Array(await response.arrayBuffer()));
  const csv = Object.entries(archive).find(([name]) => /(?:^|\/)utf_ken_all\.csv$/i.test(name))?.[1];
  if (!csv) throw new Error("ZIPにutf_ken_all.csvがありません");

  const addresses = new Map();
  for (const row of parse(new TextDecoder("utf-8", { fatal: true }).decode(csv))) {
    const [, , postalCode, , , , prefecture, city, town, , , , multipleTowns] = row;
    if (!/^\d{7}$/.test(postalCode) || !prefecture || !city || town === undefined) {
      throw new Error("郵便番号データの形式が変わりました");
    }
    // 町域の注記を除く。市区町村共通の番号には町域を付けない。
    const area = town === "以下に掲載がない場合" || town === `${city}一円`
      ? ""
      : town.split("（", 1)[0];
    const address = prefecture + city + area;
    const previous = addresses.get(postalCode);
    // 複数の町域が同じ番号を使う場合は、誤った住所を補完しない。
    addresses.set(postalCode, multipleTowns === "1" || (previous !== undefined && previous !== address)
      ? null
      : address);
  }

  const unique = [...addresses].filter(([, address]) => address !== null);
  if (!unique.length) throw new Error("補完できる郵便番号がありません");
  const data = gzipSync(JSON.stringify(Object.fromEntries(unique)));
  await mkdir(publicDir, { recursive: true });
  const temporary = new URL(`../.postal-addresses-${crypto.randomUUID()}.tmp`, import.meta.url);
  try {
    await writeFile(temporary, data);
    await rename(temporary, destination);
  } finally {
    await rm(temporary, { force: true });
  }
  console.log(`郵便番号の住所補完データを生成しました（${unique.length}件）`);
}
