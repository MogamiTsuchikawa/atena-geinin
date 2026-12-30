import { useRef } from "react";
import { splitJointField } from "./contacts";
import type { Addressee, Contact } from "./types";

function TitleInput({ label, person, onChange }: {
  label: string;
  person: Addressee;
  onChange: (title: string) => void;
}) {
  return (
    <input aria-label={label} list="titles" placeholder={person.name.trim() ? "様" : ""}
      value={person.title} onFocus={(e) => e.target.select()}
      onChange={(e) => onChange(e.target.value)} />
  );
}

export function RecipientFields({ contact, onChange }: { contact: Contact; onChange: (c: Contact) => void }) {
  const focusIndex = useRef<number | null>(null);
  const replace = (index: number, ...people: Addressee[]) => {
    const joints = [...contact.joints];
    joints.splice(index, 1, ...people);
    if (joints.length > contact.joints.length) focusIndex.current = index + people.length - 1;
    onChange({ ...contact, joints });
  };
  return (
    <>
      <datalist id="titles">
        {["様", "先生", "さん", "殿", "御中"].map((title) => <option key={title} value={title} />)}
      </datalist>
      <div className="recipient-row">
        <span>氏名</span>
        <input aria-label="氏名" value={contact.name} onChange={(e) => onChange({ ...contact, name: e.target.value })} />
        <span>敬称</span>
        <TitleInput label="敬称" person={contact} onChange={(title) => onChange({ ...contact, title })} />
      </div>
      {contact.joints.map((person, i) => {
        const label = `連名${i + 1}`;
        return (
          <div key={i} className="recipient-row">
            <span>{label}</span>
            <input aria-label={label} value={person.name} ref={(input) => {
              if (input && focusIndex.current === i) {
                focusIndex.current = null;
                input.focus();
              }
            }} onChange={(e) => {
              const names = splitJointField(e.target.value);
              replace(i, ...names.map((name, j) => ({ name, title: j === 0 ? person.title : "様" })));
            }} />
            <span>敬称</span>
            <TitleInput label={`${label}の敬称`} person={person}
              onChange={(title) => replace(i, { ...person, title: splitJointField(title).join("") })} />
            <button type="button" aria-label={`${label}を削除`} onClick={() => replace(i)}>×</button>
          </div>
        );
      })}
      <button type="button" className="add-joint"
        onClick={() => replace(contact.joints.length, { name: "", title: "様" })}>＋ 連名を追加</button>
    </>
  );
}
