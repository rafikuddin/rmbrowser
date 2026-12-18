package app.rmbrowser;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The password manager and address autofill of the phone app: it opens the vault, answers the commands of the Passwords,
 * Addresses and Autofill pages, and talks with the small script that runs in every web page (ui/autofill.js).
 * It holds the rules and the flow; the app around it (the Host) draws the suggestions and the "Save password?" question and
 * runs scripts in web views. Nothing in here uses an Android class, so a computer can test it. It is the Java twin of the
 * password code in src/browser.rs.
 *
 * A saved password reaches a page of the browser only when the person presses Show or Copy (pwReveal). It reaches a web
 * page only through {@link #fill}, after the person tapped a suggestion, and only for the site it was saved for.
 */
final class Autofill {
    /** The three switches of the Autofill page. */
    interface Settings {
        boolean offerSave();

        boolean fillPasswords();

        boolean fillAddresses();
    }

    /** What this class needs from the app around it. `page` names a page of the browser, `tab` a tab. */
    interface Host {
        void toast(Object page, String msg);

        /** A message for a page of the browser (it arrives as window.__recv). `json` is one JSON object. */
        void sendPage(Object page, String json);

        /** Sends the saved state to every open page of the browser. */
        void pushAll();

        String tabUrl(Object tab);

        boolean tabPrivate(Object tab);

        boolean tabActive(Object tab);

        /** Runs a script in the tab's web page. */
        void runScript(Object tab, String js);

        /** Shows the list of saved logins or addresses for the field that has focus. Each item is {id, label, sub}. */
        void showSuggestions(Object tab, String host, boolean addr, List<String[]> items);

        void hideSuggestions();

        /** Asks "Save password?" for a login that was just sent. The answer comes back to {@link #saveAnswer}. */
        void askSave(Object tab, String host, String user, boolean update);

        String nowHuman();

        long nowMs();
    }

    static final int ANSWER_SAVE = 0, ANSWER_NOT_NOW = 1, ANSWER_NEVER = 2;

    /** How long a login that was sent waits for a page that shows it worked. */
    static final long PENDING_MS = 40_000;

    private static final class Pending {
        Object tab;
        String origin, user, pass;
        boolean update, shown;
        long at;
    }

    private static final class FillCtx {
        Object tab;
        String origin;
        boolean addr;
    }

    private final File file;
    private final Vault.Aead aead;
    private final Settings settings;
    private final Host host;

    private Vault vault;
    private String vaultErr;
    private Pending pending;
    private FillCtx fillCtx;

    Autofill(File file, Vault.Aead aead, Settings settings, Host host) {
        this.file = file;
        this.aead = aead;
        this.settings = settings;
        this.host = host;
    }

    // ------------------------------------------------------------ the vault

    private Vault vault() throws Vault.Problem {
        if (vault == null) {
            try {
                vault = Vault.open(file, aead);
            } catch (Vault.Problem p) {
                vaultErr = p.getMessage();
                throw p;
            }
        }
        return vault;
    }

    /** What the pages show. A saved password itself is never in here: it comes only with pwReveal. */
    String stateJson() {
        boolean empty = vault == null && !Vault.exists(file);
        StringBuilder b = new StringBuilder();
        b.append("{\"ready\":").append(vault != null || empty);
        b.append(",\"err\":").append(vaultErr == null ? "null" : PageTranslate.quote(vaultErr));
        b.append(",\"logins\":[");
        if (vault != null) {
            boolean first = true;
            for (VaultData.Login l : vault.data.logins) {
                if (!first) b.append(',');
                first = false;
                b.append("{\"id\":").append(l.id)
                        .append(",\"origin\":").append(PageTranslate.quote(l.origin))
                        .append(",\"host\":").append(PageTranslate.quote(PasswordRules.hostLabel(l.origin)))
                        .append(",\"username\":").append(PageTranslate.quote(l.username))
                        .append(",\"time\":").append(PageTranslate.quote(l.time)).append('}');
            }
        }
        b.append("],\"never\":[");
        if (vault != null) {
            for (int i = 0; i < vault.data.never.size(); i++) {
                if (i > 0) b.append(',');
                b.append(PageTranslate.quote(vault.data.never.get(i)));
            }
        }
        b.append("],\"addresses\":[");
        if (vault != null) {
            for (int i = 0; i < vault.data.addresses.size(); i++) {
                if (i > 0) b.append(',');
                b.append(addressJson(vault.data.addresses.get(i), true));
            }
        }
        return b.append("]}").toString();
    }

    private static String addressJson(VaultData.Address a, boolean withId) {
        StringBuilder b = new StringBuilder("{");
        if (withId) b.append("\"id\":").append(a.id).append(',');
        for (int k = 0; k < a.v.length; k++) {
            if (k > 0) b.append(',');
            b.append('"').append(PasswordRules.ADDRESS_KEYS[k]).append("\":").append(PageTranslate.quote(a.v[k]));
        }
        return b.append('}').toString();
    }

    private static int intOf(Object o) {
        if (!(o instanceof Double)) return 0;
        double d = (Double) o;
        return d >= 0 && d <= Integer.MAX_VALUE ? (int) d : 0;
    }

    private static String strOf(Object o) {
        return o instanceof String ? (String) o : "";
    }

    // ------------------------------------------------------------ commands of the pages of the browser

    /** The commands of the Passwords, Addresses and Autofill pages. False for any other command. */
    boolean page(Object page, String cmd, Map<?, ?> v) {
        switch (cmd) {
            case "vaultOpen":
                if (vault == null && Vault.exists(file)) {
                    try {
                        vault();
                    } catch (Vault.Problem ignored) {
                        // the page shows the reason
                    }
                }
                host.pushAll();
                return true;
            case "vaultRetry":
                vault = null;
                vaultErr = null;
                if (Vault.exists(file)) {
                    try {
                        vault();
                    } catch (Vault.Problem ignored) {
                        // the page shows the reason
                    }
                }
                host.pushAll();
                return true;
            // Only for a file that cannot be opened: delete it and start with an empty list.
            case "vaultReset":
                try {
                    Vault.reset(file);
                    vault = null;
                    vaultErr = null;
                    pending = null;
                    host.toast(page, "Saved passwords and addresses deleted");
                } catch (Vault.Problem p) {
                    host.toast(page, p.getMessage());
                }
                host.pushAll();
                return true;
            case "pwAdd": {
                String origin = PasswordRules.originFromInput(strOf(v.get("site")));
                if (origin == null) {
                    host.toast(page, "Enter a website address, such as example.com. Only secure (https) sites can be saved.");
                    return true;
                }
                String user = PasswordRules.cleanUsername(strOf(v.get("username")));
                if (user == null) {
                    host.toast(page, "That user name is not valid.");
                    return true;
                }
                String pass = PasswordRules.cleanPassword(strOf(v.get("password")));
                if (pass == null) {
                    host.toast(page, "Enter a password.");
                    return true;
                }
                try {
                    vault().addLogin(origin, user, pass, host.nowHuman());
                    vaultErr = null;
                    host.sendPage(page, "{\"type\":\"pwSaved\"}");
                    host.toast(page, "Password saved");
                } catch (Vault.Problem p) {
                    host.toast(page, p.getMessage());
                }
                host.pushAll();
                return true;
            }
            case "pwEdit": {
                int id = intOf(v.get("id"));
                String user = PasswordRules.cleanUsername(strOf(v.get("username")));
                if (user == null) {
                    host.toast(page, "That user name is not valid.");
                    return true;
                }
                String raw = strOf(v.get("password"));
                String pass = null;
                if (!raw.isEmpty()) {
                    pass = PasswordRules.cleanPassword(raw);
                    if (pass == null) {
                        host.toast(page, "That password is not valid.");
                        return true;
                    }
                }
                try {
                    vault().editLogin(id, user, pass, host.nowHuman());
                    host.sendPage(page, "{\"type\":\"pwSaved\"}");
                    host.toast(page, "Password updated");
                } catch (Vault.Problem p) {
                    host.toast(page, p.getMessage());
                }
                host.pushAll();
                return true;
            }
            case "pwDelete":
                try {
                    vault().deleteLogin(intOf(v.get("id")));
                } catch (Vault.Problem p) {
                    host.toast(page, p.getMessage());
                }
                host.pushAll();
                return true;
            case "pwNeverRemove":
                try {
                    vault().removeNever(strOf(v.get("origin")));
                } catch (Vault.Problem p) {
                    host.toast(page, p.getMessage());
                }
                host.pushAll();
                return true;
            // The one way a saved password reaches a page of the browser: the person pressed Show or Copy.
            case "pwReveal": {
                int id = intOf(v.get("id"));
                String password = null;
                try {
                    VaultData.Login l = vault().login(id);
                    if (l != null) password = l.password;
                } catch (Vault.Problem ignored) {
                    // not available
                }
                if (password == null) {
                    host.toast(page, "That password is not saved any more.");
                } else {
                    host.sendPage(page, "{\"type\":\"pwSecret\",\"id\":" + id + ",\"password\":" + PageTranslate.quote(password)
                            + ",\"copy\":" + Boolean.TRUE.equals(v.get("copy")) + "}");
                }
                return true;
            }
            case "addrSave": {
                int id = intOf(v.get("id"));
                VaultData.Address a = new VaultData.Address();
                Object given = v.get("a");
                if (given instanceof Map) {
                    for (String key : PasswordRules.ADDRESS_KEYS) a.set(key, strOf(((Map<?, ?>) given).get(key)));
                }
                try {
                    vault().saveAddress(id, a);
                    vaultErr = null;
                    host.sendPage(page, "{\"type\":\"addrSaved\"}");
                } catch (Vault.Problem p) {
                    host.toast(page, p.getMessage());
                }
                host.pushAll();
                return true;
            }
            case "addrDelete":
                try {
                    vault().deleteAddress(intOf(v.get("id")));
                } catch (Vault.Problem p) {
                    host.toast(page, p.getMessage());
                }
                host.pushAll();
                return true;
            default:
                return false;
        }
    }

    // ------------------------------------------------------------ what a web page sends

    /**
     * A web page sent a message about a login or an address (see ui/autofill.js). `sourceOrigin` is what the web view
     * says sent it, not something in the message: it is only used when that is the page this tab shows, and only from the
     * top page of the tab.
     */
    void onWebMessage(Object tab, String sourceOrigin, boolean mainFrame, String body) {
        if (!mainFrame || body == null || !body.startsWith(PasswordRules.WEB_PREFIX)) return;
        String origin = PasswordRules.siteOrigin(sourceOrigin);
        if (origin == null || !origin.equals(PasswordRules.siteOrigin(host.tabUrl(tab)))) return;
        Object parsed = MiniJson.parse(body.substring(PasswordRules.WEB_PREFIX.length()));
        if (!(parsed instanceof Map)) return;
        Map<?, ?> v = (Map<?, ?>) parsed;
        switch (strOf(v.get("t"))) {
            case "focus":
                focus(tab, origin, "addr".equals(v.get("k")));
                break;
            case "hide":
                if (fillCtx != null && fillCtx.tab == tab) {
                    fillCtx = null;
                    host.hideSuggestions();
                }
                break;
            case "cred":
                cred(tab, origin, strOf(v.get("u")), strOf(v.get("p")));
                break;
            case "loaded":
                loaded(tab, !Boolean.FALSE.equals(v.get("pw")));
                break;
            default:
                break;
        }
    }

    /** A login or address field of the page got focus: show the saved ones, outside the page. */
    private void focus(Object tab, String origin, boolean addr) {
        if (!host.tabActive(tab)) return;
        boolean on = addr ? settings.fillAddresses() : settings.fillPasswords();
        // Nothing is saved yet: nothing to suggest, and the keystore is not asked.
        if (!on || !Vault.exists(file)) return;
        Vault vt;
        try {
            vt = vault();
        } catch (Vault.Problem p) {
            return;
        }
        List<String[]> items = new ArrayList<>();
        if (addr) {
            for (VaultData.Address a : vt.data.addresses) {
                String sub = PasswordRules.addressLine("", a.get("street"), a.get("city"), a.get("email"));
                String label = a.get("name").isEmpty() ? sub : a.get("name");
                items.add(new String[] {String.valueOf(a.id), label, a.get("name").isEmpty() ? "" : sub});
            }
        } else {
            for (int id : PasswordRules.matches(vt.data.rows(), origin)) {
                VaultData.Login l = vt.login(id);
                if (l == null) continue;
                items.add(new String[] {String.valueOf(l.id), l.username.isEmpty() ? "(no user name)" : l.username,
                        "\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022"});
            }
        }
        if (items.isEmpty()) return;
        fillCtx = new FillCtx();
        fillCtx.tab = tab;
        fillCtx.origin = origin;
        fillCtx.addr = addr;
        host.showSuggestions(tab, PasswordRules.hostLabel(origin), addr, items);
    }

    /** The person sent a login form: keep it until the page has shown that the login worked (see loaded). */
    private void cred(Object tab, String origin, String rawUser, String rawPass) {
        String user = PasswordRules.cleanUsername(rawUser);
        String pass = PasswordRules.cleanPassword(rawPass);
        if (user == null || pass == null) return;
        // With no file there is nothing saved and nothing in the never list, and the keystore is left alone.
        if (Vault.exists(file)) {
            try {
                vault();
            } catch (Vault.Problem p) {
                return;
            }
        }
        List<String> never = vault != null ? vault.data.never : new ArrayList<String>();
        if (!PasswordRules.mayOffer(host.tabPrivate(tab), settings.offerSave(), never, origin)) return;
        List<PasswordRules.Row> rows = vault != null ? vault.data.rows() : new ArrayList<PasswordRules.Row>();
        int kind = PasswordRules.classify(rows, origin, user, pass, null);
        if (kind == PasswordRules.SAVE_SAME) {
            pending = null;
            return;
        }
        Pending p = new Pending();
        p.tab = tab;
        p.origin = origin;
        p.user = user;
        p.pass = pass;
        p.update = kind == PasswordRules.SAVE_UPDATE;
        p.at = host.nowMs();
        pending = p;
    }

    /**
     * A page finished loading. If a login was just sent and this page has no password field any more, the login probably
     * worked: ask whether to save it. (A page that still asks for a password means it did not.)
     */
    private void loaded(Object tab, boolean hasPwField) {
        Pending p = pending;
        if (p == null || p.tab != tab || p.shown) return;
        if (host.nowMs() - p.at > PENDING_MS) {
            pending = null;
            return;
        }
        if (hasPwField || !host.tabActive(tab)) return;
        p.shown = true;
        host.askSave(tab, PasswordRules.hostLabel(p.origin), p.user, p.update);
    }

    // ------------------------------------------------------------ what the person chose

    /** The person tapped a saved login or address in the list of suggestions: fill it, if the tab still shows the same site. */
    void fill(Object tab, int item) {
        FillCtx ctx = fillCtx;
        fillCtx = null;
        host.hideSuggestions();
        if (ctx == null || ctx.tab != tab || vault == null) return;
        if (!ctx.origin.equals(PasswordRules.siteOrigin(host.tabUrl(tab)))) return;
        String script;
        if (ctx.addr) {
            VaultData.Address a = vault.data.address(item);
            if (a == null) return;
            script = "window.__rmFillAddr&&window.__rmFillAddr(" + PageTranslate.quote(ctx.origin) + "," + addressJson(a, false) + ")";
        } else {
            VaultData.Login l = vault.login(item);
            // A login is only ever filled into the site it was saved for.
            if (l == null || !l.origin.equals(ctx.origin)) return;
            script = "window.__rmFillLogin&&window.__rmFillLogin(" + PageTranslate.quote(ctx.origin) + ","
                    + PageTranslate.quote(l.username) + "," + PageTranslate.quote(l.password) + ")";
        }
        host.runScript(tab, script);
    }

    /** The answer to "Save password?". */
    void saveAnswer(int answer) {
        Pending p = pending;
        pending = null;
        if (p == null) return;
        try {
            if (answer == ANSWER_SAVE) {
                vault().addLogin(p.origin, p.user, p.pass, host.nowHuman());
                vaultErr = null;
            } else if (answer == ANSWER_NEVER) {
                vault().addNever(p.origin);
            }
        } catch (Vault.Problem ignored) {
            // the Autofill page shows why the file cannot be used
        }
        host.pushAll();
    }

    /** The tab began a new page or went into the background: the list of suggestions was about the old one. */
    void pageChanged(Object tab) {
        if (fillCtx != null && fillCtx.tab == tab) {
            fillCtx = null;
            host.hideSuggestions();
        }
    }

    /** The tab is closed: nothing waits for it any more. */
    void tabClosed(Object tab) {
        pageChanged(tab);
        if (pending != null && pending.tab == tab) pending = null;
    }

    /** For tests: the open vault. */
    Vault vaultForTest() throws Vault.Problem {
        return vault();
    }

    /** True while a list of suggestions is shown (the Back key closes it). */
    boolean suggesting() {
        return fillCtx != null;
    }

    void dismissSuggestions() {
        fillCtx = null;
        host.hideSuggestions();
    }
}
