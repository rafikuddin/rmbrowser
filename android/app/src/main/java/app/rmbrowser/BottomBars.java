package app.rmbrowser;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.Color;
import android.graphics.Typeface;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;

/**
 * Two small bars that sit at the bottom of the page area, above the keyboard: the list of saved passwords or addresses
 * for the field that has focus, and the offer to translate a page. They are drawn by the app, outside the web page, so the
 * page can neither click them nor read them.
 */
final class BottomBars {
    interface Pick {
        void pick(int id);
    }

    private final Context ctx;
    private final LinearLayout overlay;
    private final LinearLayout suggest;
    private final LinearLayout offer;
    private int surface = 0xFFFFFFFF, fg = 0xFF1B1F23, muted = 0xFF58616A, accent = 0xFF0B6E5F;
    private boolean suggestShown;

    BottomBars(Context ctx, LinearLayout overlay) {
        this.ctx = ctx;
        this.overlay = overlay;
        overlay.setOrientation(LinearLayout.VERTICAL);
        suggest = new LinearLayout(ctx);
        suggest.setOrientation(LinearLayout.VERTICAL);
        suggest.setVisibility(View.GONE);
        offer = new LinearLayout(ctx);
        offer.setOrientation(LinearLayout.HORIZONTAL);
        offer.setGravity(Gravity.CENTER_VERTICAL);
        offer.setVisibility(View.GONE);
        overlay.addView(offer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        overlay.addView(suggest, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
    }

    private int dp(int v) {
        Resources r = ctx.getResources();
        return (int) TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, r.getDisplayMetrics());
    }

    void theme(int surface, int fg, int muted, int accent) {
        this.surface = surface;
        this.fg = fg;
        this.muted = muted;
        this.accent = accent;
        suggest.setBackgroundColor(surface);
        offer.setBackgroundColor(surface);
    }

    private View line() {
        View v = new View(ctx);
        v.setBackgroundColor((muted & 0x00FFFFFF) | 0x55000000);
        v.setLayoutParams(new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1));
        return v;
    }

    private TextView textButton(String label, String description, int color, View.OnClickListener click) {
        TextView b = new TextView(ctx);
        b.setText(label);
        b.setTextColor(color);
        b.setTextSize(14);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setGravity(Gravity.CENTER);
        b.setMinHeight(dp(44));
        b.setPadding(dp(12), 0, dp(12), 0);
        b.setContentDescription(description);
        b.setClickable(true);
        b.setOnClickListener(click);
        return b;
    }

    // ------------------------------------------------------------ saved passwords and addresses

    /** Items are {id, label, sub}. At most three rows show at once; the rest scroll. */
    void showSuggestions(String host, boolean addr, List<String[]> items, final Pick pick, final Runnable close) {
        suggest.removeAllViews();
        suggest.setBackgroundColor(surface);
        suggest.addView(line());
        LinearLayout head = new LinearLayout(ctx);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        head.setPadding(dp(16), 0, dp(4), 0);
        TextView title = new TextView(ctx);
        title.setText((addr ? "Saved addresses" : "Saved passwords for " + host));
        title.setTextColor(muted);
        title.setTextSize(12);
        title.setSingleLine(true);
        head.addView(title, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        TextView x = textButton("\u2715", "Close the list", muted, v -> close.run());
        x.setMinWidth(dp(44));
        head.addView(x, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(40)));
        suggest.addView(head, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(40)));

        LinearLayout list = new LinearLayout(ctx);
        list.setOrientation(LinearLayout.VERTICAL);
        for (final String[] it : items) {
            LinearLayout row = new LinearLayout(ctx);
            row.setOrientation(LinearLayout.VERTICAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(dp(16), dp(6), dp(16), dp(6));
            row.setClickable(true);
            row.setContentDescription((addr ? "Fill address " : "Fill password for ") + it[1]);
            TextView a = new TextView(ctx);
            a.setText(it[1]);
            a.setTextColor(fg);
            a.setTextSize(15);
            a.setSingleLine(true);
            row.addView(a);
            if (it[2] != null && !it[2].isEmpty()) {
                TextView b = new TextView(ctx);
                b.setText(it[2]);
                b.setTextColor(muted);
                b.setTextSize(12);
                b.setSingleLine(true);
                row.addView(b);
            }
            final int id = Integer.parseInt(it[0]);
            row.setOnClickListener(v -> pick.pick(id));
            list.addView(row, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(54)));
        }
        ScrollView scroll = new ScrollView(ctx);
        scroll.addView(list);
        int rows = Math.min(3, items.size());
        suggest.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(54) * rows));
        suggest.setVisibility(View.VISIBLE);
        suggestShown = true;
    }

    void hideSuggestions() {
        suggest.setVisibility(View.GONE);
        suggest.removeAllViews();
        suggestShown = false;
    }

    boolean suggestionsShown() {
        return suggestShown;
    }

    // ------------------------------------------------------------ "Translate this page?"

    void showOffer(String text, String action, final Runnable go, final Runnable more, final Runnable close) {
        offer.removeAllViews();
        offer.setBackgroundColor(surface);
        TextView t = new TextView(ctx);
        t.setText(text);
        t.setTextColor(fg);
        t.setTextSize(14);
        t.setMaxLines(2);
        t.setPadding(dp(16), dp(8), dp(4), dp(8));
        offer.addView(t, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        offer.addView(textButton(action, action + " this page", accent, v -> go.run()),
                new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(48)));
        offer.addView(textButton("More", "More translation choices", muted, v -> more.run()),
                new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(48)));
        offer.addView(textButton("\u2715", "Not now", muted, v -> close.run()),
                new LinearLayout.LayoutParams(dp(44), dp(48)));
        offer.setVisibility(View.VISIBLE);
    }

    void hideOffer() {
        offer.setVisibility(View.GONE);
        offer.removeAllViews();
    }

    boolean offerShown() {
        return offer.getVisibility() == View.VISIBLE;
    }
}
