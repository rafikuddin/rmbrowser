package app.rmbrowser;

import android.os.Build;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.Random;

/**
 * Everything the browser remembers, saved as state.json in the app's private folder.
 * The shape is the same as the desktop program's state.json, so the pages (ui/pages.html) read it as it is.
 */
final class Store {
    private static final int SETTINGS_VERSION = 2;

    private final File file;
    private final JSONObject root;

    Store(File dir) {
        file = new File(dir, "state.json");
        JSONObject loaded = null;
        try {
            String text = read(file);
            if (text != null) loaded = new JSONObject(text);
        } catch (Exception e) {
            loaded = null;
        }
        root = loaded != null ? loaded : new JSONObject();
        fill();
    }

    // ------------------------------------------------------------ small helpers

    static void put(JSONObject o, String key, Object value) {
        try {
            o.put(key, value);
        } catch (JSONException e) {
            // only happens for a NaN number, which is never stored here
        }
    }

    private static String read(File f) throws IOException {
        if (!f.isFile()) return null;
        try (InputStream in = new FileInputStream(f)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    static String nowHuman() {
        return new SimpleDateFormat("d MMM yyyy, h:mm a", Locale.ENGLISH).format(new Date());
    }

    private static void ensure(JSONObject o, String key, Object def) {
        if (!o.has(key) || o.isNull(key) && def != JSONObject.NULL) put(o, key, def);
    }

    private static JSONObject obj(JSONObject parent, String key) {
        JSONObject o = parent.optJSONObject(key);
        if (o == null) {
            o = new JSONObject();
            put(parent, key, o);
        }
        return o;
    }

    private static JSONArray arr(JSONObject parent, String key) {
        JSONArray a = parent.optJSONArray(key);
        if (a == null) {
            a = new JSONArray();
            put(parent, key, a);
        }
        return a;
    }

    /** Adds whatever is missing, so older or empty files work. */
    private void fill() {
        if (root.optString("device_id", "").isEmpty()) {
            put(root, "device_id", String.format(Locale.ROOT, "%08x", new Random().nextInt()));
        }
        if (root.optString("device_name", "").isEmpty()) {
            put(root, "device_name", Build.MODEL == null || Build.MODEL.isEmpty() ? "This phone" : Build.MODEL);
        }
        arr(root, "bookmarks");
        arr(root, "history");
        arr(root, "downloads");
        arr(root, "restore_tabs");
        ensure(root, "restore_active", 0);

        JSONObject s = obj(root, "settings");
        ensure(s, "theme", "System");
        ensure(s, "engine", "Google");
        ensure(s, "bookmarks_bar", "always");
        ensure(s, "https_only", true);
        ensure(s, "suggest_search", true); // Search engine: suggestions in the address bar (sent to the engine, never from private tabs)
        ensure(s, "block_trackers", true);
        ensure(s, "block_ads", true);
        ensure(s, "block_popups", true);
        ensure(s, "hide_cookie_popups", false);
        ensure(s, "dark_pages", false);
        // Site settings. Sites ask before they may use the location, camera or microphone. Third-party cookies are blocked,
        // which is what Android's web view does when an app says nothing.
        ensure(s, "perm_location", "ask");
        ensure(s, "perm_camera", "ask");
        ensure(s, "perm_microphone", "ask");
        ensure(s, "cookies_3p", "block");
        ensure(s, "desktop_default", false);
        obj(s, "site_perms");
        // Sites where the add-ons are paused. The list ends up inside a script, so only plain host names are kept.
        JSONArray off = arr(s, "addon_off_sites");
        JSONArray cleaned = new JSONArray();
        for (int i = 0; i < off.length() && cleaned.length() < 200; i++) {
            String h = Blocker.cleanSite(off.optString(i, ""));
            if (h != null && !contains(cleaned, h)) cleaned.put(h);
        }
        put(s, "addon_off_sites", cleaned);
        // Unblock sites. The address ends up in the web view's proxy rule, so only a plain host and port are kept.
        ensure(s, "proxy_on", false);
        ensure(s, "proxy_strict", false);
        ensure(s, "proxy_host", "127.0.0.1"); // Cloudflare WARP's local proxy is the default address
        ensure(s, "proxy_port", "40000");
        put(s, "proxy_kind", ProxyTool.cleanKind(s.optString("proxy_kind", "socks5")));
        String ph = ProxyTool.cleanHost(s.optString("proxy_host", ""));
        String pp = ProxyTool.cleanPort(s.optString("proxy_port", ""));
        put(s, "proxy_host", ph == null ? "" : ph);
        put(s, "proxy_port", pp == null ? "" : pp);
        if (ph == null || pp == null) put(s, "proxy_on", false);
        ensure(s, "show_home", true);
        ensure(s, "home_url", "");
        ensure(s, "show_sync_button", true);
        ensure(s, "show_tab_search", true);
        ensure(s, "vertical_tabs", false);
        ensure(s, "ctrl_tab_recent", false);
        ensure(s, "hover_cards", true);
        ensure(s, "page_zoom", 100);
        // Passwords, addresses and languages (the same names and defaults as the computer versions).
        ensure(s, "offer_save_passwords", true);
        ensure(s, "autofill_passwords", true);
        ensure(s, "autofill_addresses", true);
        ensure(s, "spell_check", true);
        ensure(s, "use_translate", true);
        // These end up in a script, so only codes of the language list are kept.
        put(s, "languages", toArray(Languages.cleanLanguages(strings(s, "languages"))));
        String chosen = Languages.cleanCode(s.optString("translate_target", ""));
        put(s, "translate_target", chosen == null ? "" : chosen);
        put(s, "translate_always", toArray(Languages.cleanList(strings(s, "translate_always"))));
        put(s, "translate_never", toArray(Languages.cleanList(strings(s, "translate_never"))));
        put(s, "version", SETTINGS_VERSION);
        int zoom = s.optInt("page_zoom", 100);
        put(s, "page_zoom", Math.max(25, Math.min(300, zoom)));

        // OneDrive backup: which account, when it last ran, and what goes into a backup.
        JSONObject b = obj(root, "backup");
        ensure(b, "provider", JSONObject.NULL);
        ensure(b, "account", JSONObject.NULL);
        ensure(b, "last_backup", JSONObject.NULL);
        ensure(b, "frequency", "Daily");
        ensure(b, "wifi_only", true);
        JSONObject items = obj(b, "items");
        ensure(items, "bookmarks", true);
        ensure(items, "history", false);
        ensure(items, "tabs", true);
        ensure(items, "settings", true);

        JSONObject u = obj(root, "updates");
        ensure(u, "auto", true);
        ensure(u, "idle_restart", false);
        ensure(u, "last_check", JSONObject.NULL);
        ensure(u, "last_check_ms", 0);
    }

    // ------------------------------------------------------------ saving

    void save() {
        try {
            File tmp = new File(file.getParentFile(), "state.json.tmp");
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(root.toString().getBytes(StandardCharsets.UTF_8));
            }
            if (!tmp.renameTo(file)) {
                // renaming over an existing file can fail on some systems: delete it first
                //noinspection ResultOfMethodCallIgnored
                file.delete();
                //noinspection ResultOfMethodCallIgnored
                tmp.renameTo(file);
            }
        } catch (IOException e) {
            // nothing sensible to do: the next change tries again
        }
    }

    /** What the pages receive: a copy of the state. */
    JSONObject pageState() {
        JSONObject copy;
        try {
            copy = new JSONObject(root.toString());
        } catch (JSONException e) {
            copy = new JSONObject();
        }
        return copy;
    }

    // ------------------------------------------------------------ settings

    JSONObject settings() {
        return obj(root, "settings");
    }

    String setting(String key) {
        return settings().optString(key, "");
    }

    boolean flag(String key) {
        return settings().optBoolean(key, false);
    }

    int zoom() {
        return Math.max(25, Math.min(300, settings().optInt("page_zoom", 100)));
    }

    // ------------------------------------------------------------ languages

    private static List<String> strings(JSONObject o, String key) {
        List<String> out = new ArrayList<>();
        JSONArray a = o.optJSONArray(key);
        if (a != null) for (int i = 0; i < a.length(); i++) out.add(a.optString(i, ""));
        return out;
    }

    private static JSONArray toArray(List<String> list) {
        JSONArray a = new JSONArray();
        for (String x : list) a.put(x);
        return a;
    }

    /** The preferred languages, in order. */
    List<String> languages() {
        return strings(settings(), "languages");
    }

    List<String> translateAlways() {
        return strings(settings(), "translate_always");
    }

    List<String> translateNever() {
        return strings(settings(), "translate_never");
    }

    /** What pages are translated into when the person chose a language, else "". */
    String translateTarget() {
        return settings().optString("translate_target", "");
    }

    /**
     * The commands of the Languages page: langAdd, langRemove, langMove, trAdd, trRemove and trTarget. `list` is "always"
     * or "never", `how` is "up", "down" or "top". False for any other command.
     */
    boolean languageCommand(String cmd, String code, String list, String how) {
        JSONObject s = settings();
        List<String> langs = languages();
        List<String> always = translateAlways();
        List<String> never = translateNever();
        switch (cmd) {
            case "langAdd":
                Languages.addLanguage(langs, code);
                break;
            case "langRemove":
                Languages.removeLanguage(langs, code);
                break;
            case "langMove":
                Languages.moveLanguage(langs, code, how);
                break;
            case "trAdd":
                if ("never".equals(list)) Languages.putOnList(never, always, code);
                else Languages.putOnList(always, never, code);
                break;
            case "trRemove": {
                String b = Languages.base(code);
                List<String> l = "never".equals(list) ? never : always;
                for (int i = l.size() - 1; i >= 0; i--) if (Languages.base(l.get(i)).equals(b)) l.remove(i);
                break;
            }
            case "trTarget": {
                String c = Languages.cleanCode(code);
                put(s, "translate_target", c == null ? "" : c);
                break;
            }
            default:
                return false;
        }
        put(s, "languages", toArray(langs));
        put(s, "translate_always", toArray(always));
        put(s, "translate_never", toArray(never));
        return true;
    }

    // ------------------------------------------------------------ add-ons: sites where they are paused

    private static boolean contains(JSONArray a, String v) {
        for (int i = 0; i < a.length(); i++) {
            if (v.equals(a.optString(i, null))) return true;
        }
        return false;
    }

    String[] offSites() {
        JSONArray a = arr(settings(), "addon_off_sites");
        String[] out = new String[a.length()];
        for (int i = 0; i < out.length; i++) out[i] = a.optString(i, "");
        return out;
    }

    /** Pauses the add-ons on a site (off = true) or turns them back on (off = false). The name must be clean. */
    void setSite(String host, boolean off) {
        JSONArray old = arr(settings(), "addon_off_sites");
        JSONArray next = new JSONArray();
        for (int i = 0; i < old.length(); i++) {
            String h = old.optString(i, "");
            if (!h.equals(host)) next.put(h);
        }
        if (off && next.length() < 200) next.put(host);
        put(settings(), "addon_off_sites", next);
    }

    /** The menu item: pauses the add-ons on a site, or (when a paused site or its parent covers it) turns them back on. */
    void toggleSite(String host) {
        String[] off = offSites();
        int i = Blocker.pausedAt(off, host);
        if (i >= 0) setSite(off[i], false);
        else setSite(host, true);
    }

    // ------------------------------------------------------------ bookmarks

    boolean isBookmarked(String url) {
        JSONArray a = arr(root, "bookmarks");
        for (int i = 0; i < a.length(); i++) {
            JSONObject b = a.optJSONObject(i);
            if (b != null && url.equals(b.optString("url"))) return true;
        }
        return false;
    }

    void addBookmark(String title, String url) {
        if (isBookmarked(url)) return;
        JSONObject b = new JSONObject();
        put(b, "title", title);
        put(b, "url", url);
        put(arr(root, "bookmarks"), b);
    }

    private static void put(JSONArray a, Object v) {
        a.put(v);
    }

    void removeBookmark(String url) {
        JSONArray old = arr(root, "bookmarks");
        JSONArray kept = new JSONArray();
        for (int i = 0; i < old.length(); i++) {
            JSONObject b = old.optJSONObject(i);
            if (b != null && !url.equals(b.optString("url"))) kept.put(b);
        }
        put(root, "bookmarks", kept);
    }

    // ------------------------------------------------------------ history

    void pushHistory(String url, String title) {
        JSONArray old = arr(root, "history");
        JSONObject first = old.optJSONObject(0);
        if (first != null && url.equals(first.optString("url"))) return;
        JSONArray next = new JSONArray();
        JSONObject item = new JSONObject();
        put(item, "title", title);
        put(item, "url", url);
        put(item, "time", nowHuman());
        next.put(item);
        for (int i = 0; i < old.length() && next.length() < 500; i++) next.put(old.opt(i));
        put(root, "history", next);
    }

    /** Fills in the page title once it is known, if the newest entry is for that address. */
    void setHistoryTitle(String url, String title) {
        if (title == null || title.isEmpty()) return;
        JSONObject first = arr(root, "history").optJSONObject(0);
        if (first != null && url.equals(first.optString("url"))) put(first, "title", title);
    }

    void clearHistory() {
        put(root, "history", new JSONArray());
    }

    // ------------------------------------------------------------ downloads

    void addDownload(String name) {
        JSONArray old = arr(root, "downloads");
        JSONArray next = new JSONArray();
        JSONObject item = new JSONObject();
        put(item, "name", name);
        put(item, "time", nowHuman());
        next.put(item);
        for (int i = 0; i < old.length() && next.length() < 200; i++) next.put(old.opt(i));
        put(root, "downloads", next);
    }


    // ------------------------------------------------------------ backup and restore

    /** The settings this app has. A backup carries only these, and a restore takes only these. */
    private static final String[] BACKUP_FLAGS = {"https_only", "block_trackers", "block_ads", "block_popups",
            "hide_cookie_popups", "dark_pages", "show_home"};

    JSONObject backup() {
        return obj(root, "backup");
    }

    JSONObject updates() {
        return obj(root, "updates");
    }

    String deviceId() {
        return root.optString("device_id", "");
    }

    String deviceName() {
        return root.optString("device_name", "This phone");
    }

    private static String str(JSONObject o, String key) {
        Object v = o.opt(key);
        return v instanceof String ? (String) v : "";
    }

    /** A web address that is safe to keep: http or https, one line, no longer than 2048 characters. Otherwise null. */
    static String cleanUrl(String raw) {
        if (raw == null) return null;
        String u = raw.trim();
        if (u.length() == 0 || u.length() > 2048) return null;
        String lower = u.toLowerCase(Locale.ROOT);
        if (!lower.startsWith("http://") && !lower.startsWith("https://")) return null;
        for (int i = 0; i < u.length(); i++) {
            char c = u.charAt(i);
            if (c <= ' ' || c == 0x7f) return null;
        }
        return u;
    }

    JSONArray bookmarksCopy() {
        JSONArray out = new JSONArray();
        JSONArray a = arr(root, "bookmarks");
        for (int i = 0; i < a.length(); i++) {
            JSONObject b = a.optJSONObject(i);
            if (b == null) continue;
            JSONObject c = new JSONObject();
            put(c, "title", str(b, "title"));
            put(c, "url", str(b, "url"));
            out.put(c);
        }
        return out;
    }

    JSONArray historyCopy() {
        JSONArray out = new JSONArray();
        JSONArray a = arr(root, "history");
        for (int i = 0; i < a.length(); i++) {
            JSONObject h = a.optJSONObject(i);
            if (h == null) continue;
            JSONObject c = new JSONObject();
            put(c, "title", str(h, "title"));
            put(c, "url", str(h, "url"));
            put(c, "time", str(h, "time"));
            out.put(c);
        }
        return out;
    }

    /** The settings for a backup, in the shape the computer versions read (they fill in whatever is missing). */
    JSONObject backupSettings() {
        JSONObject s = settings();
        JSONObject out = new JSONObject();
        for (String k : BACKUP_FLAGS) put(out, k, s.optBoolean(k, false));
        put(out, "theme", s.optString("theme", "System"));
        put(out, "engine", s.optString("engine", "Google"));
        put(out, "home_url", str(s, "home_url"));
        put(out, "page_zoom", zoom());
        JSONArray off = new JSONArray();
        for (String h : offSites()) off.put(h);
        put(out, "addon_off_sites", off);
        put(out, "version", SETTINGS_VERSION);
        return out;
    }

    /** Takes bookmarks from a backup. Returns how many were new. */
    int restoreBookmarks(JSONArray in) {
        int added = 0;
        JSONArray mine = arr(root, "bookmarks");
        for (int i = 0; i < in.length() && i < 5000 && mine.length() < 5000; i++) {
            JSONObject b = in.optJSONObject(i);
            if (b == null) continue;
            String url = cleanUrl(str(b, "url"));
            if (url == null || Pages.isInternal(url) || isBookmarked(url)) continue;
            String title = OneDrive.oneLine(str(b, "title"), 200);
            addBookmark(title.isEmpty() ? url : title, url);
            added++;
        }
        return added;
    }

    /** Adds history from a backup after what is here, up to 500 entries. */
    void restoreHistory(JSONArray in) {
        JSONArray mine = arr(root, "history");
        for (int i = 0; i < in.length() && i < 1000 && mine.length() < 500; i++) {
            JSONObject h = in.optJSONObject(i);
            if (h == null) continue;
            String url = cleanUrl(str(h, "url"));
            if (url == null || Pages.isInternal(url)) continue;
            boolean known = false;
            for (int j = 0; j < mine.length() && !known; j++) {
                JSONObject m = mine.optJSONObject(j);
                known = m != null && url.equals(m.optString("url"));
            }
            if (known) continue;
            JSONObject item = new JSONObject();
            put(item, "title", OneDrive.oneLine(str(h, "title"), 200));
            put(item, "url", url);
            put(item, "time", OneDrive.oneLine(str(h, "time"), 40));
            mine.put(item);
        }
    }

    /**
     * Takes settings from a backup, but only the ones this app has and only values that make sense. Anything that belongs
     * to another device (a proxy, a download folder, the computer's toolbar layout) is left alone.
     */
    void restoreSettings(JSONObject in) {
        JSONObject s = settings();
        for (String k : BACKUP_FLAGS) {
            if (in.opt(k) instanceof Boolean) put(s, k, in.opt(k));
        }
        String theme = str(in, "theme");
        if (theme.equals("System") || theme.equals("Light") || theme.equals("Dark")) put(s, "theme", theme);
        String engine = str(in, "engine");
        if (engine.equals("Google") || engine.equals("DuckDuckGo") || engine.equals("Bing") || engine.equals("Ecosia")) {
            put(s, "engine", engine);
        }
        if (in.opt("home_url") instanceof String) {
            String home = str(in, "home_url").trim();
            if (home.isEmpty() || cleanUrl(home) != null) put(s, "home_url", home);
        }
        if (in.opt("page_zoom") instanceof Number) {
            put(s, "page_zoom", Math.max(25, Math.min(300, ((Number) in.opt("page_zoom")).intValue())));
        }
        JSONArray off = in.optJSONArray("addon_off_sites");
        if (off != null) {
            JSONArray cleaned = new JSONArray();
            for (int i = 0; i < off.length() && cleaned.length() < 200; i++) {
                Object v = off.opt(i);
                String h = v instanceof String ? Blocker.cleanSite((String) v) : null;
                if (h != null && !contains(cleaned, h)) cleaned.put(h);
            }
            put(s, "addon_off_sites", cleaned);
        }
    }

    // ------------------------------------------------------------ open tabs

    void saveTabs(JSONArray urls, int active) {
        put(root, "restore_tabs", urls);
        put(root, "restore_active", active);
    }

    JSONArray savedTabs() {
        return arr(root, "restore_tabs");
    }

    int savedActive() {
        return root.optInt("restore_active", 0);
    }

    /**
     * Tab groups: the groups themselves ({id, name, color}) and, for each saved tab in the same order as saveTabs,
     * the number of the group it is in (0 for none).
     */
    void saveGroups(JSONArray groups, JSONArray tabGroups) {
        put(root, "restore_groups", groups);
        put(root, "restore_tab_groups", tabGroups);
    }

    JSONArray savedGroups() {
        return arr(root, "restore_groups");
    }

    JSONArray savedTabGroups() {
        return arr(root, "restore_tab_groups");
    }
}
