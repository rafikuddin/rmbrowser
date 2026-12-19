package app.rmbrowser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * What the person chose for each site: may it use the phone's location, camera and microphone.
 *
 * Every permission has a default for all sites ("Ask first" or "Blocked", kept in the settings as perm_location and so on)
 * and, for a site that has its own choice, Allowed or Blocked. A site with no choice follows the default.
 * This class holds the list of choices and decides what to do with a request. It touches no Android classes, so a computer
 * can test the rules. MainActivity asks the questions and gives the answers to the web view.
 */
final class SitePerms {
    static final int LOCATION = 0;
    static final int CAMERA = 1;
    static final int MICROPHONE = 2;
    static final int COUNT = 3;

    /** A site's own choice. ASK means it has none and follows the default. */
    static final int ASK = 0;
    static final int ALLOW = 1;
    static final int BLOCK = 2;

    /** How many sites can have a choice. A site that asks once and is remembered counts. */
    static final int MAX_SITES = 500;

    /** The word the pages and the settings use for each permission. */
    static final String[] KEYS = {"location", "camera", "microphone"};
    static final String[] TITLES = {"Location", "Camera", "Microphone"};

    private final LinkedHashMap<String, int[]> map = new LinkedHashMap<>();

    /** The permission that has this word (location, camera or microphone), or -1. */
    static int permOf(String key) {
        for (int i = 0; i < COUNT; i++) if (KEYS[i].equals(key)) return i;
        return -1;
    }

    /** The choice that has this word (ask, allow or block), or -1. */
    static int valueOf(String word) {
        if ("ask".equals(word)) return ASK;
        if ("allow".equals(word)) return ALLOW;
        if ("block".equals(word)) return BLOCK;
        return -1;
    }

    static String word(int value) {
        return value == ALLOW ? "allow" : value == BLOCK ? "block" : "ask";
    }

    /** The name of the setting that holds the default for all sites. */
    static String defaultKey(int perm) {
        return "perm_" + KEYS[perm];
    }

    /** A site's name as it is kept: lower case, no www., only letters, digits, dots and hyphens. Null when it is not one. */
    static String cleanSite(String host) {
        return Blocker.cleanSite(host);
    }

    static SitePerms fromJson(JSONObject o) {
        SitePerms p = new SitePerms();
        if (o == null) return p;
        Iterator<String> it = o.keys();
        while (it.hasNext() && p.map.size() < MAX_SITES) {
            String raw = it.next();
            String site = cleanSite(raw);
            JSONArray a = o.optJSONArray(raw);
            if (site == null || a == null) continue;
            int[] v = new int[COUNT];
            boolean any = false;
            for (int i = 0; i < COUNT; i++) {
                int x = a.optInt(i, ASK);
                v[i] = x == ALLOW || x == BLOCK ? x : ASK;
                if (v[i] != ASK) any = true;
            }
            if (any) p.map.put(site, v);
        }
        return p;
    }

    JSONObject toJson() {
        JSONObject o = new JSONObject();
        for (Map.Entry<String, int[]> e : map.entrySet()) {
            JSONArray a = new JSONArray();
            for (int x : e.getValue()) a.put(x);
            try {
                o.put(e.getKey(), a);
            } catch (JSONException ignored) {
                // a plain host name is always a fine key
            }
        }
        return o;
    }

    /** The site's own choice for one permission. */
    int get(String site, int perm) {
        int[] v = map.get(site);
        return v == null || perm < 0 || perm >= COUNT ? ASK : v[perm];
    }

    /**
     * Saves a site's choice. ASK takes the choice back. A site whose choices are all taken back leaves the list.
     * False when nothing was saved: not a site, not a permission, or the list is full.
     */
    boolean set(String site, int perm, int value) {
        String s = cleanSite(site);
        if (s == null || perm < 0 || perm >= COUNT || value < ASK || value > BLOCK) return false;
        int[] v = map.get(s);
        if (v == null) {
            if (value == ASK) return true;
            if (map.size() >= MAX_SITES) return false;
            v = new int[COUNT];
            map.put(s, v);
        }
        v[perm] = value;
        boolean any = false;
        for (int x : v) if (x != ASK) any = true;
        if (!any) map.remove(s);
        return true;
    }

    void remove(String site) {
        map.remove(site);
    }

    void clear() {
        map.clear();
    }

    boolean isEmpty() {
        return map.isEmpty();
    }

    /** The sites that have a choice, in alphabetical order. */
    List<String> sites() {
        List<String> out = new ArrayList<>(map.keySet());
        Collections.sort(out);
        return out;
    }

    /** How many sites have this choice for this permission. */
    int count(int perm, int value) {
        int n = 0;
        for (int[] v : map.values()) if (v[perm] == value) n++;
        return n;
    }

    /** What to do with a request: the site's own choice, or else the default. Never ALLOW from a default. */
    static int decide(int siteChoice, boolean defaultBlocked) {
        if (siteChoice == ALLOW || siteChoice == BLOCK) return siteChoice;
        return defaultBlocked ? BLOCK : ASK;
    }

    /** What to do with a request that wants several permissions at once (camera and microphone). */
    static int decideAll(int[] choices) {
        boolean ask = false;
        for (int c : choices) {
            if (c == BLOCK) return BLOCK; // one refusal refuses the request
            if (c == ASK) ask = true;
        }
        return ask ? ASK : ALLOW;
    }

    /** True for an address a permission may be given to: a secure page. Others are refused without asking. */
    static boolean secure(String scheme) {
        return "https".equals(scheme == null ? null : scheme.toLowerCase(Locale.ROOT));
    }

    static String defaultLabel(boolean blocked) {
        return blocked ? "Blocked" : "Ask first";
    }

    static String choiceLabel(int value) {
        return value == ALLOW ? "Allowed" : value == BLOCK ? "Blocked" : "Ask first";
    }

    /** The question a site's request shows: which things it wants. */
    static String wants(boolean[] want) {
        List<String> parts = new ArrayList<>();
        if (want[LOCATION]) parts.add("know your location");
        if (want[CAMERA] && want[MICROPHONE]) parts.add("use your camera and microphone");
        else if (want[CAMERA]) parts.add("use your camera");
        else if (want[MICROPHONE]) parts.add("use your microphone");
        if (parts.isEmpty()) return "";
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < parts.size(); i++) {
            if (i > 0) b.append(i == parts.size() - 1 ? " and " : ", ");
            b.append(parts.get(i));
        }
        return b.toString();
    }
}
