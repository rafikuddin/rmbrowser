package app.rmbrowser;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * What the vault holds: saved logins, the sites where the person chose "never save", and saved addresses. It reads and
 * writes its own JSON with no Android classes, so a computer can test it. Same shape as the computer versions' vault.
 */
final class VaultData {
    static final class Login {
        int id;
        String origin = "", username = "", password = "", time = "";
    }

    static final class Address {
        int id;
        // order of PasswordRules.ADDRESS_KEYS: name, org, street, city, state, postal, country, phone, email
        final String[] v = new String[PasswordRules.ADDRESS_KEYS.length];

        Address() {
            for (int i = 0; i < v.length; i++) v[i] = "";
        }

        String get(String key) {
            for (int i = 0; i < v.length; i++) if (PasswordRules.ADDRESS_KEYS[i].equals(key)) return v[i];
            return "";
        }

        void set(String key, String value) {
            for (int i = 0; i < v.length; i++) if (PasswordRules.ADDRESS_KEYS[i].equals(key)) v[i] = value;
        }

        /** Every text is cleaned and cut to its limit. */
        Address cleaned() {
            Address a = new Address();
            a.id = id;
            for (int i = 0; i < v.length; i++) a.v[i] = PasswordRules.cleanField(v[i], PasswordRules.ADDRESS_MAX[i]);
            return a;
        }

        boolean isEmpty() {
            for (String s : v) if (!s.isEmpty()) return false;
            return true;
        }
    }

    int nextId;
    final List<Login> logins = new ArrayList<>();
    final List<String> never = new ArrayList<>();
    final List<Address> addresses = new ArrayList<>();

    // ------------------------------------------------------------ JSON

    String toJson() {
        StringBuilder b = new StringBuilder();
        b.append("{\"next_id\":").append(nextId).append(",\"logins\":[");
        for (int i = 0; i < logins.size(); i++) {
            Login l = logins.get(i);
            if (i > 0) b.append(',');
            b.append("{\"id\":").append(l.id)
                    .append(",\"origin\":").append(PageTranslate.quote(l.origin))
                    .append(",\"username\":").append(PageTranslate.quote(l.username))
                    .append(",\"password\":").append(PageTranslate.quote(l.password))
                    .append(",\"time\":").append(PageTranslate.quote(l.time)).append('}');
        }
        b.append("],\"never\":[");
        for (int i = 0; i < never.size(); i++) {
            if (i > 0) b.append(',');
            b.append(PageTranslate.quote(never.get(i)));
        }
        b.append("],\"addresses\":[");
        for (int i = 0; i < addresses.size(); i++) {
            Address a = addresses.get(i);
            if (i > 0) b.append(',');
            b.append("{\"id\":").append(a.id);
            for (int k = 0; k < a.v.length; k++) {
                b.append(",\"").append(PasswordRules.ADDRESS_KEYS[k]).append("\":").append(PageTranslate.quote(a.v[k]));
            }
            b.append('}');
        }
        return b.append("]}").toString();
    }

    private static String str(Object o) {
        return o instanceof String ? (String) o : "";
    }

    private static int num(Object o) {
        if (!(o instanceof Double)) return 0;
        double d = (Double) o;
        return d >= 0 && d <= Integer.MAX_VALUE ? (int) d : 0;
    }

    /** Reads what toJson wrote. Null when the text is not a vault. Missing parts are empty, like the computer versions. */
    static VaultData fromJson(String text) {
        Object root = MiniJson.parse(text);
        if (!(root instanceof Map)) return null;
        Map<?, ?> m = (Map<?, ?>) root;
        VaultData d = new VaultData();
        d.nextId = num(m.get("next_id"));
        Object ls = m.get("logins");
        if (ls instanceof List) {
            for (Object o : (List<?>) ls) {
                if (!(o instanceof Map)) continue;
                Map<?, ?> x = (Map<?, ?>) o;
                Login l = new Login();
                l.id = num(x.get("id"));
                l.origin = str(x.get("origin"));
                l.username = str(x.get("username"));
                l.password = str(x.get("password"));
                l.time = str(x.get("time"));
                d.logins.add(l);
            }
        }
        Object nv = m.get("never");
        if (nv instanceof List) {
            for (Object o : (List<?>) nv) if (o instanceof String) d.never.add((String) o);
        }
        Object as = m.get("addresses");
        if (as instanceof List) {
            for (Object o : (List<?>) as) {
                if (!(o instanceof Map)) continue;
                Map<?, ?> x = (Map<?, ?>) o;
                Address a = new Address();
                a.id = num(x.get("id"));
                for (int k = 0; k < a.v.length; k++) a.v[k] = str(x.get(PasswordRules.ADDRESS_KEYS[k]));
                d.addresses.add(a);
            }
        }
        int top = d.nextId;
        for (Login l : d.logins) top = Math.max(top, l.id);
        for (Address a : d.addresses) top = Math.max(top, a.id);
        d.nextId = top;
        return d;
    }

    // ------------------------------------------------------------ small helpers

    List<PasswordRules.Row> rows() {
        List<PasswordRules.Row> out = new ArrayList<>();
        for (Login l : logins) out.add(new PasswordRules.Row(l.id, l.origin, l.username, l.password));
        return out;
    }

    Login login(int id) {
        for (Login l : logins) if (l.id == id) return l;
        return null;
    }

    Address address(int id) {
        for (Address a : addresses) if (a.id == id) return a;
        return null;
    }
}
