export interface Addressee {
  name: string;
  title: string;
}

export interface Contact extends Addressee {
  id: number;
  furigana: string;
  joints: Addressee[];
  home_zip: string;
  home_address1: string;
  home_address2: string;
  home_address3: string;
  home_tel: string;
  home_email: string;
  office_name: string;
  office_zip: string;
  office_address1: string;
  office_address2: string;
  office_address3: string;
  memo1: string;
  memo2: string;
  memo3: string;
  memo4: string;
  memo5: string;
  group_name: string;
  address_kind: "home" | "office";
  printed_at: string;
  extra: Record<string, string>;
}

export const emptyContact = (): Contact => ({
  id: 0, furigana: "", name: "", title: "様", joints: [],
  home_zip: "", home_address1: "", home_address2: "", home_address3: "", home_tel: "", home_email: "",
  office_name: "", office_zip: "", office_address1: "", office_address2: "", office_address3: "",
  memo1: "", memo2: "", memo3: "", memo4: "", memo5: "",
  group_name: "", address_kind: "home", printed_at: "", extra: {},
});

export interface Settings {
  senderName: string;
  senderJoint: string;
  senderZip: string;
  senderAddress1: string;
  senderAddress2: string;
  senderTel: string;
  showSender: boolean;
  kanjiNumbers: boolean;
  printFrames: boolean;
  /** 空なら標準の明朝体 */
  fontFamily: string;
  bold: boolean;
  /** 文字の大きさ[%] */
  nameScale: number;
  addressScale: number;
  senderScale: number;
  /** プリンターの縮小を打ち消す拡大率[%]。印刷とPDFだけに効く */
  printScale: number;
  offsetX: number;
  offsetY: number;
  senderZipX: number;
  senderZipY: number;
}

export const defaultSettings: Settings = {
  senderName: "", senderJoint: "", senderZip: "", senderAddress1: "", senderAddress2: "", senderTel: "",
  showSender: true, kanjiNumbers: true, printFrames: false,
  fontFamily: "", bold: false, nameScale: 100, addressScale: 100, senderScale: 100,
  printScale: 100, offsetX: 0, offsetY: 0, senderZipX: 0, senderZipY: 0,
};
