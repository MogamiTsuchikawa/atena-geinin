import type { Addressee, Contact } from "./types";

export type StoredContact = Omit<Contact, "joints"> & { joint_name: string; joint_titles: string };

export const honorific = (c: Addressee) => c.title.trim() || (c.name.trim() ? "様" : "御中");

export const splitJointField = (text: string) => text.split(/\r\n?|[\n、,，]/);

/** 旧住所録の共通敬称を読み込み時に各人へ割り当て、以後は独立して編集する。 */
export function fromStored({ joint_name, joint_titles, ...contact }: StoredContact): Contact {
  const titles = splitJointField(joint_titles);
  const joints = splitJointField(joint_name)
    .map((name, i) => ({ name: name.trim(), title: titles[i]?.trim() || honorific(contact) }))
    .filter((person) => person.name);
  return { ...contact, joints };
}

export function toStored({ joints, ...contact }: Contact): StoredContact {
  const people = joints.filter((person) => person.name.trim());
  return {
    ...contact,
    joint_name: people.map((person) => person.name.trim()).join("、"),
    joint_titles: people.map(honorific).join("、"),
  };
}
