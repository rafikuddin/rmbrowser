package app.rmbrowser;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * A small JSON reader that touches no Android classes, so a computer can test what it reads. It gives a String, a Double,
 * a Boolean, {@link #NULL}, a List or a Map (in the order written), or null when the text is not JSON. Deeply nested or
 * very long text is refused.
 */
final class MiniJson {
    private MiniJson() {}

    /** JSON null (a Java null means the text could not be read). */
    static final Object NULL = new Object() {
        @Override
        public String toString() {
            return "null";
        }
    };

    private static final int MAX_DEPTH = 32;
    private static final int MAX_LENGTH = 4_000_000;

    static Object parse(String text) {
        if (text == null || text.length() > MAX_LENGTH) return null;
        int[] i = {0};
        Object v = value(text, i, 0);
        if (v == null) return null;
        skip(text, i);
        return i[0] == text.length() ? v : null;
    }

    private static void skip(String s, int[] i) {
        while (i[0] < s.length()) {
            char c = s.charAt(i[0]);
            if (c == ' ' || c == '\t' || c == '\n' || c == '\r') i[0]++;
            else break;
        }
    }

    private static Object value(String s, int[] i, int depth) {
        if (depth > MAX_DEPTH) return null;
        skip(s, i);
        if (i[0] >= s.length()) return null;
        char c = s.charAt(i[0]);
        if (c == '"') return string(s, i);
        if (c == '[') {
            i[0]++;
            List<Object> out = new ArrayList<>();
            skip(s, i);
            if (i[0] < s.length() && s.charAt(i[0]) == ']') {
                i[0]++;
                return out;
            }
            while (true) {
                Object v = value(s, i, depth + 1);
                if (v == null) return null;
                out.add(v);
                skip(s, i);
                if (i[0] >= s.length()) return null;
                char d = s.charAt(i[0]++);
                if (d == ']') return out;
                if (d != ',') return null;
            }
        }
        if (c == '{') {
            i[0]++;
            Map<String, Object> out = new LinkedHashMap<>();
            skip(s, i);
            if (i[0] < s.length() && s.charAt(i[0]) == '}') {
                i[0]++;
                return out;
            }
            while (true) {
                skip(s, i);
                if (i[0] >= s.length() || s.charAt(i[0]) != '"') return null;
                Object k = string(s, i);
                if (k == null) return null;
                skip(s, i);
                if (i[0] >= s.length() || s.charAt(i[0]++) != ':') return null;
                Object v = value(s, i, depth + 1);
                if (v == null) return null;
                out.put((String) k, v);
                skip(s, i);
                if (i[0] >= s.length()) return null;
                char d = s.charAt(i[0]++);
                if (d == '}') return out;
                if (d != ',') return null;
            }
        }
        if (s.startsWith("true", i[0])) {
            i[0] += 4;
            return Boolean.TRUE;
        }
        if (s.startsWith("false", i[0])) {
            i[0] += 5;
            return Boolean.FALSE;
        }
        if (s.startsWith("null", i[0])) {
            i[0] += 4;
            return NULL;
        }
        return number(s, i);
    }

    private static Object number(String s, int[] i) {
        int start = i[0];
        int p = start;
        while (p < s.length()) {
            char c = s.charAt(p);
            if ((c >= '0' && c <= '9') || c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E') p++;
            else break;
        }
        if (p == start) return null;
        try {
            double d = Double.parseDouble(s.substring(start, p));
            i[0] = p;
            return d;
        } catch (NumberFormatException e) {
            return null;
        }
    }

    private static Object string(String s, int[] i) {
        i[0]++; // the opening quote
        StringBuilder sb = new StringBuilder();
        while (i[0] < s.length()) {
            char c = s.charAt(i[0]++);
            if (c == '"') return sb.toString();
            if (c < 0x20) return null; // a raw control character is not allowed in a JSON string
            if (c != '\\') {
                sb.append(c);
                continue;
            }
            if (i[0] >= s.length()) return null;
            char e = s.charAt(i[0]++);
            switch (e) {
                case '"': sb.append('"'); break;
                case '\\': sb.append('\\'); break;
                case '/': sb.append('/'); break;
                case 'b': sb.append('\b'); break;
                case 'f': sb.append('\f'); break;
                case 'n': sb.append('\n'); break;
                case 'r': sb.append('\r'); break;
                case 't': sb.append('\t'); break;
                case 'u': {
                    if (i[0] + 4 > s.length()) return null;
                    int v = 0;
                    for (int k = 0; k < 4; k++) {
                        int d = Character.digit(s.charAt(i[0] + k), 16);
                        if (d < 0) return null;
                        v = v * 16 + d;
                    }
                    i[0] += 4;
                    sb.append((char) v);
                    break;
                }
                default:
                    return null;
            }
        }
        return null; // no closing quote
    }
}
