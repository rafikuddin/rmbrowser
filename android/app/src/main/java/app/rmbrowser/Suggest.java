package app.rmbrowser;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The rules behind the list under the address bar (like Chrome's): sites from the bookmarks and history that match what was typed,
 * a completion for the box ("jugan" becomes "jugantor.com", with the added part selected), the line "search for what I typed" and the
 * engine's own suggestions. No Android classes besides org.json, so a computer can test it.
 */
final class Suggest {
    private Suggest() {}

    static final int SITE = 0, SEARCH = 1, RECENT = 2;
    /** How many rows of each kind are shown (a site that is typed or completed comes first and is extra). */
    static final int MAX_NAV = 3, MAX_NET = 4;
    /** How many recent searches the empty address bar lists. */
    static final int MAX_RECENT = 8;
    static final int MAX_TYPED = 100;
    /** A search longer than this is not listed again (it was probably a pasted text). */
    static final int MAX_RECENT_CHARS = 120;

    /** A page the person has been to or saved. */
    static final class Page {
        final String url, title, key;
        int visits;
        boolean bookmark;
        int age; // 0 = the newest history entry

        Page(String url, String title, String key, int age) {
            this.url = url;
            this.title = title == null ? "" : title;
            this.key = key;
            this.age = age;
        }
    }

    /** One line of the list. */
    static final class Row {
        final int kind;
        /** What goes in the address bar when the arrow is tapped (a site without https://, or the words). */
        final String text;
        /** A page's title (a site row only; may be empty). */
        final String title;
        /** What is opened when the row is tapped: for a site what Pages.resolve takes, for a search the words. */
        final String go;
        final boolean bookmark;

        Row(int kind, String text, String title, String go, boolean bookmark) {
            this.kind = kind;
            this.text = text;
            this.title = title == null ? "" : title;
            this.go = go;
            this.bookmark = bookmark;
        }

        /** True for a line that searches for words (typed, suggested by the engine or searched before), false for a site. */
        boolean searches() {
            return kind != SITE;
        }
    }

    static final class Result {
        final List<Row> rows;
        /** The whole text for the box with the completion added, or null when nothing is completed. */
        final String inline;

        Result(List<Row> rows, String inline) {
            this.rows = rows;
            this.inline = inline;
        }
    }

    // ------------------------------------------------------------ addresses

    /** An address the way it is shown and compared: no https://, no www., no #part, no closing slash. */
    static String strip(String url) {
        String s = url == null ? "" : url.trim();
        String l = s.toLowerCase(Locale.ROOT);
        if (l.startsWith("https://")) s = s.substring(8);
        else if (l.startsWith("http://")) s = s.substring(7);
        if (s.toLowerCase(Locale.ROOT).startsWith("www.")) s = s.substring(4);
        int hash = s.indexOf('#');
        if (hash >= 0) s = s.substring(0, hash);
        while (s.endsWith("/")) s = s.substring(0, s.length() - 1);
        return s;
    }

    /** What typed text is left once the front that does not matter (https://, www.) is taken off. */
    private static String front(String typed) {
        String s = typed;
        String l = s.toLowerCase(Locale.ROOT);
        if (l.startsWith("https://")) s = s.substring(8);
        else if (l.startsWith("http://")) s = s.substring(7);
        if (s.toLowerCase(Locale.ROOT).startsWith("www.")) s = s.substring(4);
        return s;
    }

    static String hostOf(String stripped) {
        int i = stripped.length();
        for (int k = 0; k < stripped.length(); k++) {
            char c = stripped.charAt(k);
            if (c == '/' || c == '?') {
                i = k;
                break;
            }
        }
        return stripped.substring(0, i);
    }

    private static String cutQuery(String stripped) {
        int q = stripped.indexOf('?');
        return q < 0 ? stripped : stripped.substring(0, q);
    }

    /** The same test Pages.resolve uses to tell an address from words to search for (plus about: pages). */
    static boolean looksLikeUrl(String text) {
        String t = text == null ? "" : text.trim();
        if (t.isEmpty()) return false;
        if (t.startsWith("about:") || t.startsWith("http://") || t.startsWith("https://")) return true;
        return t.indexOf(' ') < 0 && t.indexOf('.') >= 0 && !t.endsWith(".");
    }

    // ------------------------------------------------------------ the pages that can match

    /** Bookmarks and history (newest first) as one list of distinct pages. Only http and https pages, never the app's own. */
    static List<Page> pages(JSONArray bookmarks, JSONArray history) {
        Map<String, Page> map = new LinkedHashMap<>();
        if (history != null) {
            for (int i = 0; i < history.length(); i++) {
                JSONObject h = history.optJSONObject(i);
                if (h == null) continue;
                Page p = add(map, h.optString("url", ""), h.optString("title", ""), i);
                if (p != null) p.visits++;
            }
        }
        if (bookmarks != null) {
            for (int i = 0; i < bookmarks.length(); i++) {
                JSONObject b = bookmarks.optJSONObject(i);
                if (b == null) continue;
                Page p = add(map, b.optString("url", ""), b.optString("title", ""), Integer.MAX_VALUE / 2);
                if (p != null) p.bookmark = true;
            }
        }
        return new ArrayList<>(map.values());
    }

    private static Page add(Map<String, Page> map, String url, String title, int age) {
        String u = url == null ? "" : url.trim();
        String l = u.toLowerCase(Locale.ROOT);
        if (!(l.startsWith("https://") || l.startsWith("http://"))) return null;
        String key = strip(u).toLowerCase(Locale.ROOT);
        if (key.isEmpty() || hostOf(key).startsWith("app.localhost")) return null;
        Page p = map.get(key);
        if (p == null) {
            p = new Page(u, title, key, age);
            map.put(key, p);
        } else {
            if (age < p.age) p.age = age;
            if (p.title.isEmpty() && title != null && !title.isEmpty()) {
                Page q = new Page(p.url, title, key, p.age);
                q.visits = p.visits;
                q.bookmark = p.bookmark;
                map.put(key, q);
                p = q;
            }
        }
        return p;
    }

    // ------------------------------------------------------------ matching

    private static boolean wordStarts(String text, String prefix) {
        int i = 0, n = text.length();
        while (i < n) {
            while (i < n && !Character.isLetterOrDigit(text.charAt(i))) i++;
            if (text.startsWith(prefix, i)) return true;
            while (i < n && Character.isLetterOrDigit(text.charAt(i))) i++;
        }
        return false;
    }

    /** 0 = no match. A typed beginning of the address beats the beginning of the title, which beats a word further on. */
    private static int score(Page p, String qs, String[] words) {
        String path = cutQuery(p.key);
        String title = p.title.toLowerCase(Locale.ROOT);
        if (words.length == 1) {
            String w = words[0];
            if (!qs.isEmpty() && p.key.startsWith(qs)) return 100;
            if (title.startsWith(w)) return 70;
            if (wordStarts(title, w)) return 50;
            if (wordStarts(path, w)) return 40;
            return 0;
        }
        for (String w : words) {
            if (!wordStarts(title, w) && !wordStarts(path, w)) return 0;
        }
        return 45;
    }

    private static String[] words(String q) {
        String[] raw = q.toLowerCase(Locale.ROOT).trim().split("\\s+");
        List<String> out = new ArrayList<>();
        for (String w : raw) if (!w.isEmpty()) out.add(w);
        return out.toArray(new String[0]);
    }

    /** The pages that match what was typed, best first. */
    static List<Page> rank(String typed, List<Page> pages) {
        String q = typed == null ? "" : typed.trim();
        if (q.isEmpty()) return new ArrayList<>();
        final String qs = strip(front(q).toLowerCase(Locale.ROOT));
        String[] w = words(q);
        if (w.length == 1 && qs.isEmpty()) return new ArrayList<>(); // only "https://" or "www." so far
        final Map<Page, Integer> scores = new LinkedHashMap<>();
        for (Page p : pages) {
            int s = score(p, qs, w);
            if (s > 0) scores.put(p, s);
        }
        List<Page> out = new ArrayList<>(scores.keySet());
        Collections.sort(out, new Comparator<Page>() {
            @Override
            public int compare(Page a, Page b) {
                int c = Integer.compare(scores.get(b), scores.get(a));
                if (c != 0) return c;
                c = Boolean.compare(b.bookmark, a.bookmark);
                if (c != 0) return c;
                c = Integer.compare(b.visits, a.visits);
                if (c != 0) return c;
                return Integer.compare(a.age, b.age);
            }
        });
        return out;
    }

    // ------------------------------------------------------------ completing the box

    /**
     * The typed text with a completion added ("jugan" gives "jugantor.com"), or null. A site's name is completed from the sites visited most
     * (bookmarks first); once a slash is typed, from the addresses of its pages. Nothing is completed for words with a space.
     */
    static String inline(String typed, List<Page> pages) {
        if (typed == null || typed.isEmpty() || typed.trim().length() != typed.length()) return null;
        for (int i = 0; i < typed.length(); i++) if (Character.isWhitespace(typed.charAt(i))) return null;
        String rem = front(typed).toLowerCase(Locale.ROOT);
        if (rem.isEmpty()) return null;
        String raw = front(typed);
        if (rem.indexOf('/') < 0 && rem.indexOf('?') < 0) {
            Map<String, int[]> hosts = new LinkedHashMap<>(); // host -> {bookmark, visits, newest age}
            for (Page p : pages) {
                String h = hostOf(p.key);
                int[] v = hosts.get(h);
                if (v == null) {
                    v = new int[] {0, 0, Integer.MAX_VALUE};
                    hosts.put(h, v);
                }
                if (p.bookmark) v[0] = 1;
                v[1] += p.visits;
                v[2] = Math.min(v[2], p.age);
            }
            String best = null;
            int[] bv = null;
            for (Map.Entry<String, int[]> e : hosts.entrySet()) {
                String h = e.getKey();
                if (!h.startsWith(rem) || h.length() <= rem.length()) continue;
                int[] v = e.getValue();
                if (best == null || better(v, h, bv, best)) {
                    best = h;
                    bv = v;
                }
            }
            return best == null ? null : typed + best.substring(rem.length());
        }
        Page best = null;
        for (Page p : pages) {
            if (!p.key.startsWith(rem) || p.key.length() <= rem.length()) continue;
            if (best == null || p.bookmark && !best.bookmark || p.bookmark == best.bookmark && (p.visits > best.visits
                    || p.visits == best.visits && p.age < best.age)) best = p;
        }
        return best == null ? null : typed + best.key.substring(rem.length());
    }

    private static boolean better(int[] v, String h, int[] bv, String best) {
        if (v[0] != bv[0]) return v[0] > bv[0];
        if (v[1] != bv[1]) return v[1] > bv[1];
        if (v[2] != bv[2]) return v[2] < bv[2];
        return h.length() < best.length();
    }

    // ------------------------------------------------------------ the list

    /**
     * The rows for what is typed. Order: the site that is typed or completed, matching pages, the line that searches for what was typed,
     * then the engine's suggestions (without repeats). {@code net} may be empty or stale; it is only the engine's part.
     */
    static Result build(String typed, List<Page> pages, List<String> net, boolean inlineOk) {
        List<Row> rows = new ArrayList<>();
        String q = typed == null ? "" : typed.trim();
        if (q.isEmpty()) return new Result(rows, null);
        String inline = inlineOk ? inline(typed, pages) : null;
        String firstKey = null;
        if (inline != null) {
            String host = hostOf(strip(inline).toLowerCase(Locale.ROOT));
            Page best = null;
            for (Page p : pages) {
                if (!hostOf(p.key).equals(host)) continue;
                if (best == null || p.key.length() < best.key.length() && !best.bookmark) best = p;
            }
            String t = strip(inline).toLowerCase(Locale.ROOT);
            // the page of that exact address if there is one, else the shortest page of the site
            for (Page p : pages) if (p.key.equals(t)) best = p;
            rows.add(new Row(SITE, inline, best == null ? "" : best.title, inline, best != null && best.bookmark));
            firstKey = strip(inline).toLowerCase(Locale.ROOT);
        } else if (looksLikeUrl(q)) {
            rows.add(new Row(SITE, q, "", q, false));
            firstKey = strip(q).toLowerCase(Locale.ROOT);
        }
        int n = 0;
        for (Page p : rank(typed, pages)) {
            if (n >= MAX_NAV) break;
            if (p.key.equals(firstKey)) continue;
            rows.add(new Row(SITE, strip(p.url), p.title, p.url, p.bookmark));
            n++;
        }
        rows.add(new Row(SEARCH, q, "", q, false));
        Set<String> seen = new HashSet<>();
        seen.add(q.toLowerCase(Locale.ROOT));
        int m = 0;
        if (net != null) {
            for (String s : net) {
                if (m >= MAX_NET) break;
                if (s == null) continue;
                String t = s.trim();
                if (t.isEmpty() || !seen.add(t.toLowerCase(Locale.ROOT))) continue;
                rows.add(new Row(SEARCH, t, "", t, false));
                m++;
            }
        }
        return new Result(rows, inline);
    }

    // ------------------------------------------------------------ recent searches (the empty address bar)

    /**
     * What the person searched for before, newest first and without repeats, read from the addresses of the search result pages in the
     * history (Google, Bing, DuckDuckGo and Ecosia). Nothing is stored for this: private tabs leave no history, so they leave no searches.
     */
    static List<String> recentSearches(JSONArray history, int max) {
        List<String> out = new ArrayList<>();
        if (history == null || max <= 0) return out;
        Set<String> seen = new HashSet<>();
        for (int i = 0; i < history.length() && out.size() < max; i++) {
            JSONObject h = history.optJSONObject(i);
            if (h == null) continue;
            String q = searchOf(h.optString("url", ""));
            if (q != null && seen.add(q.toLowerCase(Locale.ROOT))) out.add(q);
        }
        return out;
    }

    /** The recent searches as the rows of the empty address bar (at most {@link #MAX_RECENT}). */
    static Result recent(JSONArray history) {
        List<Row> rows = new ArrayList<>();
        for (String q : recentSearches(history, MAX_RECENT)) rows.add(new Row(RECENT, q, "", q, false));
        return new Result(rows, null);
    }

    private static boolean googleHost(String h) {
        if (!h.startsWith("google.")) return false;
        String tld = h.substring(7);
        // google.com, google.de, google.co.uk, google.com.bd
        return tld.equals("com") || tld.matches("[a-z]{2}") || tld.matches("com?\\.[a-z]{2}");
    }

    /** The words searched for when this address is a search result page of one of the four engines, else null. */
    static String searchOf(String url) {
        String u = url == null ? "" : url.trim();
        String l = u.toLowerCase(Locale.ROOT);
        if (!(l.startsWith("https://") || l.startsWith("http://"))) return null;
        String s = strip(u);
        String host = hostOf(s).toLowerCase(Locale.ROOT);
        int colon = host.indexOf(':');
        if (colon >= 0) host = host.substring(0, colon);
        String rest = s.substring(hostOf(s).length());
        int qm = rest.indexOf('?');
        if (qm < 0) return null;
        String path = rest.substring(0, qm);
        String query = rest.substring(qm + 1);
        boolean ok;
        if (googleHost(host)) ok = path.equals("/search");
        else if (host.equals("bing.com") || host.equals("ecosia.org")) ok = path.equals("/search");
        else if (host.equals("duckduckgo.com")) ok = path.isEmpty() || path.equals("/");
        else ok = false;
        if (!ok) return null;
        for (String part : query.split("&")) {
            if (!part.startsWith("q=")) continue;
            String v;
            try {
                v = java.net.URLDecoder.decode(part.substring(2), "UTF-8");
            } catch (Exception e) {
                return null; // a broken %-escape
            }
            StringBuilder b = new StringBuilder();
            for (int i = 0; i < v.length(); i++) {
                char c = v.charAt(i);
                b.append(Character.isWhitespace(c) || Character.isISOControl(c) ? ' ' : c);
            }
            String q = b.toString().replaceAll(" +", " ").trim();
            return q.isEmpty() || q.length() > MAX_RECENT_CHARS ? null : q;
        }
        return null;
    }

    // ------------------------------------------------------------ what may leave the phone

    private static final String[] NEVER = {"about:", "javascript:", "data:", "file:", "view-source:", "content:", "intent:", "blob:", "ftp:"};

    /**
     * Whether what is typed may be sent to the search engine to get suggestions. Not with the switch off, not from a private tab, not for
     * an address, not for very long text and not for long runs of digits (a card number typed in the wrong place).
     */
    static boolean wantsNetwork(String typed, boolean priv, boolean enabled) {
        if (!enabled || priv) return false;
        String q = typed == null ? "" : typed.trim();
        if (q.isEmpty() || q.length() > MAX_TYPED) return false;
        if (looksLikeUrl(q) || q.contains("://") || q.indexOf('/') >= 0 || q.indexOf('@') >= 0) return false;
        String l = q.toLowerCase(Locale.ROOT);
        for (String n : NEVER) if (l.startsWith(n)) return false;
        int digits = 0;
        for (int i = 0; i < q.length(); i++) if (Character.isDigit(q.charAt(i))) digits++;
        return digits < 12;
    }
}
