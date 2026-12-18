package app.rmbrowser;

import java.util.ArrayList;
import java.util.List;

/**
 * Languages: the list of preferred languages (what websites are told in JavaScript, and what "translate" leaves alone),
 * the "always" and "never translate" lists, and when to offer a translation. It is the Java twin of the language part of
 * src/translate.rs and uses no Android classes, so a computer can test it.
 */
final class Languages {
    private Languages() {}

    /** The languages the settings page offers: {code, name}. The same list as LANGS in ui/pages.html (a test compares them). */
    static final String[][] LANGS = {
        {"en-US", "English (United States)"},
        {"en-GB", "English (United Kingdom)"},
        {"en-AU", "English (Australia)"},
        {"en-CA", "English (Canada)"},
        {"en-IN", "English (India)"},
        {"en", "English"},
        {"bn", "Bangla"},
        {"hi", "Hindi"},
        {"ur", "Urdu"},
        {"ar", "Arabic"},
        {"fa", "Persian"},
        {"he", "Hebrew"},
        {"tr", "Turkish"},
        {"ru", "Russian"},
        {"uk", "Ukrainian"},
        {"pl", "Polish"},
        {"cs", "Czech"},
        {"sk", "Slovak"},
        {"hu", "Hungarian"},
        {"ro", "Romanian"},
        {"bg", "Bulgarian"},
        {"sr", "Serbian"},
        {"hr", "Croatian"},
        {"sl", "Slovenian"},
        {"el", "Greek"},
        {"de", "German"},
        {"fr", "French"},
        {"fr-CA", "French (Canada)"},
        {"es", "Spanish"},
        {"es-419", "Spanish (Latin America)"},
        {"es-MX", "Spanish (Mexico)"},
        {"pt", "Portuguese"},
        {"pt-BR", "Portuguese (Brazil)"},
        {"pt-PT", "Portuguese (Portugal)"},
        {"it", "Italian"},
        {"nl", "Dutch"},
        {"sv", "Swedish"},
        {"da", "Danish"},
        {"no", "Norwegian"},
        {"fi", "Finnish"},
        {"et", "Estonian"},
        {"lv", "Latvian"},
        {"lt", "Lithuanian"},
        {"is", "Icelandic"},
        {"ga", "Irish"},
        {"cy", "Welsh"},
        {"ca", "Catalan"},
        {"eu", "Basque"},
        {"gl", "Galician"},
        {"id", "Indonesian"},
        {"ms", "Malay"},
        {"fil", "Filipino"},
        {"vi", "Vietnamese"},
        {"th", "Thai"},
        {"km", "Khmer"},
        {"my", "Burmese"},
        {"lo", "Lao"},
        {"zh-CN", "Chinese (Simplified)"},
        {"zh-TW", "Chinese (Traditional)"},
        {"ja", "Japanese"},
        {"ko", "Korean"},
        {"mn", "Mongolian"},
        {"ne", "Nepali"},
        {"mr", "Marathi"},
        {"gu", "Gujarati"},
        {"pa", "Punjabi"},
        {"ta", "Tamil"},
        {"te", "Telugu"},
        {"kn", "Kannada"},
        {"ml", "Malayalam"},
        {"si", "Sinhala"},
        {"as", "Assamese"},
        {"sw", "Swahili"},
        {"am", "Amharic"},
        {"af", "Afrikaans"},
        {"zu", "Zulu"},
        {"kk", "Kazakh"},
        {"uz", "Uzbek"},
        {"az", "Azerbaijani"},
        {"hy", "Armenian"},
        {"ka", "Georgian"},
        {"sq", "Albanian"},
        {"mk", "Macedonian"},
        {"be", "Belarusian"},
        {"ps", "Pashto"},
        {"sd", "Sindhi"},
    };

    /** At most this many preferred languages (and entries in each translate list). */
    static final int MAX_LANGS = 20;

    /** What the page script sends when it has looked at a page ("rmtr:" and a short JSON text). */
    static final String WEB_PREFIX = "rmtr:";

    private static String lowerAscii(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            b.append(c >= 'A' && c <= 'Z' ? (char) (c + 32) : c);
        }
        return b.toString();
    }

    private static String trim(String s) {
        return PasswordRules.trim(s);
    }

    /** The code as this list spells it ("EN-us" becomes "en-US"), or null when the list does not have it. */
    static String cleanCode(String raw) {
        if (raw == null) return null;
        String t = trim(raw).replace('_', '-');
        for (String[] l : LANGS) if (l[0].equalsIgnoreCase(t) && ascii(t)) return l[0];
        return null;
    }

    private static boolean ascii(String s) {
        for (int i = 0; i < s.length(); i++) if (s.charAt(i) > 0x7f) return false;
        return true;
    }

    /** The name to show for a code. A code the list does not have is shown as its base. */
    static String name(String code) {
        String c = cleanCode(code);
        if (c == null) return base(code);
        for (String[] l : LANGS) if (l[0].equals(c)) return l[1];
        return c;
    }

    /**
     * The language Google Translate needs for a language tag: "en-US" is "en", "zh-TW" and "zh-HK" are "zh-TW", "zh" and
     * "zh-CN" are "zh-CN". Empty when the text is not a language tag.
     */
    static String base(String tag) {
        if (tag == null) return "";
        String t = lowerAscii(trim(tag).replace('_', '-'));
        int dash = t.indexOf('-');
        String lang = dash < 0 ? t : t.substring(0, dash);
        if (lang.length() < 2 || lang.length() > 3) return "";
        for (int i = 0; i < lang.length(); i++) if (lang.charAt(i) < 'a' || lang.charAt(i) > 'z') return "";
        switch (lang) {
            case "iw": lang = "he"; break;
            case "in": lang = "id"; break;
            case "nb":
            case "nn": lang = "no"; break;
            case "jw": lang = "jv"; break;
            default: break;
        }
        if (lang.equals("zh")) {
            boolean traditional = false;
            if (dash >= 0) {
                for (String p : t.substring(dash + 1).split("-", -1)) {
                    if (p.equals("tw") || p.equals("hk") || p.equals("mo") || p.equals("hant")) traditional = true;
                }
            }
            return traditional ? "zh-TW" : "zh-CN";
        }
        return lang;
    }

    static List<String> defaultLanguages() {
        List<String> l = new ArrayList<>();
        l.add("en-US");
        l.add("en");
        return l;
    }

    static boolean isDefault(List<String> list) {
        return list.equals(defaultLanguages());
    }

    /** Keeps what the list knows, once each, in order. An empty result becomes the default list. */
    static List<String> cleanLanguages(List<String> list) {
        List<String> out = new ArrayList<>();
        for (String raw : list) {
            String c = cleanCode(raw);
            if (c != null && !out.contains(c)) out.add(c);
        }
        while (out.size() > MAX_LANGS) out.remove(out.size() - 1);
        return out.isEmpty() ? defaultLanguages() : out;
    }

    /** The "always translate" and "never translate" lists: languages without regions, once each. */
    static List<String> cleanList(List<String> list) {
        List<String> out = bases(list);
        while (out.size() > MAX_LANGS) out.remove(out.size() - 1);
        return out;
    }

    /** Adds a language at the end. False when it is not in the list, already there, or the list is full. */
    static boolean addLanguage(List<String> list, String code) {
        String c = cleanCode(code);
        if (c == null || list.contains(c) || list.size() >= MAX_LANGS) return false;
        list.add(c);
        return true;
    }

    private static int indexOfIgnoreCase(List<String> list, String code) {
        String t = trim(code);
        for (int i = 0; i < list.size(); i++) if (list.get(i).equalsIgnoreCase(t)) return i;
        return -1;
    }

    /** Removes a language, but never the last one. False when nothing changed. */
    static boolean removeLanguage(List<String> list, String code) {
        if (list.size() <= 1) return false;
        int before = list.size();
        String t = trim(code);
        for (int i = list.size() - 1; i >= 0; i--) if (list.get(i).equalsIgnoreCase(t)) list.remove(i);
        return list.size() != before;
    }

    /** "top", "up" or "down". False when nothing moved. */
    static boolean moveLanguage(List<String> list, String code, String how) {
        int i = indexOfIgnoreCase(list, code);
        if (i < 0 || how == null) return false;
        switch (how) {
            case "top":
                if (i > 0) {
                    String c = list.remove(i);
                    list.add(0, c);
                    return true;
                }
                return false;
            case "up":
                if (i > 0) {
                    String c = list.get(i);
                    list.set(i, list.get(i - 1));
                    list.set(i - 1, c);
                    return true;
                }
                return false;
            case "down":
                if (i + 1 < list.size()) {
                    String c = list.get(i);
                    list.set(i, list.get(i + 1));
                    list.set(i + 1, c);
                    return true;
                }
                return false;
            default:
                return false;
        }
    }

    /** The languages without regions and without repeats, in order: ["en-US", "en", "bn"] is ["en", "bn"]. */
    static List<String> bases(List<String> list) {
        List<String> out = new ArrayList<>();
        for (String c : list) {
            String b = base(c);
            if (!b.isEmpty() && !out.contains(b)) out.add(b);
        }
        return out;
    }

    /** The language pages are translated into: the one the person chose, else the first preferred language, else English. */
    static String target(String chosen, List<String> preferred) {
        String c = cleanCode(chosen);
        if (c != null) return base(c);
        String first = preferred.isEmpty() ? "" : base(preferred.get(0));
        return first.isEmpty() ? "en" : first;
    }

    // ---------------------------------------------------------------- what the page script saw

    private static boolean in(String v, String... options) {
        for (String o : options) if (o.equals(v)) return true;
        return false;
    }

    /**
     * The language of a page, from its lang tag and the script most of its text is in ("bengali", "han", "latin", ...).
     * A tag that does not fit the script is not believed: a page full of Bangla letters is not English because it says so.
     * Null when nothing can be said.
     */
    static String pageLanguage(String tag, String script) {
        String tagBase = base(tag);
        if (in(tagBase, "und", "zxx", "mul")) tagBase = "";
        String[] family;
        String def;
        switch (script == null ? "" : script) {
            case "bengali": family = new String[] {"bn", "as"}; def = "bn"; break;
            case "devanagari": family = new String[] {"hi", "mr", "ne", "sa"}; def = "hi"; break;
            case "arabic": family = new String[] {"ar", "fa", "ur", "ps", "sd", "ug"}; def = "ar"; break;
            case "cyrillic": family = new String[] {"ru", "uk", "bg", "sr", "be", "kk", "mk", "mn", "ky", "tg"}; def = "ru"; break;
            case "greek": family = new String[] {"el"}; def = "el"; break;
            case "hebrew": family = new String[] {"he", "yi"}; def = "he"; break;
            case "thai": family = new String[] {"th"}; def = "th"; break;
            case "japanese": family = new String[] {"ja"}; def = "ja"; break;
            case "hangul": family = new String[] {"ko"}; def = "ko"; break;
            case "han": family = new String[] {"zh-CN", "zh-TW"}; def = "zh-CN"; break;
            case "tamil": family = new String[] {"ta"}; def = "ta"; break;
            case "telugu": family = new String[] {"te"}; def = "te"; break;
            case "kannada": family = new String[] {"kn"}; def = "kn"; break;
            case "malayalam": family = new String[] {"ml"}; def = "ml"; break;
            case "gujarati": family = new String[] {"gu"}; def = "gu"; break;
            case "gurmukhi": family = new String[] {"pa"}; def = "pa"; break;
            case "sinhala": family = new String[] {"si"}; def = "si"; break;
            default: family = new String[0]; def = ""; break;
        }
        if (!def.isEmpty()) return in(tagBase, family) ? tagBase : def;
        // Latin letters (or too little text to tell): the tag is all there is.
        return tagBase.isEmpty() ? null : tagBase;
    }

    static final int NOTHING = 0, OFFER = 1, AUTO = 2;

    /**
     * NOTHING when the page is in a language the person reads (or is the target, or was put on the "never" list),
     * AUTO when it is on the "always" list, otherwise OFFER.
     */
    static int decide(String page, List<String> preferred, String target, List<String> always, List<String> never) {
        String p = base(page);
        if (p.isEmpty() || p.equals(base(target)) || bases(preferred).contains(p)) return NOTHING;
        for (String c : always) if (base(c).equals(p)) return AUTO;
        for (String c : never) if (base(c).equals(p)) return NOTHING;
        return OFFER;
    }

    /**
     * What to do with what ui/lang.js saw on a page (a JSON text with the lang tag and the script most of the text is in).
     * Null for nothing. Otherwise {"offer" or "auto", the language of the page, the language to translate into}.
     * A private tab sends nothing to Google by itself, a tab in the background is not interrupted, and only pages on the
     * public web are translated.
     */
    static String[] pageSeen(String json, boolean useTranslate, boolean priv, boolean active, String url,
                             List<String> preferred, String chosen, List<String> always, List<String> never) {
        if (!useTranslate || priv || !active || !canTranslate(url)) return null;
        Object parsed = MiniJson.parse(json);
        if (!(parsed instanceof java.util.Map)) return null;
        java.util.Map<?, ?> m = (java.util.Map<?, ?>) parsed;
        Object tag = m.get("tag"), script = m.get("script");
        String lang = pageLanguage(tag instanceof String ? (String) tag : "", script instanceof String ? (String) script : "");
        if (lang == null) return null;
        String target = target(chosen, preferred);
        switch (decide(lang, preferred, target, always, never)) {
            case AUTO: return new String[] {"auto", lang, target};
            case OFFER: return new String[] {"offer", lang, target};
            default: return null;
        }
    }

    /** Puts a language on the "always" or the "never" list and takes it off the other one. */
    static boolean putOnList(List<String> list, List<String> other, String code) {
        String b = base(code);
        if (b.isEmpty() || list.size() >= MAX_LANGS) return false;
        for (int i = other.size() - 1; i >= 0; i--) if (base(other.get(i)).equals(b)) other.remove(i);
        boolean there = false;
        for (String c : list) if (base(c).equals(b)) there = true;
        if (!there) list.add(b);
        return true;
    }

    // ---------------------------------------------------------------- which pages may be translated

    /** scheme://host (and the port, when there is one) of a web address, to tell which site a message came from. */
    static String originOf(String url) {
        if (url == null) return null;
        for (int i = 0; i < url.length(); i++) {
            char c = url.charAt(i);
            if (c > 0x7f || c <= ' ' || c == 0x7f) return null;
        }
        String lower = lowerAscii(url);
        String scheme, after;
        if (lower.startsWith("https://")) {
            scheme = "https";
            after = lower.substring(8);
        } else if (lower.startsWith("http://")) {
            scheme = "http";
            after = lower.substring(7);
        } else {
            return null;
        }
        int end = after.length();
        for (int i = 0; i < after.length(); i++) {
            char c = after.charAt(i);
            if (c == '/' || c == '?' || c == '#') {
                end = i;
                break;
            }
        }
        String authority = after.substring(0, end);
        if (authority.isEmpty() || authority.indexOf('@') >= 0) return null;
        return scheme + "://" + authority;
    }

    private static String hostOf(String url) {
        String origin = originOf(url);
        if (origin == null) return null;
        String after = origin.substring(origin.indexOf("://") + 3);
        if (after.indexOf('[') >= 0 || after.indexOf(']') >= 0) return null;
        int colon = after.lastIndexOf(':');
        if (colon < 0) return after;
        String port = after.substring(colon + 1);
        if (port.isEmpty()) return null;
        for (int i = 0; i < port.length(); i++) if (port.charAt(i) < '0' || port.charAt(i) > '9') return null;
        return after.substring(0, colon);
    }

    private static boolean publicHost(String host) {
        if (host.length() > 200 || host.indexOf('.') < 0) return false;
        for (int i = 0; i < host.length(); i++) {
            char c = host.charAt(i);
            if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-' || c == '.')) return false;
        }
        String[] labels = host.split("\\.", -1);
        for (String l : labels) {
            if (l.isEmpty() || l.startsWith("-") || l.endsWith("-") || l.length() > 63) return false;
        }
        // The last label is a name: a number there means an IP address.
        String tld = labels[labels.length - 1];
        boolean nameLike = tld.startsWith("xn--");
        if (!nameLike && tld.length() >= 2) {
            nameLike = true;
            for (int i = 0; i < tld.length(); i++) if (tld.charAt(i) < 'a' || tld.charAt(i) > 'z') nameLike = false;
        }
        if (!nameLike) return false;
        // The text of a page on a private network is not sent to Google; "goog" is where old translated pages live.
        return !in(tld, "local", "localhost", "internal", "lan", "home", "corp", "test", "invalid", "onion", "arpa", "goog");
    }

    /** Can the text of a tab showing this address be sent to Google to be translated? Only pages on the public web. */
    static boolean canTranslate(String url) {
        String h = hostOf(url);
        return h != null && publicHost(h);
    }
}
