package app.rmbrowser;

import java.util.Locale;

/**
 * The rules behind the tab switcher (the grid of tab cards): which tabs match a search, the letter on a card, the number on
 * the Tabs button, the sizes, and a few colour rules. No Android classes here, so all of it is tested on a computer.
 */
final class TabSwitcher {
    private TabSwitcher() {}

    /** Cards in a row. */
    static final int COLUMNS = 2;
    /** Above this the Tabs button shows "99+". */
    static final int MAX_BADGE = 99;
    /** A saved page picture is this wide (in pixels) and has the same shape as the picture area of a card. */
    static final int THUMB_W = 360;

    /** Every word of the search must be in the title or the address (capitals do not matter). An empty search matches everything. */
    static boolean matches(String query, String title, String address) {
        String q = query == null ? "" : query.trim().toLowerCase(Locale.ROOT);
        if (q.isEmpty()) return true;
        String hay = ((title == null ? "" : title) + " " + (address == null ? "" : address)).toLowerCase(Locale.ROOT);
        for (String w : q.split("\\s+")) {
            if (!w.isEmpty() && !hay.contains(w)) return false;
        }
        return true;
    }

    /** The big letter of a card with no picture: the first letter or digit of the site (without "www."), or of the title. */
    static String letter(String title, String host) {
        String h = host == null ? "" : host.trim().toLowerCase(Locale.ROOT);
        if (h.startsWith("www.")) h = h.substring(4);
        String c = firstLetter(h);
        if (c.isEmpty()) c = firstLetter(title == null ? "" : title.trim());
        return c.isEmpty() ? "\u2022" : c.toUpperCase(Locale.ROOT);
    }

    private static String firstLetter(String s) {
        for (int i = 0; i < s.length(); ) {
            int cp = s.codePointAt(i);
            if (Character.isLetterOrDigit(cp)) return new String(Character.toChars(cp));
            i += Character.charCount(cp);
        }
        return "";
    }

    /** What the plan needs to know about a tab. */
    static final class Tab {
        final int id;
        /** The tab group it is in, or 0. */
        final int group;
        final boolean priv;
        final String title;
        /** The site of the page, or "" for the browser's own pages. */
        final String host;

        Tab(int id, int group, boolean priv, String title, String host) {
            this.id = id;
            this.group = group;
            this.priv = priv;
            this.title = title;
            this.host = host;
        }
    }

    /** One thing to draw: the heading line of a tab group (header true, id is the group) or a tab card (id is the tab). */
    static final class Step {
        final boolean header;
        final int id;

        Step(boolean header, int id) {
            this.header = header;
            this.id = id;
        }

        @Override
        public String toString() {
            return (header ? "H" : "T") + id;
        }
    }

    /**
     * What one pane of the switcher shows. Only the tabs of the pane (Tabs or Private) that match the search count. Without a
     * search a tab group gets one heading line before its first tab, and a collapsed group shows only that line. With a search
     * the cards come as a flat list, so a match is never hidden inside a collapsed group.
     */
    static java.util.List<Step> plan(java.util.List<Tab> tabs, boolean priv, String query, java.util.Set<Integer> collapsed) {
        java.util.List<Step> out = new java.util.ArrayList<>();
        boolean searching = query != null && !query.trim().isEmpty();
        int previous = 0;
        for (Tab t : tabs) {
            if (t.priv != priv) continue;
            if (!matches(query, t.title, t.host)) continue;
            int g = searching ? 0 : t.group;
            if (g != 0 && g != previous) out.add(new Step(true, g));
            previous = g;
            if (g != 0 && collapsed != null && collapsed.contains(g)) continue;
            out.add(new Step(false, t.id));
        }
        return out;
    }

    /** The number inside the Tabs button. */
    static String countLabel(int n) {
        if (n < 0) n = 0;
        return n > MAX_BADGE ? MAX_BADGE + "+" : String.valueOf(n);
    }

    /** The width of one card, given the width of the area and the gap between and around the cards. */
    static int cardWidth(int areaPx, int gapPx) {
        return Math.max(0, (areaPx - gapPx * (COLUMNS + 1)) / COLUMNS);
    }

    /** The height of a picture for a given width: a little taller than wide, like Chrome's cards. */
    static int thumbHeight(int widthPx) {
        return widthPx * 7 / 6;
    }

    /** True when a picture of a page is no use: nothing was drawn (all samples the same and transparent or black). */
    static boolean looksBlank(int[] samples) {
        if (samples == null || samples.length == 0) return true;
        int first = samples[0];
        for (int s : samples) if (s != first) return false;
        return (first >>> 24) == 0 || (first & 0xFFFFFF) == 0;
    }

    /** `over` laid on `base` by `amount` (0 to 1), opaque. */
    static int mix(int base, int over, float amount) {
        float a = Math.max(0f, Math.min(1f, amount));
        int r = Math.round(((base >> 16) & 0xFF) * (1 - a) + ((over >> 16) & 0xFF) * a);
        int g = Math.round(((base >> 8) & 0xFF) * (1 - a) + ((over >> 8) & 0xFF) * a);
        int b = Math.round((base & 0xFF) * (1 - a) + (over & 0xFF) * a);
        return 0xFF000000 | (r << 16) | (g << 8) | b;
    }

    /** Dark ink for a light colour, white for a dark one: what is drawn on top of `bg`. */
    static int onColor(int bg) {
        double r = ((bg >> 16) & 0xFF) / 255.0, g = ((bg >> 8) & 0xFF) / 255.0, b = (bg & 0xFF) / 255.0;
        double lum = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
        return lum > 0.35 ? 0xFF10201C : 0xFFFFFFFF;
    }

    private static double lin(double c) {
        return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
    }

    static String searchHint(boolean priv) {
        return priv ? "Search your private tabs" : "Search your tabs";
    }

    static String emptyText(boolean priv, boolean searching) {
        if (searching) return "No tabs match your search.";
        return priv ? "No private tabs are open." : "No tabs are open.";
    }

    static String closeAllTitle(boolean priv) {
        return priv ? "Close all private tabs?" : "Close all tabs?";
    }

    static String closeAllDetail(boolean priv, int n) {
        String what = (priv ? "private " : "") + (n == 1 ? "tab" : "tabs");
        return n + " " + what + (n == 1 ? " is" : " are") + " open." + (priv ? " Their sign-ins and history are forgotten." : "");
    }

    static String tabsDescription(int n) {
        return "Tabs, " + n + " open";
    }

    static String privateDescription(int n) {
        return "Private tabs, " + n + " open";
    }

    /** The title of "Select tabs" mode: how many cards are ticked. */
    static String selectedLabel(int n) {
        return n <= 0 ? "Select tabs" : n + " selected";
    }

    /** What a card says to a screen reader; in "Select tabs" mode it also says whether it is ticked. */
    static String cardDescription(String title, boolean selecting, boolean selected) {
        if (!selecting) return "Tab: " + title;
        return (selected ? "Selected: " : "Not selected: ") + title;
    }
}
