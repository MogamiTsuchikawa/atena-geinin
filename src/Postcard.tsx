import { fit, printTransform, recipient, SENDER_ZIP_LEFT, splitNames, toVertical, ZIP_LEFT, zipDigits, type PersonName } from "./layout";
import type { Contact, Settings } from "./types";

// 縦書きブロックの幅はWebKitの自動計算では不足するため、列数から明示する
const mm = (n: number) => `${n}mm`;

/** 氏名の列。姓・名・敬称の位置を全員で揃える */
function Names({ names, size, length }: { names: (PersonName & { title?: string })[]; size: number; length: number }) {
  const len = (s: string) => [...s].length;
  const v = names.map((n) => ({
    family: toVertical(n.family, false), given: toVertical(n.given, false), title: toVertical(n.title ?? "", false),
  }));
  const family = Math.max(...v.map((n) => len(n.family)));
  const given = Math.max(...v.map((n) => len(n.given)));
  const title = Math.max(...v.map((n) => len(n.title)));
  const total = family + given + (title ? title + 0.6 : 0) + (family ? 0.5 : 0);
  const em = Math.min(size, length / total);
  return (
    <div className="names" style={{ fontSize: mm(em), width: `${v.length * 1.35}em` }}>
      {v.map((n, i) => (
        <div key={i} className="person">
          {family > 0 && <span style={{ height: `${family}em`, marginBottom: "0.5em" }}>{n.family}</span>}
          <span style={{ height: `${given}em` }}>{n.given}</span>
          {n.title && <span style={{ marginTop: "0.6em" }}>{n.title}</span>}
        </div>
      ))}
    </div>
  );
}

function Lines({ lines, size, length }: { lines: string[]; size: number; length: number }) {
  // 行ごとに大きさが変わると不揃いなので、最も長い行に合わせる
  const em = Math.min(...lines.map((l) => fit(l, size, length)));
  return (
    <div className="lines" style={{ fontSize: mm(em), height: mm(length), width: `${lines.length * 1.4}em` }}>
      {lines.map((l, i) => (
        <div key={i} style={{ textAlign: i === 0 ? "start" : "end" }}>{l}</div>
      ))}
    </div>
  );
}

export function Postcard({ contact, settings: s, preview = false }: { contact: Contact; settings: Settings; preview?: boolean }) {
  const r = recipient(contact);
  const v = (t: string) => toVertical(t, s.kanjiNumbers);
  const address = r.address.map(v);
  const senderAddress = [s.senderAddress1, s.senderAddress2].filter((t) => t.trim()).map(v);
  const senderNames = splitNames(s.senderName, s.senderJoint);
  const company = toVertical(r.company, false);
  const frames = preview || s.printFrames;
  const senderZip = zipDigits(s.senderZip);
  const [nameSize, addressSize, senderSize] = [s.nameScale, s.addressScale, s.senderScale].map((n) => n / 100);
  const font = {
    fontFamily: s.fontFamily ? `${JSON.stringify(s.fontFamily)}, var(--mincho)` : undefined,
    fontWeight: s.bold ? 700 : undefined,
  };
  return (
    <div className="postcard" lang="ja" style={font}>
      <div className="layer" style={{ transform: printTransform(preview ? 100 : s.printScale, s.offsetX, s.offsetY) }}>
        {ZIP_LEFT.map((x, i) => (
          <div key={i} className={`zip ${frames ? "framed" : ""}`} style={{ left: mm(x) }}>{r.zip[i]}</div>
        ))}
        {address.length > 0 && (
          <div className="address"><Lines lines={address} size={4.9 * addressSize} length={100} /></div>
        )}
        <div className="recipient">
          {company && <div className="company" style={{ fontSize: mm(fit(company, 5 * nameSize, 88)) }}>{company}{!r.names.length && `　${toVertical(r.title, false)}`}</div>}
          {r.names.length > 0 && <Names names={r.names} size={(r.names.length > 3 ? 6.5 : 8.5) * nameSize} length={88} />}
        </div>
        {s.showSender && (
          <>
            <div className="sender">
              {senderAddress.length > 0 && <Lines lines={senderAddress} size={3.2 * senderSize} length={62} />}
              {senderNames.length > 0 && <Names names={senderNames} size={4.4 * senderSize} length={45} />}
            </div>
            {s.senderTel && <div className="sender-tel">{s.senderTel}</div>}
          </>
        )}
        {/* 差出人を空欄にしても、手書き用の枠は残す */}
        {SENDER_ZIP_LEFT.map((x, i) => (
          <div key={i} className={`zip small ${frames ? "framed" : ""}`} style={{ left: mm(x + s.senderZipX), top: mm(123 + s.senderZipY) }}>{s.showSender && senderZip[i]}</div>
        ))}
      </div>
    </div>
  );
}
