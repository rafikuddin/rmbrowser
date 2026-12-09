package app.rmbrowser;

import android.content.Context;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The block list (ui/blocklist.txt, the same file the desktop program uses) and the rule for using it.
 * A request that matches is answered with an empty "blocked" reply, so the ad or tracker never loads.
 * The matching rule is the same as in ui/addons.js.
 */
final class Blocker {
    private final Set<String> ads = new HashSet<>();
    private final Set<String> trackers = new HashSet<>();
    private final List<String[]> adPaths = new ArrayList<>();
    private final List<String[]> trackerPaths = new ArrayList<>();
    /** The text of the list, handed to the page script as it is. */
    final String raw;

    Blocker(String text) {
        raw = text == null ? "" : text;
        String section = "ads";
        for (String line : raw.split("\r?\n")) {
            String ln = line.trim();
            if (ln.isEmpty() || ln.charAt(0) == '#') continue;
            if (ln.charAt(0) == '[') {
                section = ln.substring(1, Math.max(1, ln.length() - 1)).toLowerCase(Locale.ROOT);
                continue;
            }
            boolean tracker = section.equals("trackers");
            int slash = ln.indexOf('/');
            if (slash < 0) {
                (tracker ? trackers : ads).add(ln.toLowerCase(Locale.ROOT));
            } else {
                (tracker ? trackerPaths : adPaths).add(new String[]{ln.substring(0, slash).toLowerCase(Locale.ROOT), ln.substring(slash)});
            }
        }
    }

    /** Reads blocklist.txt from the app. A missing file means nothing is blocked. */
    static Blocker load(Context ctx) {
        return new Blocker(readAsset(ctx, "blocklist.txt"));
    }

    static String readAsset(Context ctx, String name) {
        try (InputStream in = ctx.getAssets().open(name)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        } catch (IOException | RuntimeException e) {
            return "";
        }
    }

    private static boolean suffixHit(Set<String> set, String host) {
        String h = host;
        while (true) {
            if (set.contains(h)) return true;
            int i = h.indexOf('.');
            if (i < 0) return false;
            h = h.substring(i + 1);
        }
    }

    private static boolean pathHit(List<String[]> rules, String host, String path) {
        for (String[] r : rules) {
            if (!host.equals(r[0]) && !host.endsWith("." + r[0])) continue;
            String pre = r[1].endsWith("/") ? r[1] : r[1] + "/";
            if (path.equals(r[1]) || path.startsWith(pre)) return true;
        }
        return false;
    }

    /**
     * True when a request for this host and path should be blocked. pageHost is the site of the page that
     * asked: things from the page's own site are never blocked by host, only by the address rules.
     */
    boolean blocks(String host, String path, String pageHost, boolean adsOn, boolean trackersOn) {
        if (host == null || host.isEmpty() || !(adsOn || trackersOn)) return false;
        String h = host.toLowerCase(Locale.ROOT);
        String ph = pageHost == null ? "" : pageHost;
        String p = path == null ? "" : path;
        boolean third = !(h.equals(ph) || h.endsWith("." + ph) || ph.endsWith("." + h));
        if (adsOn && ((third && suffixHit(ads, h)) || pathHit(adPaths, h, p))) return true;
        return trackersOn && ((third && suffixHit(trackers, h)) || pathHit(trackerPaths, h, p));
    }

    /** A site name as the add-ons use it: lower case, no "www.", only letters, digits, dots and dashes. */
    static String cleanSite(String raw) {
        if (raw == null) return null;
        String h = raw.trim();
        while (h.endsWith(".")) h = h.substring(0, h.length() - 1);
        h = h.toLowerCase(Locale.ROOT);
        if (h.startsWith("www.")) h = h.substring(4);
        if (h.isEmpty() || h.length() > 253 || h.startsWith(".") || h.startsWith("-")) return null;
        for (int i = 0; i < h.length(); i++) {
            char c = h.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '.' || c == '-';
            if (!ok) return null;
        }
        return h;
    }

    /** True when the add-ons are paused for this site: it is in the list, or a parent such as example.com is. */
    static boolean pausedFor(String[] off, String host) {
        return pausedAt(off, host) >= 0;
    }

    static int pausedAt(String[] off, String host) {
        if (off == null || host == null) return -1;
        for (int i = 0; i < off.length; i++) {
            if (host.equals(off[i]) || host.endsWith("." + off[i])) return i;
        }
        return -1;
    }
}
