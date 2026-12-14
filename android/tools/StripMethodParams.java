import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.stream.Stream;

/**
 * Build helper: removes the MethodParameters attribute from .class files in a directory.
 * JDK 21 javac emits it for inner-class constructors and the SDK's d8 (R8 8.2) crashes on it.
 * Usage: java StripMethodParams.java <classes-dir>
 */
public class StripMethodParams {
    public static void main(String[] a) throws Exception {
        try (Stream<Path> s = Files.walk(Paths.get(a[0]))) {
            for (Path p : (Iterable<Path>) s.filter(x -> x.toString().endsWith(".class"))::iterator)
                Files.write(p, strip(Files.readAllBytes(p)));
        }
    }

    static byte[] strip(byte[] b) {
        ByteBuffer in = ByteBuffer.wrap(b);
        in.position(8);
        int n = in.getShort() & 0xffff;
        String[] utf = new String[n];
        for (int i = 1; i < n; i++) {
            int tag = in.get() & 0xff;
            switch (tag) {
                case 1: { int l = in.getShort() & 0xffff; byte[] d = new byte[l]; in.get(d);
                          utf[i] = new String(d, StandardCharsets.UTF_8); break; }
                case 3: case 4: case 9: case 10: case 11: case 12: case 17: case 18: in.position(in.position() + 4); break;
                case 5: case 6: in.position(in.position() + 8); i++; break;
                case 15: in.position(in.position() + 3); break;
                default: in.position(in.position() + 2); // 7, 8, 16, 19, 20
            }
        }
        in.position(in.position() + 6); // access, this, super
        int ni = in.getShort() & 0xffff;
        in.position(in.position() + 2 * ni); // interfaces
        int fields = in.getShort() & 0xffff;
        for (int f = 0; f < fields; f++) { in.position(in.position() + 6); skipAttrs(in); }
        int methodsAt = in.position();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(b, 0, methodsAt);
        int methods = in.getShort() & 0xffff;
        out.write(b, methodsAt, 2);
        for (int m = 0; m < methods; m++) {
            int start = in.position();
            out.write(b, start, 6);
            in.position(start + 6);
            int na = in.getShort() & 0xffff;
            ByteArrayOutputStream kept = new ByteArrayOutputStream();
            int count = 0;
            for (int k = 0; k < na; k++) {
                int as = in.position();
                int name = in.getShort() & 0xffff;
                int len = in.getInt();
                in.position(in.position() + len);
                if (!"MethodParameters".equals(utf[name])) { kept.write(b, as, 6 + len); count++; }
            }
            out.write(count >> 8); out.write(count);
            out.write(kept.toByteArray(), 0, kept.size());
        }
        out.write(b, in.position(), b.length - in.position());
        return out.toByteArray();
    }

    static void skipAttrs(ByteBuffer in) {
        int n = in.getShort() & 0xffff;
        for (int i = 0; i < n; i++) { in.getShort(); int l = in.getInt(); in.position(in.position() + l); }
    }
}
