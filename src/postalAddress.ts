import { gunzipSync } from "fflate";

let addresses: Promise<Record<string, string>> | undefined;

export function normalizePostalCode(value: string): string | undefined {
  const normalized = value.normalize("NFKC").trim();
  if (/^\d{3}-?\d{4}$/.test(normalized)) return normalized.replace("-", "");
}

export async function findPostalAddress(value: string): Promise<string | undefined> {
  const postalCode = normalizePostalCode(value);
  if (!postalCode) return;
  addresses ??= fetch(`${import.meta.env.BASE_URL}postal-addresses.dat`)
    .then(async (response) => {
      if (!response.ok) throw new Error("郵便番号データを読み込めませんでした");
      return JSON.parse(new TextDecoder().decode(gunzipSync(new Uint8Array(await response.arrayBuffer()))));
    })
    .catch((error) => {
      addresses = undefined;
      throw error;
    });
  return (await addresses)[postalCode];
}
