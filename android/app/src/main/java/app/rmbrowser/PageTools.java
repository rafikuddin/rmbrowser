package app.rmbrowser;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The small rules behind the page rows of the menu (Find in page, Desktop site, Add to Home screen, Listen to this
 * page, Reading mode, Translate). They touch no Android classes, so a computer can test them.
 */
final class PageTools {
    private PageTools() {}

    // ---------------------------------------------------------------- Desktop site

    /**
     * The user agent a site sees when "Desktop site" is on: the phone's own one, but saying it is a Linux computer and
     * not an Android phone ("Mobile" is left out too, as sites look for that word).
     */
    static String desktopAgent(String mobile) {
        if (mobile == null || mobile.isEmpty()) return "";
        String s = mobile.replaceAll("\\(Linux; Android[^)]*\\)", "(X11; Linux x86_64)");
        return s.replace(" Mobile Safari", " Safari");
    }

    /**
     * Run in a page when Desktop site is on: asks for a wide window, as a desktop browser does, even when the page says
     * "width=device-width".
     */
    static final String VIEWPORT_JS = "(function(){try{var m=document.querySelector('meta[name=viewport]');"
            + "if(!m){m=document.createElement('meta');m.name='viewport';"
            + "(document.head||document.documentElement).appendChild(m);}"
            + "if(m.getAttribute('content')!=='width=1024')m.setAttribute('content','width=1024');}catch(e){}})();";

    // ---------------------------------------------------------------- Find in page

    /** "2/7" for the match shown, or "No matches". */
    static String findLabel(int ordinal, int count) {
        if (count <= 0) return "No matches";
        int shown = Math.max(0, Math.min(ordinal, count - 1)) + 1;
        return shown + "/" + count;
    }

    // ---------------------------------------------------------------- Add to Home screen

    private static final int[] SHORTCUT_COLORS = {
        0xFF0B6E5F, 0xFF1A73E8, 0xFFD93025, 0xFF8E24AA, 0xFFF57C00, 0xFF00897B, 0xFF5D4037, 0xFF3949AB,
    };

    /** The same page always gets the same shortcut id, so adding it twice does not make two. */
    static String shortcutId(String url) {
        return "rm-" + Integer.toHexString(String.valueOf(url).hashCode());
    }

    /** The name under the shortcut: the page's title, or its site when the title is empty. */
    static String shortcutLabel(String title, String host) {
        String t = title == null ? "" : title.replaceAll("\\s+", " ").trim();
        if (t.isEmpty()) t = host == null ? "" : host.trim();
        if (t.isEmpty()) t = "RM Browser";
        if (t.length() > 40) {
            int cut = 39;
            if (Character.isHighSurrogate(t.charAt(cut - 1))) cut--;
            t = t.substring(0, cut) + "…";
        }
        return t;
    }

    /** The big letter on the shortcut's picture: the first letter or digit of the name, in capitals. */
    static String shortcutLetter(String label) {
        if (label != null) {
            int i = 0;
            while (i < label.length()) {
                int cp = label.codePointAt(i);
                if (Character.isLetterOrDigit(cp)) return new String(Character.toChars(Character.toUpperCase(cp)));
                i += Character.charCount(cp);
            }
        }
        return "R";
    }

    /** One of a few colours, always the same for the same site. */
    static int shortcutColor(String host) {
        int h = host == null ? 0 : host.hashCode();
        return SHORTCUT_COLORS[(h & 0x7fffffff) % SHORTCUT_COLORS.length];
    }

    // ---------------------------------------------------------------- Listen to this page

    private static final int MAX_LISTEN_CHARS = 200_000;

    /**
     * Cuts the text of a page into pieces for the voice: each at most {@code max} characters, cut at a line end or a
     * sentence end where it can, never empty, and never in the middle of a character. Only the first 200,000
     * characters are used.
     */
    static List<String> chunks(String text, int max) {
        List<String> out = new ArrayList<>();
        if (text == null || max < 20) return out;
        if (text.length() > MAX_LISTEN_CHARS) text = text.substring(0, MAX_LISTEN_CHARS);
        List<String> pieces = new ArrayList<>();
        for (String line : text.split("\\r?\\n")) {
            String s = line.trim();
            while (s.length() > max) {
                int cut = cutPoint(s, max);
                String head = s.substring(0, cut).trim();
                if (!head.isEmpty()) pieces.add(head);
                s = s.substring(cut).trim();
            }
            if (!s.isEmpty()) pieces.add(s);
        }
        StringBuilder cur = new StringBuilder();
        for (String p : pieces) {
            if (cur.length() > 0 && cur.length() + 1 + p.length() > max) {
                out.add(cur.toString());
                cur.setLength(0);
            }
            if (cur.length() > 0) cur.append('\n');
            cur.append(p);
        }
        if (cur.length() > 0) out.add(cur.toString());
        return out;
    }

    /** Where to cut a long line of at most {@code max} characters: after the last sentence end, else the last space, else at max. */
    private static int cutPoint(String s, int max) {
        int best = -1;
        for (int i = max - 1; i >= max / 2; i--) {
            char c = s.charAt(i);
            if (c == '.' || c == '!' || c == '?' || c == '。' || c == '।' || c == '۔' || c == '！' || c == '？') {
                best = i + 1;
                break;
            }
        }
        if (best < 0) {
            for (int i = max - 1; i >= max / 2; i--) {
                if (Character.isWhitespace(s.charAt(i))) {
                    best = i;
                    break;
                }
            }
        }
        if (best < 0) {
            best = max;
            if (Character.isHighSurrogate(s.charAt(best - 1))) best--;
        }
        return Math.max(1, best);
    }

    /** A page's lang ("en", "en_US", "pt-BR") as a language tag, or "" when it is not one the voice could use. */
    static String speechTag(String lang) {
        if (lang == null) return "";
        String t = lang.trim().replace('_', '-');
        if (!t.matches("[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8}){0,3}")) return "";
        return t;
    }

    // ---------------------------------------------------------------- Reading mode and Listen: the page script

    /** The command that runs ui/reader.js in the page. {@code mode} is "show" or "text". */
    static String readerCall(String script, String mode, boolean dark) {
        String m = "text".equals(mode) ? "text" : "show";
        return "(" + script + "\n)(\"" + m + "\"," + (dark ? "true" : "false") + ");";
    }

    /** What the "show" command answered: "on", "off" or "none" (also when it did not answer at all). */
    static String readerAnswer(String evalResult) {
        Object o = MiniJson.parse(evalResult);
        if (o instanceof String) {
            String s = (String) o;
            if (s.equals("on") || s.equals("off")) return s;
        }
        return "none";
    }

    /** What the "text" command answered: {lang, title, text}, or null when there was no article. */
    static String[] readerText(String evalResult) {
        Object o = MiniJson.parse(evalResult);
        if (!(o instanceof String)) return null;
        Object inner = MiniJson.parse((String) o);
        if (!(inner instanceof Map)) return null;
        Map<?, ?> m = (Map<?, ?>) inner;
        Object text = m.get("text");
        if (!(text instanceof String) || ((String) text).trim().isEmpty()) return null;
        Object lang = m.get("lang");
        Object title = m.get("title");
        return new String[] {
            lang instanceof String ? (String) lang : "",
            title instanceof String ? (String) title : "",
            (String) text,
        };
    }

    // ---------------------------------------------------------------- Translate

    /** The entry of the translation list that fits a phone's language tag ("bn-BD" gives "bn"), or null when there is none. */
    static String targetFor(String tag) {
        if (tag == null) return null;
        String t = tag.trim().replace('_', '-');
        if (t.isEmpty()) return null;
        int dash = t.indexOf('-');
        String lang = (dash < 0 ? t : t.substring(0, dash)).toLowerCase(Locale.ROOT);
        switch (lang) {
            case "iw": lang = "he"; break;
            case "in": lang = "id"; break;
            case "nb":
            case "nn": lang = "no"; break;
            case "tl": lang = "fil"; break;
            default: break;
        }
        if (lang.equals("zh")) {
            String up = t.toUpperCase(Locale.ROOT);
            boolean trad = up.contains("-TW") || up.contains("-HK") || up.contains("-MO") || up.contains("HANT");
            return trad ? "zh-TW" : "zh-CN";
        }
        return PageTranslate.known(lang) ? lang : null;
    }

    /** The languages to choose from: the phone's own language first, then the rest in the usual order. */
    static List<String[]> languageList(String deviceTag) {
        String mine = targetFor(deviceTag);
        List<String[]> out = new ArrayList<>();
        if (mine != null) {
            for (String[] t : PageTranslate.TARGETS) if (t[0].equals(mine)) out.add(t);
        }
        for (String[] t : PageTranslate.TARGETS) if (!t[0].equals(mine)) out.add(t);
        return out;
    }
}
