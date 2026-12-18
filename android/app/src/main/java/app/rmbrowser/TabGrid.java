package app.rmbrowser;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.Outline;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.text.Editable;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewOutlineProvider;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * The tab switcher, drawn like Chrome's: a "+" button, a Tabs / Private switch, a menu, a "Search your tabs" bar and a grid of
 * cards (the page's picture, its title, a close button). It is a view that covers the window; MainActivity decides what is in it
 * (see Host) and what a tap does.
 */
final class TabGrid {
    /** One thing in the grid: a tab card or the heading line of a tab group. */
    static final class Entry {
        static final int CARD = 0, HEADER = 1;
        final int kind;
        /** The tab's number (CARD) or the group's number (HEADER). */
        final int id;
        final String title;
        /** The site of a card, or "" . */
        final String sub;
        /** The big letter shown on a card that has no picture. */
        final String letter;
        final boolean priv, active, collapsed;
        final Bitmap thumb;
        /** The group colour of a card (0 for none), or of a heading. */
        final int color;
        /** The number of tabs of a heading. */
        final int count;

        private Entry(int kind, int id, String title, String sub, String letter, boolean priv, boolean active, boolean collapsed,
                      Bitmap thumb, int color, int count) {
            this.kind = kind;
            this.id = id;
            this.title = title;
            this.sub = sub;
            this.letter = letter;
            this.priv = priv;
            this.active = active;
            this.collapsed = collapsed;
            this.thumb = thumb;
            this.color = color;
            this.count = count;
        }

        static Entry card(int id, String title, String sub, String letter, boolean priv, boolean active, Bitmap thumb, int groupColor) {
            return new Entry(CARD, id, title, sub, letter, priv, active, false, thumb, groupColor, 0);
        }

        static Entry header(int groupId, int color, String title, int count, boolean collapsed) {
            return new Entry(HEADER, groupId, title, "", "", false, false, collapsed, null, color, count);
        }
    }

    interface Host {
        /** What the grid shows for the Tabs (priv false) or the Private (priv true) pane, filtered by the search. */
        List<Entry> entries(boolean priv, String query);

        /** How many tabs the pane has. */
        int count(boolean priv);

        /** {background, surface, ink, muted ink, accent} for the pane. */
        int[] palette(boolean priv);

        void open(int tabId);

        void close(int tabId);

        void newTab(boolean priv);

        void toggleGroup(int groupId);

        void groupOptions(int groupId);

        /** The three-dot button. */
        void more(boolean priv);

        /** The grid came up (on this pane) or went away. */
        void mode(boolean showing, boolean priv);

        void hideKeyboard();
    }

    private final Activity act;
    private final Host host;
    private final FrameLayout root;
    private final LinearLayout column;
    private final LinearLayout top;
    private final ImageButton newBtn;
    private final LinearLayout pill;
    private final FrameLayout tabsSeg;
    private final TextView tabsCount;
    private final FrameLayout privSeg;
    private final ImageView privIcon;
    private final ImageButton moreBtn;
    private final EditText search;
    private final ScrollView scroll;
    private final LinearLayout list;
    private final TextView empty;

    private boolean priv;
    private int builtWidth;
    private int insetL, insetT, insetR, insetB;
    private int bg, surface, ink, muted, accent;

    TabGrid(Activity activity, Host host) {
        this.act = activity;
        this.host = host;
        root = new FrameLayout(act);
        root.setVisibility(View.GONE);
        root.setClickable(true); // taps must not reach the page behind

        column = new LinearLayout(act);
        column.setOrientation(LinearLayout.VERTICAL);
        root.addView(column, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        top = new LinearLayout(act);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        column.addView(top, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        newBtn = new ImageButton(act);
        newBtn.setImageResource(R.drawable.ic_add);
        newBtn.setOnClickListener(v -> host.newTab(priv));
        top.addView(newBtn, new LinearLayout.LayoutParams(dp(56), dp(56)));

        View gap = new View(act);
        top.addView(gap, new LinearLayout.LayoutParams(0, 1, 1f));

        pill = new LinearLayout(act);
        pill.setOrientation(LinearLayout.HORIZONTAL);
        pill.setGravity(Gravity.CENTER_VERTICAL);
        pill.setPadding(dp(4), dp(4), dp(4), dp(4));
        top.addView(pill, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        tabsSeg = new FrameLayout(act);
        tabsCount = new TextView(act);
        tabsCount.setGravity(Gravity.CENTER);
        tabsCount.setTextSize(12);
        tabsCount.setTypeface(Typeface.DEFAULT_BOLD);
        tabsCount.setSingleLine(true);
        tabsSeg.addView(tabsCount, new FrameLayout.LayoutParams(dp(28), dp(28), Gravity.CENTER));
        tabsSeg.setOnClickListener(v -> setPane(false));
        pill.addView(tabsSeg, new LinearLayout.LayoutParams(dp(64), dp(48)));

        privSeg = new FrameLayout(act);
        privIcon = new ImageView(act);
        privIcon.setImageResource(R.drawable.ic_incognito);
        privSeg.addView(privIcon, new FrameLayout.LayoutParams(dp(24), dp(24), Gravity.CENTER));
        privSeg.setOnClickListener(v -> setPane(true));
        pill.addView(privSeg, new LinearLayout.LayoutParams(dp(64), dp(48)));

        View gap2 = new View(act);
        top.addView(gap2, new LinearLayout.LayoutParams(0, 1, 1f));

        moreBtn = new ImageButton(act);
        moreBtn.setImageResource(R.drawable.ic_more);
        moreBtn.setContentDescription("More options");
        moreBtn.setBackgroundColor(0);
        moreBtn.setOnClickListener(v -> host.more(priv));
        top.addView(moreBtn, new LinearLayout.LayoutParams(dp(48), dp(48)));

        search = new EditText(act);
        search.setSingleLine(true);
        search.setTextSize(16);
        search.setPadding(dp(22), 0, dp(22), 0);
        search.setGravity(Gravity.CENTER_VERTICAL);
        search.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                if (isShowing()) refresh();
            }
        });
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(52));
        slp.setMargins(dp(16), dp(4), dp(16), dp(12));
        column.addView(search, slp);

        scroll = new ScrollView(act);
        list = new LinearLayout(act);
        list.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(list, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        column.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        empty = new TextView(act);
        empty.setGravity(Gravity.CENTER);
        empty.setTextSize(16);
        empty.setVisibility(View.GONE);
        root.addView(empty, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER));

        // A turn of the phone changes the width of the cards.
        root.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
            if (isShowing() && r - l != builtWidth && r - l > 0) refresh();
        });
        top.setPadding(dp(16), dp(8), dp(8), dp(8));
        applyPalette();
    }

    View view() {
        return root;
    }

    boolean isShowing() {
        return root.getVisibility() == View.VISIBLE;
    }

    boolean showingPrivate() {
        return isShowing() && priv;
    }

    void setInsets(int l, int t, int r, int b) {
        insetL = l;
        insetT = t;
        insetR = r;
        insetB = b;
        root.setPadding(l, t, r, b);
    }

    void show(boolean privatePane) {
        priv = privatePane && host.count(true) > 0;
        search.setText("");
        applyPalette();
        root.setVisibility(View.VISIBLE);
        host.mode(true, priv);
        build(true);
    }

    void hide() {
        if (!isShowing()) return;
        root.setVisibility(View.GONE);
        search.clearFocus();
        host.hideKeyboard();
        host.mode(false, false);
    }

    /** Draws the cards again (a group changed, the search changed). */
    void refresh() {
        if (!isShowing()) return;
        build(false);
    }

    /** The colours changed (the theme, or the tab in front is private now). */
    void restyle() {
        applyPalette();
        if (isShowing()) build(false);
    }

    /** A tab was closed from a card. When it was the last private tab the Private pane has nothing left: back to the Tabs pane. */
    void closed() {
        if (!isShowing()) return;
        if (priv && host.count(true) == 0) {
            priv = false;
            search.setText("");
            applyPalette();
            host.mode(true, false);
        }
        build(false);
    }

    private void setPane(boolean p) {
        if (p == priv) return;
        priv = p;
        search.setText("");
        applyPalette();
        host.mode(true, priv);
        build(true);
    }

    // ------------------------------------------------------------ drawing

    private int dp(int v) {
        return (int) TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, act.getResources().getDisplayMetrics());
    }

    private GradientDrawable round(int color, int radiusDp) {
        GradientDrawable g = new GradientDrawable();
        g.setShape(GradientDrawable.RECTANGLE);
        g.setColor(color);
        g.setCornerRadius(dp(radiusDp));
        return g;
    }

    private void applyPalette() {
        int[] p = host.palette(priv);
        bg = p[0];
        surface = p[1];
        ink = p[2];
        muted = p[3];
        accent = p[4];
        root.setBackgroundColor(bg);

        newBtn.setBackground(round(accent, 20));
        newBtn.setColorFilter(TabSwitcher.onColor(accent));
        newBtn.setContentDescription(priv ? "New private tab" : "New tab");

        pill.setBackground(round(surface, 28));
        int n = host.count(false), np = host.count(true);
        tabsCount.setText(TabSwitcher.countLabel(n));
        tabsSeg.setContentDescription(TabSwitcher.tabsDescription(n));
        privSeg.setContentDescription(TabSwitcher.privateDescription(np));
        GradientDrawable box = new GradientDrawable();
        box.setShape(GradientDrawable.RECTANGLE);
        box.setCornerRadius(dp(7));
        box.setStroke(dp(2), priv ? muted : accent);
        box.setColor(0);
        tabsCount.setBackground(box);
        tabsCount.setTextColor(priv ? muted : accent);
        tabsSeg.setBackground(priv ? null : round(bg, 24));
        privSeg.setBackground(priv ? round(bg, 24) : null);
        privIcon.setColorFilter(priv ? accent : muted);

        moreBtn.setColorFilter(ink);

        search.setBackground(round(surface, 26));
        search.setTextColor(ink);
        search.setHintTextColor(muted);
        search.setHint(TabSwitcher.searchHint(priv));
        empty.setTextColor(muted);
    }

    private void build(boolean toActive) {
        int n = host.count(false), np = host.count(true);
        tabsCount.setText(TabSwitcher.countLabel(n));
        tabsSeg.setContentDescription(TabSwitcher.tabsDescription(n));
        privSeg.setContentDescription(TabSwitcher.privateDescription(np));

        String query = search.getText() == null ? "" : search.getText().toString();
        List<Entry> entries = host.entries(priv, query);
        list.removeAllViews();
        // Before the first layout the view has no width yet: use the screen's, so the first layout does not need a second drawing.
        int full = root.getWidth() > 0 ? root.getWidth() : act.getResources().getDisplayMetrics().widthPixels;
        int width = full - insetL - insetR;
        builtWidth = full;
        int gap = dp(12);
        int w = TabSwitcher.cardWidth(width, gap);

        View activeRow = null;
        List<Entry> pending = new ArrayList<>();
        for (Entry e : entries) {
            if (e.kind == Entry.HEADER) {
                if (!pending.isEmpty()) {
                    View r = row(pending, w, gap);
                    list.addView(r);
                    pending = new ArrayList<>();
                }
                list.addView(header(e, gap));
                continue;
            }
            pending.add(e);
            if (pending.size() == TabSwitcher.COLUMNS) {
                View r = row(pending, w, gap);
                for (Entry x : pending) if (x.active) activeRow = r;
                list.addView(r);
                pending = new ArrayList<>();
            }
        }
        if (!pending.isEmpty()) {
            View r = row(pending, w, gap);
            for (Entry x : pending) if (x.active) activeRow = r;
            list.addView(r);
        }
        View bottom = new View(act);
        list.addView(bottom, new LinearLayout.LayoutParams(1, dp(16)));

        boolean none = entries.isEmpty();
        empty.setVisibility(none ? View.VISIBLE : View.GONE);
        if (none) empty.setText(TabSwitcher.emptyText(priv, !query.trim().isEmpty()));
        if (toActive && activeRow != null) {
            final View target = activeRow;
            scroll.post(() -> scroll.scrollTo(0, Math.max(0, target.getTop() - dp(8))));
        }
    }

    private View row(List<Entry> cards, int w, int gap) {
        LinearLayout r = new LinearLayout(act);
        r.setOrientation(LinearLayout.HORIZONTAL);
        r.setPadding(gap, 0, gap, gap);
        for (int i = 0; i < cards.size(); i++) {
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(w, ViewGroup.LayoutParams.WRAP_CONTENT);
            if (i > 0) lp.setMargins(gap, 0, 0, 0);
            r.addView(card(cards.get(i), w), lp);
        }
        return r;
    }

    private View card(final Entry e, int w) {
        int pad = dp(8);
        int cardColor = e.active ? TabSwitcher.mix(surface, accent, 0.40f) : surface;
        LinearLayout c = new LinearLayout(act);
        c.setOrientation(LinearLayout.VERTICAL);
        c.setPadding(pad, 0, pad, pad);
        c.setBackground(round(cardColor, 22));
        c.setContentDescription("Tab: " + e.title);
        c.setOnClickListener(v -> host.open(e.id));

        LinearLayout head = new LinearLayout(act);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        head.setPadding(dp(2), dp(6), 0, dp(4));
        if (e.priv) {
            ImageView m = new ImageView(act);
            m.setImageResource(R.drawable.ic_incognito);
            m.setColorFilter(ink);
            head.addView(m, new LinearLayout.LayoutParams(dp(24), dp(24)));
        } else {
            TextView m = new TextView(act);
            m.setText(e.letter);
            m.setGravity(Gravity.CENTER);
            m.setTextSize(12);
            m.setTypeface(Typeface.DEFAULT_BOLD);
            m.setTextColor(ink);
            GradientDrawable circle = new GradientDrawable();
            circle.setShape(GradientDrawable.OVAL);
            circle.setColor(TabSwitcher.mix(cardColor, ink, 0.18f));
            m.setBackground(circle);
            head.addView(m, new LinearLayout.LayoutParams(dp(24), dp(24)));
        }
        if (e.color != 0) {
            GradientDrawable dot = new GradientDrawable();
            dot.setShape(GradientDrawable.OVAL);
            dot.setColor(e.color);
            View d = new View(act);
            d.setBackground(dot);
            LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(dp(9), dp(9));
            dlp.setMargins(dp(8), 0, 0, 0);
            head.addView(d, dlp);
        }
        TextView title = new TextView(act);
        title.setText(e.title);
        title.setTextSize(14);
        title.setTextColor(ink);
        title.setSingleLine(true);
        title.setEllipsize(TextUtils.TruncateAt.END);
        if (e.active) title.setTypeface(Typeface.DEFAULT_BOLD);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        tlp.setMargins(dp(8), 0, 0, 0);
        head.addView(title, tlp);

        ImageButton x = new ImageButton(act);
        x.setImageResource(R.drawable.ic_close);
        x.setColorFilter(ink);
        x.setBackgroundColor(0);
        x.setContentDescription("Close tab " + e.title);
        x.setOnClickListener(v -> {
            host.close(e.id);
            closed();
        });
        head.addView(x, new LinearLayout.LayoutParams(dp(36), dp(36)));
        c.addView(head, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        final int radius = dp(16);
        FrameLayout pic = new FrameLayout(act);
        pic.setBackground(round(TabSwitcher.mix(cardColor, ink, 0.08f), 16));
        pic.setOutlineProvider(new ViewOutlineProvider() {
            @Override
            public void getOutline(View view, Outline outline) {
                outline.setRoundRect(0, 0, view.getWidth(), view.getHeight(), radius);
            }
        });
        pic.setClipToOutline(true);
        if (e.thumb != null) {
            ImageView iv = new ImageView(act);
            iv.setScaleType(ImageView.ScaleType.FIT_XY);
            iv.setImageBitmap(e.thumb);
            pic.addView(iv, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        } else if (e.priv) {
            ImageView big = new ImageView(act);
            big.setImageResource(R.drawable.ic_incognito);
            big.setColorFilter(muted);
            pic.addView(big, new FrameLayout.LayoutParams(dp(48), dp(48), Gravity.CENTER));
        } else {
            TextView big = new TextView(act);
            big.setText(e.letter);
            big.setTextSize(44);
            big.setTextColor(muted);
            big.setGravity(Gravity.CENTER);
            pic.addView(big, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER));
        }
        c.addView(pic, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, TabSwitcher.thumbHeight(w - 2 * pad)));
        return c;
    }

    private View header(final Entry e, int gap) {
        LinearLayout r = new LinearLayout(act);
        r.setOrientation(LinearLayout.HORIZONTAL);
        r.setGravity(Gravity.CENTER_VERTICAL);
        r.setPadding(gap + dp(4), 0, dp(4), 0);
        r.setMinimumHeight(dp(48));

        GradientDrawable dot = new GradientDrawable();
        dot.setShape(GradientDrawable.OVAL);
        dot.setColor(e.color);
        View d = new View(act);
        d.setBackground(dot);
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(dp(14), dp(14));
        dlp.setMargins(0, 0, dp(12), 0);
        r.addView(d, dlp);

        TextView label = new TextView(act);
        label.setText((e.collapsed ? "\u25B8 " : "\u25BE ") + e.title + " \u00b7 " + e.count + (e.count == 1 ? " tab" : " tabs"));
        label.setTextSize(14);
        label.setTypeface(Typeface.DEFAULT_BOLD);
        label.setTextColor(ink);
        label.setSingleLine(true);
        label.setEllipsize(TextUtils.TruncateAt.END);
        label.setMinHeight(dp(48));
        label.setGravity(Gravity.CENTER_VERTICAL);
        label.setContentDescription((e.collapsed ? "Show " : "Hide ") + "tabs of " + e.title);
        label.setOnClickListener(v -> host.toggleGroup(e.id));
        r.addView(label, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        ImageButton more = new ImageButton(act);
        more.setImageResource(R.drawable.ic_more);
        more.setColorFilter(ink);
        more.setBackgroundColor(0);
        more.setContentDescription("Group options");
        more.setOnClickListener(v -> host.groupOptions(e.id));
        r.addView(more, new LinearLayout.LayoutParams(dp(44), dp(44)));
        return r;
    }
}
