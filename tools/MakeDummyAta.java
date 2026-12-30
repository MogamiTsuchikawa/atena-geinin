// ダミーの宛名職人ファイルを作る検証用ツール（アプリ本体では使わない）。
// アプリのJetリーダーとは独立した実装であるJackcessで生成し、jackcess-encryptでも開けることを確認する。
//   java -cp "<jackcess, jackcess-encrypt, commons-lang3, commons-logging, bcprovのjar>" tools/MakeDummyAta.java 出力先.ata
import com.healthmarketscience.jackcess.*;
import com.healthmarketscience.jackcess.crypt.CryptCodecProvider;
import java.io.File;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import javax.crypto.Cipher;
import javax.crypto.spec.SecretKeySpec;

public class MakeDummyAta {
    static byte[] rc4(byte[] key, byte[] d, int off, int len) throws Exception {
        // JavaのRC4は40bit未満の鍵を拒否する。鍵スケジュールは鍵を繰り返し使うので、2回連結しても結果は同じ
        byte[] twice = Arrays.copyOf(key, key.length * 2);
        System.arraycopy(key, 0, twice, key.length, key.length);
        Cipher c = Cipher.getInstance("RC4");
        c.init(Cipher.ENCRYPT_MODE, new SecretKeySpec(twice, "RC4"));
        return c.doFinal(d, off, len);
    }

    public static void main(String[] a) throws Exception {
        File out = new File(a[0]);
        if (out.exists()) throw new IllegalStateException("既に存在します: " + out);
        String[] text = ("Furigana Name Title JointName HomeZIP HomeAddress1 HomeAddress2 HomeAddress3 HomeTEL HomeEMail "
            + "OfficeName OfficeZIP OfficeAddress1 OfficeAddress2 OfficeAddress3 Memo2 Memo3 Memo4 Memo5 GroupName "
            + "T1 T2 T3 T4 T5 T6 R1 R2 R3 R4 R5 R6").split(" ");
        try (Database db = DatabaseBuilder.create(Database.FileFormat.V2000, out)) {
            Table ver = new TableBuilder("AdrsVer").addColumn(new ColumnBuilder("AppName", DataType.TEXT)).toTable(db);
            ver.addRow("宛名職人2019");
            TableBuilder tb = new TableBuilder("AdrsItem").addColumn(new ColumnBuilder("ID", DataType.LONG));
            for (String n : text) tb.addColumn(new ColumnBuilder(n, DataType.TEXT).setCompressedUnicode(true));
            tb.addColumn(new ColumnBuilder("Memo1", DataType.MEMO));
            tb.addColumn(new ColumnBuilder("Birthday", DataType.SHORT_DATE_TIME));
            tb.addColumn(new ColumnBuilder("Flag", DataType.BOOLEAN));
            for (int i = text.length + 4; i < 135; i++) tb.addColumn(new ColumnBuilder("Dummy" + i, DataType.TEXT));
            Table t = tb.toTable(db);
            for (int i = 1; i <= 60; i++) {
                Map<String, Object> r = new HashMap<>();
                r.put("ID", i);
                r.put("Furigana", String.format("みほん %03d", i));
                r.put("Name", "見本 一郎" + i); // 「一」(U+4E00)は下位バイトが0x00になる要注意文字
                r.put("Title", "様");
                r.put("HomeZIP", String.format("999%04d", i));
                r.put("HomeAddress1", "架空県見本市一丁目");
                r.put("HomeAddress2", "1-2-" + i);
                r.put("HomeEMail", "dummy" + i + "@example.com");
                r.put("GroupName", i % 2 == 0 ? "友人" : "親戚");
                r.put("T1", "1");
                r.put("Flag", i % 2 == 0);
                if (i == 1) {
                    r.put("JointName", "花子");
                    r.put("Birthday", java.time.LocalDateTime.of(1980, 1, 2, 0, 0));
                    r.put("Memo1", "短いメモ");
                }
                if (i == 2) r.put("Memo1", "中".repeat(1000)); // 1ページに収まる長文
                if (i == 3) r.put("Memo1", "長".repeat(9000)); // 複数ページにまたがる長文
                t.addRowFromMap(r);
            }
            for (Row r : t) {
                int id = r.getInt("ID");
                if (id == 5) t.deleteRow(r);
                if (id == 7) { // 行を大きくして別ページへ移動させる
                    for (String m : new String[] {"Memo2", "Memo3", "Memo4", "Memo5"}) r.put(m, "移".repeat(200));
                    t.updateRow(r);
                }
            }
        }
        byte[] d = Files.readAllBytes(out.toPath());
        byte[] hk = {(byte) 0xC7, (byte) 0xDA, 0x39, 0x6B};
        byte[] h = rc4(hk, d, 0x18, 128);
        int key = 0x5A17C3E9;
        ByteBuffer.wrap(h).order(ByteOrder.LITTLE_ENDIAN).putInt(0x3e - 0x18, key);
        System.arraycopy(rc4(hk, h, 0, 128), 0, d, 0x18, 128);
        for (int p = 1; p < d.length / 4096; p++) {
            byte[] k = ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(key ^ p).array();
            System.arraycopy(rc4(k, d, p * 4096, 4096), 0, d, p * 4096, 4096);
        }
        Files.write(out.toPath(), d);
        try (Database db = new DatabaseBuilder(out).setReadOnly(true).setCodecProvider(new CryptCodecProvider()).open()) {
            Table t = db.getTable("AdrsItem");
            System.out.println("columns=" + t.getColumnCount() + " rows=" + t.getRowCount() + " first=" + t.iterator().next().get("Name"));
        }
    }
}
