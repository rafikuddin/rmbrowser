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
    static final int R_SHARE = 23;
    static final int R_FIND = 24;
    static final int R_TRANSLATE = 25;
    static final int R_LISTEN = 26;
    static final int R_READER = 27;
    static final int R_SHORTCUT = 28;
    static final int R_DESKTOP = 29;

    // the tab switcher's menu, and the menu of its "select tabs" mode
    static final int R_NEWGROUP = 30;
    static final int R_CLOSEALL = 31;
    static final int R_SELECT = 32;
    static final int R_SEL_ALL = 33;
    static final int R_SEL_NONE = 34;
    static final int R_SEL_CLOSE = 35;
    static final int R_SEL_GROUP = 36;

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
        boolean translated;    // the page in front is being shown translated
        boolean listening;     // the page in front is being read aloud
        boolean reading;       // the page in front is shown in Reading mode
        boolean desktop;       // the tab in front asks sites for their desktop version
        boolean canShortcut;   // the phone's home screen can take a shortcut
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
        final int check;      // -1 for a plain row, else a checkbox at the end of the row: 1 ticked, 0 empty

        Row(int id, int icon, String label, boolean accent, boolean tint, int check) {
            this.id = id;
            this.icon = icon;
            this.label = label;
            this.accent = accent;
            this.tint = tint;
            this.check = check;
        }

        Row(int id, int icon, String label, boolean accent, boolean tint) {
            this(id, icon, label, accent, tint, -1);
        }
    }

    static List<Btn> buttons(State s) {
        List<Btn> b = new ArrayList<>();
        b.add(new Btn(B_BACK, R.drawable.ic_arrow_back, "Back", s.canBack));
        b.add(new Btn(B_FORWARD, R.drawable.ic_arrow_forward, "Forward", s.canForward));
        b.add(new Btn(B_STAR, s.starred ? R.drawable.ic_star : R.drawable.ic_star_border,
                s.starred ? "Remove bookmark" : "Add bookmark", s.web));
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

        // What can be done with the page in front. Only web pages have these.
        List<Row> p = new ArrayList<>();
        if (s.web) {
            p.add(new Row(R_SHARE, R.drawable.ic_share, "Share\u2026", false, true));
            p.add(new Row(R_FIND, R.drawable.ic_find_in_page, "Find in page", false, true));
            p.add(new Row(R_TRANSLATE, R.drawable.ic_translate, s.translated ? "Show original" : "Translate\u2026", false, true));
            p.add(new Row(R_LISTEN, s.listening ? R.drawable.ic_stop_circle : R.drawable.ic_listen,
                    s.listening ? "Stop listening" : "Listen to this page", false, true));
            p.add(new Row(R_READER, R.drawable.ic_reader, s.reading ? "Exit Reading mode" : "Show Reading mode", false, true));
            // A shortcut would put the address of a private page on the home screen.
            if (s.canShortcut && !s.priv) {
                p.add(new Row(R_SHORTCUT, R.drawable.ic_add_to_home, "Add to Home screen", false, true));
            }
            p.add(new Row(R_DESKTOP, R.drawable.ic_desktop, "Desktop site", false, true, s.desktop ? 1 : 0));
        }
        all.add(p);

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

    /**
     * The three-dot menu of the tab switcher (it has no round buttons, only rows). priv is the Private pane; tabs is how many
     * tabs that pane has, so "Close all" and "Select tabs" only show when there is something to close or select.
     */
    static List<List<Row>> gridSections(boolean priv, int tabs) {
        List<Row> a = new ArrayList<>();
        a.add(new Row(R_NEWTAB, R.drawable.ic_add_box, "New tab", false, true));
        a.add(new Row(R_INCOGNITO, R.drawable.ic_incognito, "New Incognito tab", false, true));
        // Private tabs are not grouped (see sections()).
        if (!priv) a.add(new Row(R_NEWGROUP, R.drawable.ic_widgets, "New tab group", false, true));
        if (tabs > 0) {
            a.add(new Row(R_CLOSEALL, R.drawable.ic_close, priv ? "Close all private tabs" : "Close all tabs", false, true));
            a.add(new Row(R_SELECT, R.drawable.ic_check_box, "Select tabs", false, true));
        }
        a.add(new Row(R_DELETE, R.drawable.ic_delete, "Delete browsing data", false, true));
        a.add(new Row(R_SETTINGS, R.drawable.ic_settings, "Settings", false, true));
        List<List<Row>> all = new ArrayList<>();
        all.add(a);
        return all;
    }

    /** The menu of "Select tabs" mode: selected of total cards are ticked. */
    static List<List<Row>> selectionSections(boolean priv, int selected, int total) {
        List<Row> a = new ArrayList<>();
        if (selected < total) a.add(new Row(R_SEL_ALL, R.drawable.ic_check_box, "Select all", false, true));
        else if (total > 0) a.add(new Row(R_SEL_NONE, R.drawable.ic_check_box_blank, "Clear selection", false, true));
        if (selected > 0) {
            a.add(new Row(R_SEL_CLOSE, R.drawable.ic_close, selected == 1 ? "Close tab" : "Close tabs", false, true));
            if (!priv) a.add(new Row(R_SEL_GROUP, R.drawable.ic_widgets, "Add to tab group", false, true));
        }
        List<List<Row>> all = new ArrayList<>();
        if (!a.isEmpty()) all.add(a);
        return all;
    }
}
