package app.rmbrowser;

/**
 * The rules for tab groups that do not need Android: the colours, how a name is cleaned, and where a tab goes in the list
 * so that the tabs of one group always sit next to each other.
 */
final class TabGroups {
    private TabGroups() {}

    static final int MAX_NAME = 30;

    /** The nine group colours, in the order the colour picker shows them. */
    static final String[] COLOR_NAMES = {"Grey", "Blue", "Red", "Yellow", "Green", "Pink", "Purple", "Cyan", "Orange"};
    static final int[] COLORS = {
        0xFF5F6368, 0xFF1A73E8, 0xFFD93025, 0xFFF9AB00, 0xFF1E8E3E, 0xFFD01884, 0xFF9334E6, 0xFF007B83, 0xFFE8710A,
    };

    /** A saved colour number that is out of range (a damaged file) becomes the first colour. */
    static int safeColor(int index) {
        return index >= 0 && index < COLORS.length ? index : 0;
    }

    /** A group name as it is kept: no line breaks, single spaces, at most MAX_NAME characters. */
    static String cleanName(String s) {
        if (s == null) return "";
        String t = s.replaceAll("\\s+", " ").trim();
        if (t.length() > MAX_NAME) t = t.substring(0, MAX_NAME).trim();
        return t;
    }

    /** The number for a new group: one more than the biggest in use, and never 0 (0 means "no group"). */
    static int nextId(int[] ids) {
        int max = 0;
        for (int id : ids) if (id > max) max = id;
        return max + 1;
    }

    /**
     * Where the tab at {@code from} goes, counted in the list after that tab is taken out, so it lands right after the
     * last other tab of {@code group}. With no other tab in that group it stays where it was.
     * Use it both for adding a tab to a group and for taking a tab out of one (the tab then follows its old group, so the
     * group is not split in two).
     */
    static int slot(int[] groupOf, int from, int group) {
        int size = groupOf.length - 1;
        int last = -1;
        int pos = 0;
        for (int i = 0; i < groupOf.length; i++) {
            if (i == from) continue;
            if (groupOf[i] == group) last = pos;
            pos++;
        }
        if (last < 0) return Math.max(0, Math.min(from, size));
        return last + 1;
    }
}
