package app.rmbrowser;

import java.util.ArrayList;
import java.util.List;

/**
 * What the phone's menu (the three dots) shows for the page in front.
 *
 * This only decides which buttons and rows exist, what they say and whether they can be pressed.
 * MenuPopup draws them. It touches no Android classes, so a computer can test the rules.
 */
final class MenuModel {
    private MenuModel() {}

    // the round buttons along the top
    static final int B_BACK = 1;
    static final int B_FORWARD = 2;
    static final int B_STAR = 3;
    static final int B_SHARE = 4;
    static final int B_RELOAD = 5;

    // the rows underneath
    static final int R_UPDATE = 10;
    static final int R_NEWTAB = 11;
    static final int R_HISTORY = 12;
    static final int R_BOOKMARKS = 13;
    static final int R_DOWNLOADS = 14;
    static final int R_EXTENSIONS = 15;
    static final int R_SITE = 16;
    static final int R_DELETE = 17;
    static final int R_SETTINGS = 18;
    static final int R_HELP = 19;
    static final int R_DEFAULT = 20;
    static final int R_INCOGNITO = 21;
    static final int R_GROUP = 22;

    /** What the app knows about the page in front when the menu opens. */
    static final class State {
        boolean web;           // a real web page (not the new tab page, settings and so on)
        boolean starred;       // the web page is bookmarked
        boolean canBack;
        boolean canForward;
        boolean loading;
        boolean updateReady;   // a downloaded RM Browser update is waiting to be installed
        boolean canMakeDefault; // RM Browser is not the phone's default browser yet
        int blocked;           // ads and trackers blocked on this page
        String site;           // the page's site, or null when it is not a web page
        boolean paused;        // add-ons are paused on that site
        boolean priv;          // the tab in front is a private tab
        boolean inGroup;       // the tab in front is in a tab group
        boolean hasGroups;     // at least one tab group exists
    }

    /** A round button in the top row. */
    static final class Btn {
        final int id;
        final int icon;
        final String label;
        final boolean enabled;

        Btn(int id, int icon, String label, boolean enabled) {
            this.id = id;
            this.icon = icon;
            this.label = label;
            this.enabled = enabled;
        }
    }

    /** A row with an icon and a name. */
    static final class Row {
        final int id;
        final int icon;
        final String label;
        final boolean accent; // drawn in the accent colour, for the update row
        final boolean tint;   // false when the icon is a picture that keeps its own colours

        Row(int id, int icon, String label, boolean accent, boolean tint) {
            this.id = id;
            this.icon = icon;
            this.label = label;
            this.accent = accent;
            this.tint = tint;
        }
    }

    static List<Btn> buttons(State s) {
        List<Btn> b = new ArrayList<>();
        b.add(new Btn(B_BACK, R.drawable.ic_arrow_back, "Back", s.canBack));
        b.add(new Btn(B_FORWARD, R.drawable.ic_arrow_forward, "Forward", s.canForward));
        b.add(new Btn(B_STAR, s.starred ? R.drawable.ic_star : R.drawable.ic_star_border,
                s.starred ? "Remove bookmark" : "Add bookmark", s.web));
        b.add(new Btn(B_SHARE, R.drawable.ic_share, "Share", s.web));
        b.add(new Btn(B_RELOAD, s.loading ? R.drawable.ic_close : R.drawable.ic_refresh,
                s.loading ? "Stop loading" : "Reload", true));
        return b;
    }

    /** Groups of rows. A thin line is drawn between groups, and a group with nothing in it is left out. */
    static List<List<Row>> sections(State s) {
        List<List<Row>> all = new ArrayList<>();

        List<Row> a = new ArrayList<>();
        if (s.updateReady) a.add(new Row(R_UPDATE, R.drawable.ic_system_update, "Install update", true, true));
        a.add(new Row(R_NEWTAB, R.drawable.ic_add_box, "New tab", false, true));
        a.add(new Row(R_INCOGNITO, R.drawable.ic_incognito, "New Incognito tab", false, true));
        // Private tabs are not grouped: a group that mixed private and other tabs would give away which is which.
        if (!s.priv) {
            a.add(new Row(R_GROUP, R.drawable.ic_widgets,
                    s.inGroup ? "Remove tab from group" : s.hasGroups ? "Add tab to group" : "Add tab to new group", false, true));
        }
        all.add(a);

        List<Row> b = new ArrayList<>();
        b.add(new Row(R_HISTORY, R.drawable.ic_history, "History", false, true));
        b.add(new Row(R_BOOKMARKS, R.drawable.ic_star, "Bookmarks", false, true));
        b.add(new Row(R_DOWNLOADS, R.drawable.ic_download_done, "Downloads", false, true));
        all.add(b);

        List<Row> c = new ArrayList<>();
        c.add(new Row(R_EXTENSIONS, R.drawable.ic_extension,
                s.blocked > 0 ? "Extensions (" + s.blocked + " blocked)" : "Extensions", false, true));
        if (s.site != null && !s.site.isEmpty()) {
            c.add(new Row(R_SITE, s.paused ? R.drawable.ic_play : R.drawable.ic_pause,
                    s.paused ? "Turn add-ons back on for " + s.site : "Pause add-ons on " + s.site, false, true));
        }
        all.add(c);

        List<Row> d = new ArrayList<>();
        d.add(new Row(R_DELETE, R.drawable.ic_delete, "Delete browsing data", false, true));
        d.add(new Row(R_SETTINGS, R.drawable.ic_settings, "Settings", false, true));
        d.add(new Row(R_HELP, R.drawable.ic_help, "Help and About", false, true));
        all.add(d);

        if (s.canMakeDefault) {
            List<Row> e = new ArrayList<>();
            e.add(new Row(R_DEFAULT, R.mipmap.ic_launcher, "Make RM Browser default", false, false));
            all.add(e);
        }

        List<List<Row>> shown = new ArrayList<>();
        for (List<Row> g : all) if (!g.isEmpty()) shown.add(g);
        return shown;
    }
}
