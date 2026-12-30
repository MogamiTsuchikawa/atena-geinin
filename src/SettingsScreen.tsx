import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, type ReactNode } from "react";
import { SHRINK_CORRECTION } from "./layout";
import type { Settings } from "./types";

type KeysOf<T> = { [K in keyof Settings]: Settings[K] extends T ? K : never }[keyof Settings];
interface Font { family: string; label: string }

export function SettingsScreen({ settings, onChange, onSenderZipChange }: {
  settings: Settings;
  onChange: (s: Settings) => void;
  onSenderZipChange: (zip: string) => void;
}) {
  const [fonts, setFonts] = useState<Font[]>([]);
  const [fontError, setFontError] = useState(false);
  useEffect(() => {
    invoke<Font[]>("list_fonts").then(setFonts, () => setFontError(true));
  }, []);

  const set = (patch: Partial<Settings>) => onChange({ ...settings, ...patch });
  const text = (key: KeysOf<string>, label: string) => (
    <label><span>{label}</span><input value={settings[key]} onChange={(e) => set({ [key]: e.target.value })} /></label>
  );
  const number = (key: KeysOf<number>, label: string) => (
    <label><span>{label}</span><input type="number" step={0.5} value={settings[key]} onChange={(e) => set({ [key]: Number.isFinite(e.target.valueAsNumber) ? e.target.valueAsNumber : 0 })} /></label>
  );
  const scale = (key: KeysOf<number>, label: string) => (
    <label><span>{label}</span>
      <select value={settings[key]} onChange={(e) => set({ [key]: Number(e.target.value) })}>
        {[70, 80, 90, 100, 110, 120, 130].map((n) => <option key={n} value={n}>{n}%{n === 100 ? "（標準）" : ""}</option>)}
      </select>
    </label>
  );
  const check = (checked: boolean, label: string, onToggle: (on: boolean) => void) => (
    <label className="check"><input type="checkbox" checked={checked} onChange={(e) => onToggle(e.target.checked)} />{label}</label>
  );
  const section = (title: string, children: ReactNode) => <fieldset><legend>{title}</legend>{children}</fieldset>;
  const missing = settings.fontFamily && !fonts.some((f) => f.family === settings.fontFamily);

  return (
    <div className="settings">
      {section("差出人", <>
        {check(!settings.showSender, "差出人を空欄にする", (on) => set({ showSender: !on }))}
        {text("senderName", "氏名")}{text("senderJoint", "連名（、区切り）")}
        <label><span>郵便番号</span><input inputMode="numeric" value={settings.senderZip} onChange={(e) => onSenderZipChange(e.target.value)} /></label>
        {text("senderAddress1", "住所1")}{text("senderAddress2", "住所2")}{text("senderTel", "電話番号")}
      </>)}
      {section("文字", <>
        <label><span>フォント</span>
          <select value={settings.fontFamily} onChange={(e) => set({ fontFamily: e.target.value })}>
            <option value="">標準（明朝体）</option>
            {missing && <option value={settings.fontFamily}>{settings.fontFamily}</option>}
            {fonts.map((f) => <option key={f.family} value={f.family}>{f.label}</option>)}
          </select>
        </label>
        {fontError && <p className="warning">フォントの一覧を読み込めませんでした</p>}
        {scale("nameScale", "宛名の大きさ")}{scale("addressScale", "宛先住所の大きさ")}{scale("senderScale", "差出人の大きさ")}
        {check(settings.bold, "太字にする", (bold) => set({ bold }))}
        {check(settings.kanjiNumbers, "住所の数字を漢数字にする", (kanjiNumbers) => set({ kanjiNumbers }))}
      </>)}
      {section("印刷", <>
        {check(settings.printFrames, "郵便番号枠も印刷する（枠のない用紙向け）", (printFrames) => set({ printFrames }))}
        <label><span>印刷の拡大補正 (%)</span><input type="number" step={0.1} min={80} max={120} value={settings.printScale} onChange={(e) => set({ printScale: Number.isFinite(e.target.valueAsNumber) ? e.target.valueAsNumber : 100 })} /></label>
        {check(settings.printScale === SHRINK_CORRECTION, `縮んで印刷されるのを補正する（${SHRINK_CORRECTION}%）`, (on) => set({ printScale: on ? SHRINK_CORRECTION : 100 }))}
        <p className="hint">郵便番号が枠より内側に寄り、下にずれるときに使います。印刷とPDFだけに効き、プレビューは変わりません。印刷ダイアログの倍率は補正前と同じにしてください。</p>
        {number("offsetX", "全体を右へ (mm)")}{number("offsetY", "全体を下へ (mm)")}
        {number("senderZipX", "差出人〒を右へ (mm)")}{number("senderZipY", "差出人〒を下へ (mm)")}
      </>)}
      <p className="hint">設定は自動で保存され、すべての宛先に適用されます。</p>
    </div>
  );
}
