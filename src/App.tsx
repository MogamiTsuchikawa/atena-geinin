import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { ContextMenu } from "./ContextMenu";
import { fromStored, toStored, type StoredContact } from "./contacts";
import { RecipientFields } from "./RecipientFields";
import { Postcard } from "./Postcard";
import { SettingsScreen } from "./SettingsScreen";
import { matches, problems, searchText } from "./layout";
import { findPostalAddress } from "./postalAddress";
import { defaultSettings, emptyContact, type Contact, type Settings } from "./types";

type TextKey = Exclude<keyof Contact, "id" | "extra" | "joints" | "address_kind" | "printed_at">;

const HOME: [TextKey, string][] = [["home_zip", "郵便番号"], ["home_address1", "住所1"], ["home_address2", "住所2"], ["home_address3", "住所3"], ["home_tel", "電話番号"], ["home_email", "メール"]];
const OFFICE: [TextKey, string][] = [["office_name", "会社名"], ["office_zip", "郵便番号"], ["office_address1", "住所1"], ["office_address2", "住所2"], ["office_address3", "住所3"]];
const MEMO: [TextKey, string][] = [["memo1", "メモ1"], ["memo2", "メモ2"], ["memo3", "メモ3"], ["memo4", "メモ4"], ["memo5", "メモ5"]];

/** 住所録が空でも設定の効果を見られるようにする見本 */
const sample: Contact = {
  ...emptyContact(), name: "見本 太郎", joints: [{ name: "花子", title: "様" }], home_zip: "9990001",
  home_address1: "架空県見本市中央区一番町", home_address2: "1-23-405",
};

interface Dialog {
  message: string;
  ok: string;
  resolve: (yes: boolean) => void;
}

interface ContactMenu {
  contact: Contact;
  trigger: HTMLButtonElement;
  x: number;
  y: number;
}

export default function App() {
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [settings, setSettings] = useState<Settings>(defaultSettings);
  const [draft, setDraft] = useState<Contact | null>(null);
  const [checked, setChecked] = useState<Set<number>>(new Set());
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState("");
  const [unprinted, setUnprinted] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [notice, setNotice] = useState<{ text: string; error?: boolean } | null>(null);
  const [sent, setSent] = useState<number[]>([]);
  const [printing, setPrinting] = useState<Contact[]>([]);
  const [busy, setBusy] = useState(false);
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [contactMenu, setContactMenu] = useState<ContactMenu | null>(null);
  const settingsLoaded = useRef(false);

  const reload = useCallback(async () => {
    const list = (await invoke<StoredContact[]>("list_contacts")).map(fromStored);
    setContacts(list);
    return list;
  }, []);

  /** 失敗を必ず画面に出し、処理中の二重操作を防ぐ */
  const run = async (task: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setNotice(null);
    try {
      await task();
    } catch (e) {
      setNotice({ text: String(e), error: true });
    } finally {
      setBusy(false);
    }
  };

  const ask = (message: string, ok: string) =>
    new Promise<boolean>((resolve) => setDialog({ message, ok, resolve }));
  const answer = (yes: boolean) => {
    dialog?.resolve(yes);
    setDialog(null);
  };

  useEffect(() => {
    (async () => {
      try {
        await reload();
        const json = await invoke<string | null>("load_settings");
        if (json) setSettings({ ...defaultSettings, ...JSON.parse(json) });
        settingsLoaded.current = true;
      } catch (e) {
        setNotice({ text: String(e), error: true });
      }
    })();
  }, [reload]);

  useEffect(() => {
    if (!settingsLoaded.current) return;
    const t = setTimeout(() => {
      invoke("save_settings", { json: JSON.stringify(settings) }).catch((e) => setNotice({ text: String(e), error: true }));
    }, 300);
    return () => clearTimeout(t);
  }, [settings]);

  const index = useMemo(() => contacts.map((c) => ({ c, text: searchText(c) })), [contacts]);
  const groups = useMemo(() => [...new Set(contacts.map((c) => c.group_name).filter(Boolean))].sort(), [contacts]);
  const visible = useMemo(
    () => index.filter(({ c, text }) => (!group || c.group_name === group) && (!unprinted || !c.printed_at) && matches(text, query)).map(({ c }) => c),
    [index, query, group, unprinted],
  );
  const targets = contacts.filter((c) => checked.has(c.id));
  const hiddenTargets = targets.length - visible.filter((c) => checked.has(c.id)).length;
  const allChecked = visible.length > 0 && visible.every((c) => checked.has(c.id));

  const original = draft && (draft.id ? contacts.find((c) => c.id === draft.id) : emptyContact());
  const dirty = !!draft && JSON.stringify(draft) !== JSON.stringify(original);
  const leaveDraft = async () => !dirty || (await ask("編集中の内容は保存されていません。破棄しますか？", "破棄する"));

  const select = async (c: Contact) => {
    if (draft && draft.id === c.id) return;
    if (await leaveDraft()) setDraft(c);
  };
  const openContactMenu = (contact: Contact, row: HTMLLIElement, point?: { x: number; y: number }) => {
    const trigger = row.querySelector("button");
    if (!trigger || busy) return;
    const rect = trigger.getBoundingClientRect();
    setContactMenu({ contact, trigger, ...(point ?? { x: rect.left, y: rect.bottom }) });
  };
  const closeContactMenu = useCallback((restoreFocus = false) => {
    if (restoreFocus) contactMenu?.trigger.focus({ preventScroll: true });
    setContactMenu(null);
  }, [contactMenu]);
  const toggle = (ids: number[], on: boolean) =>
    setChecked((prev) => {
      const next = new Set(prev);
      for (const id of ids) on ? next.add(id) : next.delete(id);
      return next;
    });

  const saveDraft = () =>
    run(async () => {
      if (!draft) return;
      if (!draft.name.trim() && !draft.office_name.trim()) throw "氏名または会社名を入力してください";
      const id = await invoke<number>("save_contact", { contact: toStored(draft) });
      const list = await reload();
      setDraft(list.find((c) => c.id === id) ?? null);
      setNotice({ text: "保存しました" });
    });

  const remove = async (contact: Contact) => {
    if (busy || !(await ask(`「${contact.name || contact.office_name}」を削除しますか？ 元に戻せません。`, "削除する"))) return;
    await run(async () => {
      await invoke("delete_contacts", { ids: [contact.id] });
      toggle([contact.id], false);
      setDraft((current) => current?.id === contact.id ? null : current);
      await reload();
      setNotice({ text: "削除しました" });
    });
  };

  const importFile = async () => {
    if (!(await leaveDraft())) return;
    await run(async () => {
      // .a@@ は拡張子フィルターで選べない環境があるため、フィルターは付けず中身で判定する
      const path = await open({ multiple: false, title: "取り込むファイル（CSV / .ata / .a@@）" });
      if (!path) return;
      const r = await invoke<{ source: string; added: number; skipped: number }>("import_file", { path });
      setDraft(null);
      await reload();
      setNotice({ text: `${r.source || "宛名職人"}から${r.added}件を取り込みました${r.skipped ? `（同じ内容の${r.skipped}件は省略）` : ""}` });
    });
  };

  const exportCsv = () =>
    run(async () => {
      const path = await save({ defaultPath: "住所録.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (!path) return;
      setNotice({ text: `${await invoke<number>("export_csv", { path })}件を書き出しました` });
    });

  const print = async (pdf: boolean) => {
    if (dirty && !(await ask("編集中の内容は印刷に反映されません。続けますか？", "続ける"))) return;
    const bad = targets.filter((c) => problems(c).length);
    if (bad.length) {
      const names = bad.slice(0, 5).map((c) => `・${c.name || c.office_name || "（無名）"}: ${problems(c).join("、")}`);
      if (!(await ask(`宛名に不備のある人が${bad.length}件あります。\n${names.join("\n")}${bad.length > 5 ? "\n…" : ""}`, "このまま続ける"))) return;
    }
    await run(async () => {
      const pdfPath = pdf ? await save({ defaultPath: "宛名.pdf", filters: [{ name: "PDF", extensions: ["pdf"] }] }) : null;
      if (pdf && !pdfPath) return;
      flushSync(() => setPrinting(targets));
      await document.fonts.ready;
      await new Promise((r) => setTimeout(r, 100));
      if (!(await invoke<boolean>("print_postcards", { pdfPath }))) {
        setNotice({ text: "印刷をキャンセルしました" });
        return;
      }
      setSent(targets.map((c) => c.id));
    });
  };

  const mark = (ids: number[], printed: boolean) =>
    run(async () => {
      await invoke("mark_printed", { ids, printed });
      const list = await reload();
      // 編集中の内容は残し、印刷日時だけ更新する
      setDraft((d) => d && { ...d, printed_at: list.find((c) => c.id === d.id)?.printed_at ?? d.printed_at });
      setSent([]);
      setNotice({ text: `${ids.length}件を${printed ? "印刷済み" : "未印刷"}にしました` });
    });

  const postalLookupError = () => setNotice({ text: "郵便番号データを読み込めませんでした", error: true });

  const changeContactZip = (contact: Contact, kind: Contact["address_kind"], zip: string) => {
    const zipKey = `${kind}_zip` as const;
    const addressKey = `${kind}_address1` as const;
    const addressIsEmpty = (c: Contact) =>
      [c[addressKey], c[`${kind}_address2`], c[`${kind}_address3`]].every((line) => !line.trim());
    setDraft({ ...contact, [zipKey]: zip });
    if (!addressIsEmpty(contact)) return;
    void findPostalAddress(zip).then((address) => {
      if (!address) return;
      setDraft((current) => current?.id === contact.id && current[zipKey] === zip && addressIsEmpty(current)
        ? { ...current, [addressKey]: address }
        : current);
    }, postalLookupError);
  };

  const changeSenderZip = (zip: string) => {
    const addressIsEmpty = (s: Settings) => !s.senderAddress1.trim() && !s.senderAddress2.trim();
    setSettings((current) => ({ ...current, senderZip: zip }));
    if (!addressIsEmpty(settings)) return;
    void findPostalAddress(zip).then((address) => {
      if (!address) return;
      setSettings((current) => current.senderZip === zip && addressIsEmpty(current)
        ? { ...current, senderAddress1: address }
        : current);
    }, postalLookupError);
  };

  const field = ([key, label]: [TextKey, string]) => (
    <label key={key}>
      <span>{label}</span>
      {key.startsWith("memo")
        ? <textarea rows={1} value={draft![key]} onChange={(e) => setDraft({ ...draft!, [key]: e.target.value })} />
        : key === "home_zip" || key === "office_zip"
        ? <input inputMode="numeric" value={draft![key]} onChange={(e) => changeContactZip(draft!, key === "home_zip" ? "home" : "office", e.target.value)} />
        : <input value={draft![key]} onChange={(e) => setDraft({ ...draft!, [key]: e.target.value })} />}
    </label>
  );
  const section = (title: string, children: ReactNode) => <fieldset><legend>{title}</legend>{children}</fieldset>;

  const previewed = draft ?? targets[0] ?? visible[0] ?? (showSettings ? sample : undefined);
  const warnings = previewed && previewed !== sample ? problems(previewed) : [];

  return (
    <>
      <div className="app">
        <header>
          {showSettings ? <>
            <button autoFocus onClick={() => setShowSettings(false)}>← 住所録に戻る</button>
            <h1>設定</h1>
          </> : <>
          <h1>宛名芸人</h1>
          <button onClick={async () => { if (await leaveDraft()) setDraft(emptyContact()); }}>新規追加</button>
          <button onClick={importFile} disabled={busy}>取り込み</button>
          <button onClick={exportCsv} disabled={busy || !contacts.length}>CSV書き出し</button>
          <span className="spacer" />
          <span className="count">印刷対象 {targets.length}件{hiddenTargets > 0 && `（うち非表示 ${hiddenTargets}件）`}</span>
          <button disabled={busy || !targets.some((c) => c.printed_at)} onClick={() => mark(targets.map((c) => c.id), false)}>未印刷に戻す</button>
          <button disabled={busy || !targets.length} onClick={() => print(true)}>PDF保存</button>
          <button className="primary" disabled={busy || !targets.length} onClick={() => print(false)}>印刷</button>
          <button onClick={() => setShowSettings(true)}>設定</button>
          </>}
        </header>

        {notice && <div role="status" className={`notice ${notice.error ? "error" : ""}`}>{notice.text}<button onClick={() => setNotice(null)}>閉じる</button></div>}
        {sent.length > 0 && (
          <div role="status" className="notice">
            印刷対象{sent.length}件の出力を受け付けました。実際に印刷できた場合だけ「印刷済みにする」を押してください。
            <button className="primary" onClick={() => mark(sent, true)}>印刷済みにする</button>
            <button onClick={() => setSent([])}>しない</button>
          </div>
        )}

        <main className={showSettings ? "settings-view" : ""}>
          {showSettings ? <section><SettingsScreen settings={settings} onChange={setSettings} onSenderZipChange={changeSenderZip} /></section> : <>
          <section className="list">
            <div className="filters">
              <input type="search" aria-label="検索" placeholder="氏名・住所・電話・メモで検索" value={query} onChange={(e) => setQuery(e.target.value)} />
              <select aria-label="グループ" value={group} onChange={(e) => setGroup(e.target.value)}>
                <option value="">すべてのグループ</option>
                {groups.map((g) => <option key={g}>{g}</option>)}
              </select>
              <label className="check"><input type="checkbox" checked={unprinted} onChange={(e) => setUnprinted(e.target.checked)} />未印刷のみ</label>
            </div>
            <label className="check all">
              <input type="checkbox" checked={allChecked} disabled={!visible.length} onChange={(e) => toggle(visible.map((c) => c.id), e.target.checked)} />
              表示中の{visible.length}件をすべて選択（全{contacts.length}件）
            </label>
            <ul>
              {visible.map((c) => (
                <li key={c.id} className={draft?.id === c.id ? "selected" : ""}
                  onContextMenu={(event) => {
                    event.preventDefault();
                    const point = event.clientX || event.clientY ? { x: event.clientX, y: event.clientY } : undefined;
                    openContactMenu(c, event.currentTarget, point);
                  }}
                  onKeyDown={(event) => {
                    if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;
                    event.preventDefault();
                    openContactMenu(c, event.currentTarget);
                  }}>
                  <input type="checkbox" aria-label={`${c.name || c.office_name}を印刷対象にする`} checked={checked.has(c.id)} onChange={(e) => toggle([c.id], e.target.checked)} />
                  <button onClick={() => void select(c)}>
                    <strong>{c.name || c.office_name || "（無名）"}</strong>
                    {c.printed_at && <em title={c.printed_at}>印刷済み</em>}
                    <small>{(c.address_kind === "office" ? [c.office_address1, c.office_address2] : [c.home_address1, c.home_address2]).join(" ")}</small>
                  </button>
                </li>
              ))}
              {!visible.length && <li className="empty">{contacts.length ? "条件に合う人がいません" : "住所録は空です。「新規追加」か「取り込み」から始めてください"}</li>}
            </ul>
          </section>

          <section className="editor">
            {draft ? (
              <form onSubmit={(e) => { e.preventDefault(); void saveDraft(); }}>
                <div className="actions">
                  <button className="primary" disabled={busy || !dirty}>保存</button>
                  <button type="button" disabled={!dirty} onClick={() => setDraft(original ?? null)}>元に戻す</button>
                  <span className="spacer" />
                  {draft.id > 0 && <button type="button" className="danger" disabled={busy} onClick={() => void remove(draft)}>削除</button>}
                </div>
                {section("基本", <>
                  <RecipientFields contact={draft} onChange={setDraft} />
                  {field(["furigana", "ふりがな"])}
                  {field(["group_name", "グループ"])}
                  <div className="row"><span>宛先</span>
                    {(["home", "office"] as const).map((k) => (
                      <label key={k} className="check"><input type="radio" name="kind" checked={draft.address_kind === k} onChange={() => setDraft({ ...draft, address_kind: k })} />{k === "home" ? "自宅" : "会社"}</label>
                    ))}
                  </div>
                </>)}
                {section("自宅", HOME.map(field))}
                {section("会社", OFFICE.map(field))}
                {section("メモ", MEMO.map(field))}
                {Object.keys(draft.extra).length > 0 && (
                  <details>
                    <summary>取り込み元のその他の項目（{Object.keys(draft.extra).length}）</summary>
                    <dl>{Object.entries(draft.extra).map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
                  </details>
                )}
              </form>
            ) : <p className="empty">左の一覧から選ぶと編集できます</p>}
          </section>

          </>}
          <section className="preview">
            {previewed ? <Postcard contact={previewed} settings={settings} preview /> : <p className="empty">プレビュー</p>}
            {warnings.length > 0 && <p className="warning">{warnings.join("／")}</p>}
            <p className="hint">赤い枠は位置の目安です{settings.printFrames ? "（印刷されます）" : "（印刷されません）"}</p>
          </section>
        </main>

        {contactMenu && <ContextMenu x={contactMenu.x} y={contactMenu.y} onClose={closeContactMenu}
          label={`${contactMenu.contact.name || contactMenu.contact.office_name}の操作`}
          actions={[
            { label: "編集", run: () => void select(contactMenu.contact) },
            {
              label: checked.has(contactMenu.contact.id) ? "印刷対象から外す" : "印刷対象にする",
              run: () => toggle([contactMenu.contact.id], !checked.has(contactMenu.contact.id)),
            },
            { label: "削除", run: () => void remove(contactMenu.contact), danger: true },
          ]} />}

        {dialog && (
          <div className="backdrop" onKeyDown={(e) => e.key === "Escape" && answer(false)}>
            <div role="alertdialog" aria-modal="true" aria-label="確認">
              <p>{dialog.message}</p>
              <button autoFocus onClick={() => answer(false)}>キャンセル</button>
              <button className="danger" onClick={() => answer(true)}>{dialog.ok}</button>
            </div>
          </div>
        )}
      </div>

      <div className="print-root">
        {printing.map((c) => <Postcard key={c.id} contact={c} settings={settings} />)}
      </div>
    </>
  );
}
