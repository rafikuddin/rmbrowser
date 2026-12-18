package app.rmbrowser;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

/**
 * The rules of the password manager and of address autofill, kept apart from the files, the keystore and the web views
 * so a computer can test them: which web addresses may hold a login, what a saved entry may contain, which saved logins
 * belong to a page, and the layout of the encrypted file. It is the Java twin of src/passwords.rs.
 */
final class PasswordRules {
    private PasswordRules() {}

    static final int MAX_USER = 200;
    static final int MAX_PASS = 512;
    static final int MAX_FIELD = 200;
    static final int MAX_SITE = 253;

    /** Start of every message a web page sends to the browser about logins and addresses. */
    static final String WEB_PREFIX = "rmpw:";

    /** The parts of a saved address: key in the file, label on the page, longest text. */
    static final String[] ADDRESS_KEYS = {"name", "org", "street", "city", "state", "postal", "country", "phone", "email"};
    static final int[] ADDRESS_MAX = {100, 100, MAX_FIELD, 100, 100, 30, 100, 40, 200};

    static int addressMax(String key) {
        for (int i = 0; i < ADDRESS_KEYS.length; i++) if (ADDRESS_KEYS[i].equals(key)) return ADDRESS_MAX[i];
        return 100;
    }

    private static String lowerAscii(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            b.append(c >= 'A' && c <= 'Z' ? (char) (c + 32) : c);
        }
        return b.toString();
    }

    /**
     * "https://example.com" for any page of that site. Logins belong to secure sites only (and to http://localhost, for
     * people who build websites). The path, the query, the fragment and any name:password@ are dropped, the host is lower
     * case and a port that is the usual one is dropped. Anything else gives null.
     */
    static String siteOrigin(String url) {
        if (url == null) return null;
        int sep = url.indexOf("://");
        if (sep < 0) return null;
        String scheme = lowerAscii(url.substring(0, sep));
        String rest = url.substring(sep + 3);
        if (!scheme.equals("https") && !scheme.equals("http")) return null;
        int end = rest.length();
        for (int i = 0; i < rest.length(); i++) {
            char c = rest.charAt(i);
            if (c == '/' || c == '?' || c == '#' || c == '\\') {
                end = i;
                break;
            }
        }
        String auth = rest.substring(0, end);
        // The browser reads the host after the last @.
        int at = auth.lastIndexOf('@');
        String hostport = at >= 0 ? auth.substring(at + 1) : auth;
        String host = hostport;
        int port = -1;
        int colon = hostport.lastIndexOf(':');
        if (colon >= 0) {
            String p = hostport.substring(colon + 1);
            if (p.isEmpty() || p.length() > 5) return null;
            for (int i = 0; i < p.length(); i++) if (p.charAt(i) < '0' || p.charAt(i) > '9') return null;
            int n = Integer.parseInt(p);
            if (n == 0 || n > 65535) return null;
            host = hostport.substring(0, colon);
            port = n;
        }
        if (host.endsWith(".")) host = host.substring(0, host.length() - 1);
        host = lowerAscii(host);
        if (!validHost(host)) return null;
        boolean local = host.equals("localhost") || host.equals("127.0.0.1") || host.endsWith(".localhost");
        if (scheme.equals("http") && !local) return null;
        int def = scheme.equals("https") ? 443 : 80;
        return port >= 0 && port != def ? scheme + "://" + host + ":" + port : scheme + "://" + host;
    }

    private static boolean validHost(String h) {
        if (h.isEmpty() || h.length() > MAX_SITE) return false;
        int start = 0;
        while (true) {
            int dot = h.indexOf('.', start);
            String label = dot < 0 ? h.substring(start) : h.substring(start, dot);
            if (label.isEmpty() || label.length() > 63 || label.startsWith("-") || label.endsWith("-")) return false;
            for (int i = 0; i < label.length(); i++) {
                char c = label.charAt(i);
                if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-')) return false;
            }
            if (dot < 0) return true;
            start = dot + 1;
        }
    }

    /** What a person typed in the "Site" box: "example.com" and "https://example.com/login" both give the site. */
    static String originFromInput(String text) {
        if (text == null) return null;
        String t = trim(text);
        if (t.isEmpty()) return null;
        for (int i = 0; i < t.length(); ) {
            int cp = t.codePointAt(i);
            if (Character.isISOControl(cp) || isWhite(cp)) return null;
            i += Character.charCount(cp);
        }
        return t.contains("://") ? siteOrigin(t) : siteOrigin("https://" + t);
    }

    /** The part of an origin that is shown: "example.com", or "localhost:3000". */
    static String hostLabel(String origin) {
        int i = origin.indexOf("://");
        return i >= 0 ? origin.substring(i + 3) : origin;
    }

    /** Unicode White_Space, the set Rust's trim() removes. */
    private static boolean isWhite(int cp) {
        return (cp >= 9 && cp <= 13) || cp == 0x20 || cp == 0x85 || cp == 0xA0 || cp == 0x1680
                || (cp >= 0x2000 && cp <= 0x200A) || cp == 0x2028 || cp == 0x2029 || cp == 0x202F || cp == 0x205F
                || cp == 0x3000;
    }

    static String trim(String s) {
        int a = 0, b = s.length();
        while (a < b && isWhite(s.codePointAt(a))) a += Character.charCount(s.codePointAt(a));
        while (b > a && isWhite(s.codePointBefore(b))) b -= Character.charCount(s.codePointBefore(b));
        return s.substring(a, b);
    }

    private static boolean hasControl(String s) {
        for (int i = 0; i < s.length(); ) {
            int cp = s.codePointAt(i);
            if (Character.isISOControl(cp)) return true;
            i += Character.charCount(cp);
        }
        return false;
    }

    private static int chars(String s) {
        return s.codePointCount(0, s.length());
    }

    /** A user name: it may be empty (some sites ask only for a password) but has no control characters. */
    static String cleanUsername(String s) {
        if (s == null) return null;
        String t = trim(s);
        if (chars(t) > MAX_USER || hasControl(t)) return null;
        return t;
    }

    /** A password is kept exactly as typed (spaces included). It has to have something in it. */
    static String cleanPassword(String s) {
        if (s == null || s.isEmpty() || chars(s) > MAX_PASS) return null;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == 0 || c == '\r' || c == '\n') return null;
        }
        return s;
    }

    /** One line of an address: no control characters, no spaces at the ends, cut at `max` characters. */
    static String cleanField(String s, int max) {
        if (s == null) return "";
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); ) {
            int cp = s.codePointAt(i);
            if (!Character.isISOControl(cp)) b.appendCodePoint(cp);
            i += Character.charCount(cp);
        }
        String t = trim(b.toString());
        if (chars(t) <= max) return t;
        return t.substring(0, t.offsetByCodePoints(0, max));
    }

    /** What the matching code needs to know about a saved login. */
    static final class Row {
        final int id;
        final String origin, user, pass;

        Row(int id, String origin, String user, String pass) {
            this.id = id;
            this.origin = origin;
            this.user = user;
            this.pass = pass;
        }
    }

    /** The logins that belong to a page: same site, same port, same scheme. A subdomain is another site. In the order the user names are shown. */
    static List<Integer> matches(List<Row> rows, String origin) {
        List<Row> hit = new ArrayList<>();
        for (Row r : rows) if (r.origin.equals(origin)) hit.add(r);
        Collections.sort(hit, new Comparator<Row>() {
            @Override
            public int compare(Row a, Row b) {
                int c = a.user.toLowerCase(Locale.ROOT).compareTo(b.user.toLowerCase(Locale.ROOT));
                return c != 0 ? c : Integer.compare(a.id, b.id);
            }
        });
        List<Integer> ids = new ArrayList<>();
        for (Row r : hit) ids.add(r.id);
        return ids;
    }

    /** What to do with a login the person just sent. */
    static final int SAVE_NEW = 0, SAVE_UPDATE = 1, SAVE_SAME = 2;

    /** SAVE_NEW, SAVE_UPDATE (same site and user name, another password; the id goes in updateId[0]) or SAVE_SAME. */
    static int classify(List<Row> rows, String origin, String user, String pass, int[] updateId) {
        for (Row r : rows) {
            if (r.origin.equals(origin) && r.user.equals(user)) {
                if (r.pass.equals(pass)) return SAVE_SAME;
                if (updateId != null && updateId.length > 0) updateId[0] = r.id;
                return SAVE_UPDATE;
            }
        }
        return SAVE_NEW;
    }

    /** Is a "save this password?" offer allowed for this page? */
    static boolean mayOffer(boolean priv, boolean settingOn, List<String> never, String origin) {
        return !priv && settingOn && !never.contains(origin);
    }

    // ---------------------------------------------------------------- the encrypted file

    /** First bytes of the vault file: what it is and which layout it has. The rest is the sealed data (iv + cipher text + tag). */
    static final byte[] MAGIC = {'R', 'M', 'A', '1'};
    static final int IV_LEN = 12;
    static final int TAG_LEN = 16;

    static byte[] frame(byte[] sealed) {
        byte[] out = new byte[MAGIC.length + sealed.length];
        System.arraycopy(MAGIC, 0, out, 0, MAGIC.length);
        System.arraycopy(sealed, 0, out, MAGIC.length, sealed.length);
        return out;
    }

    /** The sealed data inside a vault file, or null when the file is not one. */
    static byte[] unframe(byte[] bytes) {
        if (bytes == null || bytes.length < MAGIC.length + IV_LEN + TAG_LEN) return null;
        for (int i = 0; i < MAGIC.length; i++) if (bytes[i] != MAGIC[i]) return null;
        byte[] sealed = new byte[bytes.length - MAGIC.length];
        System.arraycopy(bytes, MAGIC.length, sealed, 0, sealed.length);
        return sealed;
    }

    /** One line to tell addresses apart in a list: the name and the street, or what there is. */
    static String addressLine(String name, String street, String city, String email) {
        StringBuilder b = new StringBuilder();
        int n = 0;
        for (String p : new String[] {name, street, city, email}) {
            if (p == null || p.isEmpty()) continue;
            if (n == 2) break;
            if (n > 0) b.append(", ");
            b.append(p);
            n++;
        }
        return b.toString();
    }
}
