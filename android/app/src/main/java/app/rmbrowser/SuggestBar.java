package app.rmbrowser;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.text.TextUtils;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The list under the address bar, like Chrome's: matching sites, the line that searches for what was typed, and the search engine's
 * own suggestions. {@link Suggest} decides what is in it, {@link SuggestSource} asks the engine; this draws it and keeps it up to date
 * while the person types (the engine is asked 200 ms after the last key, and an answer that comes late is thrown away).
 */
final class SuggestBar {
    interface Host {
        Store store();

        boolean privateTab();

        /** A row was tapped: open it. */
        void go(Suggest.Row row);

        /** The arrow at the end of a row was tapped: put its text in the address bar. */
        void fill(String text);

        /** Runs on the window's thread after a delay. */
        void later(Runnable r, long ms);

        /** Runs off the window's thread (the network). */
        void background(Runnable r);

        /** Runs on the window's thread. */
        void ui(Runnable r);
    }

    static final long DEBOUNCE_MS = 200;

    private final Context ctx;
    private final Host host;
    private final SuggestSource.Fetcher fetcher;
    private final ScrollView scroll;
    private final LinearLayout list;
    private int bg = 0xFF1B2221, fg = 0xFFE6EBE9, muted = 0xFF9AA6A2, accent = 0xFF45C2AA;
    private int seq;
    private String typed = "";
    private boolean inlineOk;
    private List<String> net = new ArrayList<>();
    private List<Suggest.Row> shown = new ArrayList<>();

    SuggestBar(Context ctx, Host host, SuggestSource.Fetcher fetcher) {
        this.ctx = ctx;
        this.host = host;
        this.fetcher = fetcher;
        scroll = new ScrollView(ctx);
        scroll.setVisibility(View.GONE);
        scroll.setBackgroundColor(bg);
        list = new LinearLayout(ctx);
        list.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(list, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
    }

    /** True when an edit only removed text (a backspace). Nothing is completed then, so the person can delete the completion. */
    static boolean deleted(int before, int count) {
        return count == 0 && before > 0;
    }

    /** Whether the box may be completed after this edit: the person typed (or pasted) at the end of the text. */
    static boolean mayComplete(boolean deletedLast, boolean cursorAtEnd) {
        return !deletedLast && cursorAtEnd;
    }

    /** The part to add to the box after what was typed, or null when there is nothing to add (or the text does not continue what was typed). */
    static String suffix(String typed, String full) {
        if (typed == null || full == null || full.length() <= typed.length() || !full.startsWith(typed)) return null;
        return full.substring(typed.length());
    }

    View view() {
        return scroll;
    }

    boolean showing() {
        return scroll.getVisibility() == View.VISIBLE;
    }

    void theme(int background, int ink, int mutedInk, int accentColor) {
        bg = background;
        fg = ink;
        muted = mutedInk;
        accent = accentColor;
        scroll.setBackgroundColor(bg);
        if (showing()) render();
    }

    /** The list goes away and any answer still on its way is ignored. */
    void hide() {
        seq++;
        shown = new ArrayList<>();
        scroll.setVisibility(View.GONE);
        list.removeAllViews();
    }

    /** The box was tapped or focused: the recent searches are listed under it until something is typed. Private tabs list nothing. */
    void showRecent() {
        edited("", false);
    }

    /**
     * The person changed the text. Shows the matches from the phone at once and asks the search engine for more when that is allowed.
     * Returns the whole text to put in the box when it can be completed ("jugantor.com" for "jugan"), else null.
     */
    String edited(String text, boolean allowInline) {
        seq++;
        final int mine = seq;
        typed = text == null ? "" : text;
        inlineOk = allowInline;
        final String q = typed.trim();
        if (q.isEmpty()) {
            // an empty box lists the searches from before (nothing is asked from the engine)
            net = new ArrayList<>();
            render();
            return null;
        }
        // keep the engine's earlier answers that still fit, so the list does not flicker while typing
        List<String> keep = new ArrayList<>();
        String lq = q.toLowerCase(Locale.ROOT);
        for (String s : net) if (s.toLowerCase(Locale.ROOT).startsWith(lq)) keep.add(s);
        net = keep;
        Suggest.Result r = build();
        render();
        if (Suggest.wantsNetwork(typed, host.privateTab(), host.store().flag("suggest_search"))) {
            host.later(() -> ask(mine, q), DEBOUNCE_MS);
        }
        return r.inline;
    }

    private Suggest.Result build() {
        Store st = host.store();
        if (typed.trim().isEmpty()) {
            // a private tab neither lists nor keeps searches
            return host.privateTab() ? new Suggest.Result(new ArrayList<Suggest.Row>(), null) : Suggest.recent(st.historyCopy());
        }
        List<Suggest.Page> pages = Suggest.pages(st.bookmarksCopy(), st.historyCopy());
        return Suggest.build(typed, pages, net, inlineOk);
    }

    private void ask(final int mine, final String q) {
        if (mine != seq) return; // typed on, or left the box
        final String engine = host.store().setting("engine");
        host.background(() -> {
            final List<String> got = SuggestSource.fetch(fetcher, engine, q);
            host.ui(() -> {
                if (mine != seq) return; // too late
                net = got;
                render();
            });
        });
    }

    // ------------------------------------------------------------ drawing

    private int dp(int v) {
        return (int) (v * ctx.getResources().getDisplayMetrics().density);
    }

    private void render() {
        list.removeAllViews();
        Suggest.Result r = build();
        shown = r.rows;
        if (shown.isEmpty()) {
            scroll.setVisibility(View.GONE);
            return;
        }
        for (final Suggest.Row row : shown) list.addView(rowView(row), new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        scroll.setVisibility(View.VISIBLE);
        scroll.scrollTo(0, 0);
    }

    private View rowView(final Suggest.Row row) {
        LinearLayout line = new LinearLayout(ctx);
        line.setOrientation(LinearLayout.HORIZONTAL);
        line.setGravity(Gravity.CENTER_VERTICAL);
        line.setMinimumHeight(dp(56));
        line.setPadding(dp(16), dp(6), dp(4), dp(6));
        line.setClickable(true);
        boolean site = row.kind == Suggest.SITE;
        line.setContentDescription(site
                ? (row.title.isEmpty() ? row.text : row.title + ", " + row.text)
                : (row.kind == Suggest.RECENT ? "Recent search " : "Search for ") + row.text);
        line.setOnClickListener(v -> host.go(row));

        ImageView icon = new ImageView(ctx);
        icon.setImageResource(row.kind == Suggest.RECENT ? R.drawable.ic_history
                : !site ? R.drawable.ic_search : row.bookmark ? R.drawable.ic_star : R.drawable.ic_public);
        icon.setColorFilter(muted);
        line.addView(icon, new LinearLayout.LayoutParams(dp(24), dp(24)));

        LinearLayout col = new LinearLayout(ctx);
        col.setOrientation(LinearLayout.VERTICAL);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        clp.setMargins(dp(16), 0, dp(8), 0);
        TextView first = new TextView(ctx);
        first.setTextSize(16);
        first.setTextColor(fg);
        first.setSingleLine(true);
        first.setEllipsize(TextUtils.TruncateAt.END);
        first.setText(site && !row.title.isEmpty() ? row.title : row.text);
        col.addView(first, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        if (site && !row.title.isEmpty()) {
            TextView second = new TextView(ctx);
            second.setTextSize(13);
            second.setTextColor(accent);
            second.setSingleLine(true);
            second.setEllipsize(TextUtils.TruncateAt.END);
            second.setText(row.text);
            col.addView(second, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        }
        line.addView(col, clp);

        ImageButton arrow = new ImageButton(ctx);
        arrow.setImageResource(R.drawable.ic_north_west);
        arrow.setColorFilter(muted);
        arrow.setBackgroundColor(0);
        arrow.setContentDescription("Put " + row.text + " in the address bar");
        arrow.setOnClickListener(v -> host.fill(row.text));
        line.addView(arrow, new LinearLayout.LayoutParams(dp(48), dp(48)));
        return line;
    }
}
