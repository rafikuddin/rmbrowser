package app.rmbrowser.phone;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.res.Configuration;
import android.net.Uri;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.WebView;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import androidx.webkit.WebViewCompat;
import androidx.webkit.WebViewFeature;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Collections;

/**
 * Saved passwords and addresses, the Android part: the script that watches the sign-in fields of a page, the list of
 * suggestions at the bottom of the screen and the "Save password?" box. The list and the box are drawn by the app, outside
 * the web page, so the page can neither press nor read them. What to show is decided in Rust (logic/autofill.rs).
 */
final class Fill {
    private final Activity act;
    private final Bridge bridge;
    private LinearLayout strip;
    private AlertDialog box;

    Fill(Activity act, Bridge bridge) {
        this.act = act;
        this.bridge = bridge;
    }

    /** Before the first page: the channel pages' messages come through (with the sender's address) and the script. */
    void install(WebView view) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)
                || !WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            bridge.toast("Update Android System WebView to use saved passwords.");
            return;
        }
        WebViewCompat.addWebMessageListener(view, "rmweb", Collections.singleton("*"),
                (webView, message, sourceOrigin, isMainFrame, reply) -> {
                    String body = message.getData();
                    if (!isMainFrame || body == null || body.length() >= 4096) return;
                    bridge.send(Bridge.msg("web", "origin", sourceOrigin.toString(), "main", true, "body", body));
                });
        WebViewCompat.addDocumentStartJavaScript(view, Bridge.autofillScript(), Collections.singleton("*"));
    }

    private int dp(int v) {
        return Math.round(v * act.getResources().getDisplayMetrics().density);
    }

    private boolean dark(String theme) {
        if ("Dark".equals(theme)) return true;
        if ("Light".equals(theme)) return false;
        int night = act.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return night == Configuration.UI_MODE_NIGHT_YES;
    }

    private TextView text(String value, int color, int size) {
        TextView t = new TextView(act);
        t.setText(value);
        t.setTextColor(color);
        t.setTextSize(size);
        t.setSingleLine(true);
        t.setEllipsize(TextUtils.TruncateAt.END);
        return t;
    }

    /** At most three rows show at once; the rest scroll. */
    void suggest(String host, boolean addr, JSONArray items, String theme) {
        hide();
        if (items == null || items.length() == 0) return;
        ViewGroup content = act.findViewById(android.R.id.content);
        if (content == null) return;
        int surface = dark(theme) ? 0xFF202428 : 0xFFFFFFFF;
        int fg = dark(theme) ? 0xFFE8EAED : 0xFF1B1F23;
        int muted = dark(theme) ? 0xFFA6ADB4 : 0xFF58616A;

        LinearLayout all = new LinearLayout(act);
        all.setOrientation(LinearLayout.VERTICAL);
        all.setBackgroundColor(surface);
        all.setElevation(dp(12));
        all.setClickable(true);

        LinearLayout head = new LinearLayout(act);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        head.setPadding(dp(16), 0, dp(4), 0);
        head.addView(text(addr ? "Saved addresses" : "Saved passwords for " + host, muted, 12),
                new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        TextView close = text("\u2715", muted, 16);
        close.setGravity(Gravity.CENTER);
        close.setContentDescription("Close the list");
        close.setOnClickListener(v -> {
            hide();
            bridge.send(Bridge.msg("suggestClosed"));
        });
        head.addView(close, new LinearLayout.LayoutParams(dp(44), dp(40)));
        all.addView(head, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(40)));

        LinearLayout list = new LinearLayout(act);
        list.setOrientation(LinearLayout.VERTICAL);
        for (int i = 0; i < items.length(); i++) {
            JSONObject item = items.optJSONObject(i);
            if (item == null) continue;
            final long id = item.optLong("id");
            LinearLayout row = new LinearLayout(act);
            row.setOrientation(LinearLayout.VERTICAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(dp(16), dp(6), dp(16), dp(6));
            row.setContentDescription((addr ? "Fill address " : "Fill password for ") + item.optString("label"));
            row.addView(text(item.optString("label"), fg, 15));
            if (!item.optString("sub").isEmpty()) row.addView(text(item.optString("sub"), muted, 12));
            row.setOnClickListener(v -> bridge.send(Bridge.msg("pick", "id", id)));
            list.addView(row, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(54)));
        }
        ScrollView scroll = new ScrollView(act);
        scroll.addView(list);
        all.addView(scroll, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(54) * Math.min(3, items.length())));

        content.addView(all, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM));
        strip = all;
    }

    void hide() {
        if (strip != null) {
            ViewGroup parent = (ViewGroup) strip.getParent();
            if (parent != null) parent.removeView(strip);
            strip = null;
        }
    }

    void askSave(String host, String user, boolean update) {
        if (box != null) box.dismiss();
        if (act.isFinishing()) return;
        AlertDialog.Builder b = new AlertDialog.Builder(act)
                .setTitle(update ? "Update password?" : "Save password?")
                .setMessage(user.isEmpty() ? "For " + host : user + " on " + host)
                .setPositiveButton(update ? "Update" : "Save", (d, w) -> answer("save"))
                .setNegativeButton("Not now", (d, w) -> answer("no"))
                .setOnCancelListener(d -> answer("no"));
        if (!update) b.setNeutralButton("Never for this site", (d, w) -> answer("never"));
        box = b.create();
        box.show();
    }

    private void answer(String what) {
        bridge.send(Bridge.msg("saveAnswer", "answer", what));
    }

    void close() {
        hide();
        if (box != null) {
            box.dismiss();
            box = null;
        }
    }
}
