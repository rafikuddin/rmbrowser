package app.rmbrowser;

import android.app.Activity;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.PopupWindow;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;

/**
 * The phone's menu: a rounded card at the top right with a row of round buttons, then rows in groups.
 *
 * MenuModel decides what is in it. This only draws it, and hands the id of what was pressed to the listener
 * after the card has closed.
 */
final class MenuPopup {
    /** The colours of the app's current theme. */
    static final class Colors {
        final int surface;
        final int button;
        final int text;
        final int muted;
        final int accent;

        Colors(int surface, int button, int text, int muted, int accent) {
            this.surface = surface;
            this.button = button;
            this.text = text;
            this.muted = muted;
            this.accent = accent;
        }
    }

    interface Listener {
        void onPick(int id);
    }

    /** A scroll view that never grows taller than the room it was given, so a long menu scrolls on a small phone. */
    private static final class CappedScroll extends ScrollView {
        int maxHeight;

        CappedScroll(Activity a) {
            super(a);
        }

        @Override
        protected void onMeasure(int widthSpec, int heightSpec) {
            int size = MeasureSpec.getSize(heightSpec);
            int cap = MeasureSpec.getMode(heightSpec) == MeasureSpec.UNSPECIFIED ? maxHeight : Math.min(size, maxHeight);
            super.onMeasure(widthSpec, MeasureSpec.makeMeasureSpec(cap, MeasureSpec.AT_MOST));
        }
    }

    private final Activity ctx;
    private final View anchor;
    private final Colors c;
    private final Listener listener;
    private PopupWindow popup;

    MenuPopup(Activity ctx, View anchor, Colors colors, Listener listener) {
        this.ctx = ctx;
        this.anchor = anchor;
        this.c = colors;
        this.listener = listener;
    }

    private int dp(int v) {
        return (int) TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, ctx.getResources().getDisplayMetrics());
    }

    boolean isShowing() {
        return popup != null && popup.isShowing();
    }

    void dismiss() {
        if (popup != null) {
            try {
                popup.dismiss();
            } catch (RuntimeException ignored) {
                // the window is already gone
            }
            popup = null;
        }
    }

    private static int withAlpha(int color, int alpha) {
        return (color & 0x00FFFFFF) | (alpha << 24);
    }

    private GradientDrawable shape(int fill, int radiusPx, boolean oval) {
        GradientDrawable g = new GradientDrawable();
        if (oval) g.setShape(GradientDrawable.OVAL);
        g.setColor(fill);
        g.setCornerRadius(radiusPx);
        return g;
    }

    /** A background that shows a ripple where it is pressed, kept inside the same shape. */
    private RippleDrawable ripple(int fill, int radiusPx, boolean oval) {
        int rc = withAlpha(c.text, 0x26);
        return new RippleDrawable(ColorStateList.valueOf(rc), shape(fill, radiusPx, oval), shape(Color.BLACK, radiusPx, oval));
    }

    void show(List<MenuModel.Btn> buttons, List<List<MenuModel.Row>> sections, int insetTop, int insetBottom) {
        dismiss();
        final int pad = dp(12); // room around the card for its shadow
        int screenW = anchor.getWidth();
        int screenH = anchor.getHeight();
        int cardW = Math.min(dp(292), screenW - 2 * pad);
        int top = Math.max(0, insetTop - dp(4));
        int room = screenH - top - insetBottom - pad - pad;

        LinearLayout inner = new LinearLayout(ctx);
        inner.setOrientation(LinearLayout.VERTICAL);
        inner.setPadding(0, dp(8), 0, dp(8));

        // The tab switcher's menu has rows only: no round buttons, and no line above the first group.
        boolean first = true;
        if (!buttons.isEmpty()) {
            inner.addView(topRow(buttons), new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
            first = false;
        }
        for (List<MenuModel.Row> group : sections) {
            if (!first) inner.addView(divider());
            first = false;
            for (MenuModel.Row r : group) inner.addView(row(r));
        }

        CappedScroll scroll = new CappedScroll(ctx);
        scroll.maxHeight = Math.max(dp(160), room - 2 * pad);
        scroll.setVerticalScrollBarEnabled(false);
        scroll.addView(inner, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        FrameLayout card = new FrameLayout(ctx);
        card.setBackground(shape(c.surface, dp(24), false));
        card.setClipToOutline(true);
        card.setElevation(dp(8));
        card.setClickable(true); // a press on the card is not a press on the empty edge around it
        card.addView(scroll, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        FrameLayout shell = new FrameLayout(ctx);
        shell.setPadding(pad, pad, pad, pad);
        shell.setOnClickListener(v -> dismiss());
        shell.addView(card, new FrameLayout.LayoutParams(cardW, ViewGroup.LayoutParams.WRAP_CONTENT));

        PopupWindow p = new PopupWindow(shell, cardW + 2 * pad, ViewGroup.LayoutParams.WRAP_CONTENT, true);
        p.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
        p.setOutsideTouchable(true);
        popup = p;
        try {
            p.showAtLocation(anchor, Gravity.TOP | Gravity.END, 0, top);
        } catch (RuntimeException e) {
            popup = null; // the screen is closing, so there is nothing to show
        }
    }

    private View topRow(List<MenuModel.Btn> buttons) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(8), dp(4), dp(8), dp(8));
        for (final MenuModel.Btn b : buttons) {
            LinearLayout cell = new LinearLayout(ctx);
            cell.setGravity(Gravity.CENTER);
            ImageButton ib = new ImageButton(ctx);
            ib.setImageResource(b.icon);
            ib.setColorFilter(c.text);
            ib.setBackground(ripple(c.button, dp(24), true));
            ib.setPadding(0, 0, 0, 0);
            ib.setContentDescription(b.label);
            ib.setEnabled(b.enabled);
            ib.setAlpha(b.enabled ? 1f : 0.38f);
            if (b.enabled) ib.setOnClickListener(v -> pick(b.id));
            cell.addView(ib, new LinearLayout.LayoutParams(dp(48), dp(48)));
            row.addView(cell, new LinearLayout.LayoutParams(0, dp(52), 1f));
        }
        return row;
    }

    private View divider() {
        View d = new View(ctx);
        d.setBackgroundColor(withAlpha(c.muted, 0x40));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1));
        lp.setMargins(dp(16), dp(4), dp(16), dp(4));
        d.setLayoutParams(lp);
        return d;
    }

    private View row(final MenuModel.Row r) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(dp(52));
        row.setPadding(dp(20), 0, dp(20), 0);
        row.setBackground(ripple(Color.TRANSPARENT, 0, false));
        row.setClickable(true);
        row.setContentDescription(r.label);
        row.setOnClickListener(v -> pick(r.id));

        ImageView icon = new ImageView(ctx);
        icon.setImageResource(r.icon);
        if (r.tint) icon.setColorFilter(r.accent ? c.accent : c.text);
        row.addView(icon, new LinearLayout.LayoutParams(dp(24), dp(24)));

        TextView label = new TextView(ctx);
        label.setText(r.label);
        label.setTextSize(16);
        label.setTextColor(r.accent ? c.accent : c.text);
        label.setMaxLines(1);
        label.setEllipsize(TextUtils.TruncateAt.END);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        lp.setMargins(dp(20), 0, 0, 0);
        row.addView(label, lp);
        if (r.check >= 0) {
            // A checkbox at the end of the row, for a setting that is on or off.
            ImageView box = new ImageView(ctx);
            box.setImageResource(r.check == 1 ? R.drawable.ic_check_box : R.drawable.ic_check_box_blank);
            box.setColorFilter(r.check == 1 ? c.accent : c.text);
            box.setContentDescription(r.check == 1 ? "On" : "Off");
            row.addView(box, new LinearLayout.LayoutParams(dp(24), dp(24)));
        }
        return row;
    }

    private void pick(int id) {
        dismiss();
        listener.onPick(id);
    }
}
