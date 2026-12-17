package app.rmbrowser;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Translating a web page with Google Translate, the rules that do not need Android: the languages, the address of a
 * request, the limits of a batch, reading the answer, and the small commands sent to the page script (ui/pagetr.js).
 * It is the Java twin of the translation part of src/translate.rs, and is tested on a computer.
 */
final class PageTranslate {
    private PageTranslate() {}

    /** The languages a page can be translated into: {code, name}. The same list as the settings page of the computer versions. */
    static final String[][] TARGETS = {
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
        {"es", "Spanish"},
        {"pt", "Portuguese"},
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

    static final int MAX_LINES = 100;
    static final int MAX_LINE_CHARS = 4_000;
    static final int MAX_ENCODED = 6_000;
    static final int MAX_MESSAGE = 16_000;
    /** How much text one translation of a page may send in all (characters). */
    static final int BUDGET_CHARS = 600_000;
    static final String ENDPOINT = "https://translate.googleapis.com/translate_a/single";

    /** True for a code in TARGETS. */
    static boolean known(String code) {
        if (code == null) return false;
        for (String[] t : TARGETS) if (t[0].equals(code)) return true;
        return false;
    }

    /** The name to show for a code, or the code itself when the list does not have it. */
    static String name(String code) {
        for (String[] t : TARGETS) if (t[0].equals(code)) return t[1];
        return String.valueOf(code);
    }

    /** The code Google Translate uses: Hebrew is "iw", Filipino "tl", the rest are as listed. Null for a code not in the list. */
    static String googleCode(String code) {
        if (!known(code)) return null;
        if (code.equals("he")) return "iw";
        if (code.equals("fil")) return "tl";
        return code;
    }

    /** Percent-encoding for a query value: everything but letters, digits and - . _ ~ is written as %XX (UTF-8). */
    static String percentEncode(String s) {
        final String hex = "0123456789ABCDEF";
        byte[] b = s.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        StringBuilder out = new StringBuilder(b.length * 3);
        for (byte x : b) {
            int v = x & 0xFF;
            boolean plain = (v >= 'a' && v <= 'z') || (v >= 'A' && v <= 'Z') || (v >= '0' && v <= '9') || v == '-' || v == '.' || v == '_' || v == '~';
            if (plain) {
                out.append((char) v);
            } else {
                out.append('%').append(hex.charAt(v >> 4)).append(hex.charAt(v & 15));
            }
        }
        return out.toString();
    }

    /** The address that asks Google Translate for the translation of some text. Source and target come from googleCode / "auto". */
    static String requestUrl(String text, String source, String target) {
        return ENDPOINT + "?client=gtx&sl=" + source + "&tl=" + target + "&dt=t&ie=UTF-8&oe=UTF-8&q=" + percentEncode(text);
    }

    /** A batch is refused when it is not what ui/pagetr.js makes: no lines or too many, an empty or too long line, a line break in a line, or too much text. */
    static boolean checkBatch(List<String> lines) {
        if (lines == null || lines.isEmpty() || lines.size() > MAX_LINES) return false;
        int enc = 0;
        for (String l : lines) {
            if (l == null || l.trim().isEmpty() || l.length() > MAX_LINE_CHARS || l.indexOf('\n') >= 0 || l.indexOf('\r') >= 0) return false;
            enc += percentEncode(l).length() + 3;
        }
        return enc <= MAX_ENCODED;
    }

    /** How many characters a batch spends from the page's budget. */
    static int batchChars(List<String> lines) {
        int n = 0;
        for (String l : lines) n += l.codePointCount(0, l.length());
        return n;
    }

    // ------------------------------------------------------------ reading the answer

    /** The translated text in Google's answer: the first parts of the first list, put together. Null when it cannot be read. */
    static String parseSingle(String answer) {
        if (answer == null || answer.length() > 2_000_000) return null;
        Object top = MiniJson.parse(answer);
        if (!(top instanceof List)) return null;
        List<?> t = (List<?>) top;
        if (t.isEmpty() || !(t.get(0) instanceof List)) return null;
        StringBuilder out = new StringBuilder();
        for (Object part : (List<?>) t.get(0)) {
            if (part instanceof List) {
                List<?> p = (List<?>) part;
                if (!p.isEmpty() && p.get(0) instanceof String) out.append((String) p.get(0));
            }
        }
        return out.length() == 0 ? null : out.toString();
    }

    private static String join(List<String> parts) {
        StringBuilder sb = new StringBuilder();
        for (String p : parts) {
            if (sb.length() > 0) sb.append(' ');
            sb.append(p);
        }
        return sb.toString();
    }

    private static List<String> trimmedParts(String text, boolean keepEmpty) {
        List<String> out = new ArrayList<>();
        for (String s : text.split("\n", -1)) {
            String t = s.trim();
            if (keepEmpty || !t.isEmpty()) out.add(t);
        }
        return out;
    }

    /**
     * The lines of a translation. The lines were sent as one text with a line break between them and come back the same
     * way. Null when the answer does not have as many lines as were sent, or has an empty one.
     */
    static List<String> align(String text, int n) {
        if (n <= 0 || text == null) return null;
        String t = text;
        while (t.endsWith("\n") || t.endsWith("\r")) t = t.substring(0, t.length() - 1);
        List<String> out = new ArrayList<>();
        if (n == 1) {
            String one = join(trimmedParts(t, false));
            if (one.isEmpty()) return null;
            out.add(one);
            return out;
        }
        List<String> parts = trimmedParts(t, true);
        if (parts.size() != n) return null;
        for (String p : parts) if (p.isEmpty()) return null;
        return parts;
    }

    /** Gets the text of an address from the network (it throws when it cannot). */
    interface Fetcher {
        String get(String url) throws Exception;
    }

    /**
     * Translates a batch of lines. They go in one request; when the answer does not line up with them each line is asked
     * for on its own (until the deadline, in milliseconds on the clock of System.currentTimeMillis). A failed request ends the batch.
     */
    static List<String> translateBatch(List<String> lines, String source, String target, Fetcher net, long deadline) throws Exception {
        if (!checkBatch(lines)) throw new Exception("The page sent text that cannot be translated.");
        String unreadable = "Google Translate sent an answer that could not be read.";
        String body = net.get(requestUrl(join2(lines), source, target));
        String text = parseSingle(body);
        if (text != null) {
            List<String> v = align(text, lines.size());
            if (v != null) return v;
        }
        if (lines.size() == 1) throw new Exception(unreadable);
        List<String> out = new ArrayList<>();
        for (String l : lines) {
            if (System.currentTimeMillis() > deadline) throw new Exception("Translating took too long.");
            String one = parseSingle(net.get(requestUrl(l, source, target)));
            if (one == null) throw new Exception(unreadable);
            String t = join(trimmedParts(one, false));
            out.add(t.isEmpty() ? l : t);
        }
        return out;
    }

    private static String join2(List<String> lines) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < lines.size(); i++) {
            if (i > 0) sb.append('\n');
            sb.append(lines.get(i));
        }
        return sb.toString();
    }

    // ------------------------------------------------------------ talking to the page script

    /** A batch of text the page script wants translated. */
    static final class Batch {
        String pid;
        int run;
        int id;
        List<String> lines;
    }

    /** What a message from the page script is: a batch ("rmtx:"), an idle report ("rmts:" with s idle), or nothing we use. */
    static final int MSG_NONE = 0, MSG_BATCH = 1, MSG_IDLE = 2;

    static int kind(String msg) {
        if (msg == null) return MSG_NONE;
        if (msg.startsWith("rmtx:")) return MSG_BATCH;
        if (msg.startsWith("rmts:")) {
            Object o = MiniJson.parse(msg.substring(5));
            if (o instanceof Map && "idle".equals(((Map<?, ?>) o).get("s"))) return MSG_IDLE;
        }
        return MSG_NONE;
    }

    /** The batch in an "rmtx:" message, or null when it is not one this program may translate. */
    static Batch parseBatch(String msg) {
        if (msg == null || !msg.startsWith("rmtx:") || msg.length() > MAX_MESSAGE) return null;
        Object o = MiniJson.parse(msg.substring(5));
        if (!(o instanceof Map)) return null;
        Map<?, ?> m = (Map<?, ?>) o;
        Object run = m.get("run");
        Object id = m.get("id");
        Object q = m.get("q");
        if (!(run instanceof Double) || !(id instanceof Double) || !(q instanceof List)) return null;
        Batch b = new Batch();
        b.run = ((Double) run).intValue();
        b.id = ((Double) id).intValue();
        b.pid = m.get("pid") instanceof String ? (String) m.get("pid") : "";
        b.lines = new ArrayList<>();
        for (Object x : (List<?>) q) {
            if (!(x instanceof String)) return null;
            b.lines.add((String) x);
        }
        return checkBatch(b.lines) ? b : null;
    }

    /** A string as JSON (and so as JavaScript), with the characters that could end a script or a line escaped. */
    static String quote(String s) {
        StringBuilder sb = new StringBuilder(s.length() + 2);
        sb.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': sb.append("\\\""); break;
                case '\\': sb.append("\\\\"); break;
                case '\n': sb.append("\\n"); break;
                case '\r': sb.append("\\r"); break;
                case '\t': sb.append("\\t"); break;
                case '<': sb.append("\\u003c"); break;
                case '>': sb.append("\\u003e"); break;
                case '&': sb.append("\\u0026"); break;
                case '\u2028': sb.append("\\u2028"); break;
                case '\u2029': sb.append("\\u2029"); break;
                default:
                    if (c < 0x20) sb.append(String.format("\\u%04x", (int) c));
                    else sb.append(c);
            }
        }
        return sb.append('"').toString();
    }

    /** Starts translating. The answer is "ok" when the script is in the page and "no" when it is not (a page of the browser's own, or one that refused it). */
    static String startCall(int run, String target) {
        return "(window.__rmTr?(window.__rmTr.start(" + run + "," + quote(target) + "),'ok'):'no')";
    }

    static String restoreCall(int run) {
        return "window.__rmTr&&window.__rmTr.restore(" + run + ")";
    }

    static String doneCall(int run, int id, List<String> lines) {
        StringBuilder sb = new StringBuilder("window.__rmTr&&window.__rmTr.done(").append(run).append(',').append(id).append(",[");
        for (int i = 0; i < lines.size(); i++) {
            if (i > 0) sb.append(',');
            sb.append(quote(lines.get(i)));
        }
        return sb.append("])").toString();
    }

    static String failCall(int run) {
        return "window.__rmTr&&window.__rmTr.fail(" + run + ")";
    }

    static String skipCall(int run) {
        return "window.__rmTr&&window.__rmTr.skip(" + run + ")";
    }

    /** What the page script has to say since the last time: a JSON list of messages. */
    static final String TAKE = "(window.__rmTr&&window.__rmTr.take)?window.__rmTr.take():'[]'";

    /** The page script, ready to run in a page as the phone's version: the script's own text, with the phone switch set. */
    static String wrap(String script) {
        return "(function(RM_PHONE){" + script + "\n})(true);";
    }

    /** The messages in the answer of {@link #TAKE} (the answer of evaluateJavascript is JSON text of a string that is JSON text of a list). */
    static List<String> messages(String evalResult) {
        List<String> out = new ArrayList<>();
        if (evalResult == null) return out;
        Object s = MiniJson.parse(evalResult);
        if (!(s instanceof String)) return out;
        Object list = MiniJson.parse((String) s);
        if (!(list instanceof List)) return out;
        for (Object x : (List<?>) list) if (x instanceof String) out.add((String) x);
        return out;
    }
}
