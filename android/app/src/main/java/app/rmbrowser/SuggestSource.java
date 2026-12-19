package app.rmbrowser;

import java.io.UnsupportedEncodingException;
import java.net.URLEncoder;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The search engine's own suggestions for what is typed. Only the four engines of Settings, Search engine, and only their
 * suggestion addresses over https. No Android classes, so a computer can test it; the network call is behind {@link Fetcher}.
 */
final class SuggestSource {
    private SuggestSource() {}

    interface Fetcher {
        String get(String url) throws Exception;
    }

    /** What is kept of an answer. */
    static final int MAX_ANSWERS = 8;
    static final int MAX_LENGTH = 100;

    private static final String GOOGLE = "https://suggestqueries.google.com/complete/search?";
    private static final String BING = "https://api.bing.com/osjson.aspx?";
    private static final String ECOSIA = "https://ac.ecosia.org/autocomplete?";
    private static final String DUCK = "https://ac.duckduckgo.com/ac/?";

    /** The address to ask for this engine ("Google", "DuckDuckGo", "Bing", "Ecosia"; anything else is Google, like the search itself), or null. */
    static String url(String engine, String typed) {
        String q = typed == null ? "" : typed.trim();
        if (q.isEmpty()) return null;
        String e;
        try {
            e = URLEncoder.encode(q, "UTF-8");
        } catch (UnsupportedEncodingException x) {
            return null;
        }
        if ("Bing".equals(engine)) return BING + "query=" + e;
        if ("Ecosia".equals(engine)) return ECOSIA + "q=" + e + "&type=list";
        if ("DuckDuckGo".equals(engine)) return DUCK + "q=" + e + "&type=list";
        return GOOGLE + "client=firefox&q=" + e;
    }

    /** True only for the suggestion addresses above. The real fetcher checks this again before it connects. */
    static boolean allowed(String url) {
        return url != null && (url.startsWith(GOOGLE) || url.startsWith(BING) || url.startsWith(ECOSIA) || url.startsWith(DUCK));
    }

    /**
     * Reads an answer in the OpenSearch suggestion shape, ["what was typed", ["suggestion", ...], ...]. Anything else gives an empty list.
     * Suggestions are trimmed, not repeated, not the typed text itself, at most {@link #MAX_LENGTH} characters, without control characters.
     */
    static List<String> parse(String body, String typed) {
        List<String> out = new ArrayList<>();
        Object v = MiniJson.parse(body);
        if (!(v instanceof List)) return out;
        List<?> top = (List<?>) v;
        if (top.size() < 2 || !(top.get(1) instanceof List)) return out;
        String q = typed == null ? "" : typed.trim().toLowerCase(Locale.ROOT);
        Set<String> seen = new HashSet<>();
        seen.add(q);
        for (Object o : (List<?>) top.get(1)) {
            if (out.size() >= MAX_ANSWERS) break;
            if (!(o instanceof String)) continue;
            String t = ((String) o).trim();
            if (t.isEmpty() || t.length() > MAX_LENGTH || hasControl(t)) continue;
            if (seen.add(t.toLowerCase(Locale.ROOT))) out.add(t);
        }
        return out;
    }

    private static boolean hasControl(String s) {
        for (int i = 0; i < s.length(); i++) if (Character.isISOControl(s.charAt(i))) return true;
        return false;
    }

    /** Asks the engine. Never throws: any failure is an empty list (the list then shows only what is on the phone). */
    static List<String> fetch(Fetcher fetcher, String engine, String typed) {
        try {
            String url = url(engine, typed);
            if (url == null || !allowed(url)) return new ArrayList<>();
            return parse(fetcher.get(url), typed);
        } catch (Exception | StackOverflowError e) {
            return new ArrayList<>();
        }
    }
}
