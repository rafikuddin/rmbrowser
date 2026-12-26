package app.rmbrowser.phone;

import android.app.Activity;
import android.content.Context;
import android.graphics.Color;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.InputMethodManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.util.ArrayList;
import java.util.List;

/**
 * The panel: a second web view over the page for the address editor, the tab list and the menu. No web page is ever
 * loaded into it (the page is a string from the Rust program, it cannot go anywhere else and it has no network), so what
 * is shown there (open tabs, history, bookmarks) is out of every web page's reach.
 */
final class Panel {
    private final Activity act;
    private final Bridge bridge;
    private final Handler main = new Handler(Looper.getMainLooper());
    /** Kept until the panel's page has loaded. */
    private final List<String> waiting = new ArrayList<>();
    private String html;
    private WebView view;
    private boolean loaded;

    Panel(Activity act, Bridge bridge) {
        this.act = act;
        this.bridge = bridge;
    }

    void page(String html) {
        this.html = html;
    }

    void js(String script) {
        if (view != null && loaded) {
            view.evaluateJavascript(script, null);
        } else if (waiting.size() < 20) {
            waiting.add(script);
        }
    }

    void show() {
        if (html == null || html.isEmpty()) {
            closed();
            return;
        }
        if (view == null) create();
        view.setVisibility(View.VISIBLE);
        view.bringToFront();
        view.requestFocus();
        bridge.panelShown(true);
    }

    void hide(View back) {
        waiting.clear();
        if (view == null || view.getVisibility() != View.VISIBLE) return;
        // forget what was open, so that it is not there for a moment the next time
        js("window.__rmBar&&window.__rmBar({type:'reset'})");
        InputMethodManager keys = (InputMethodManager) act.getSystemService(Context.INPUT_METHOD_SERVICE);
        if (keys != null) keys.hideSoftInputFromWindow(view.getWindowToken(), 0);
        view.setVisibility(View.GONE);
        if (back != null) back.requestFocus();
        bridge.panelShown(false);
    }

    /** The phone's Back was used while the panel was open. */
    void back(View behind) {
        hide(behind);
        closed();
    }

    private void closed() {
        bridge.send(Bridge.msg("panel", "body", "{\"cmd\":\"panelClosed\"}"));
    }

    /** Brings up the keyboard for a box that the page in this web view has just put the cursor in. */
    void keyboard(final View in) {
        if (in == null) return;
        main.postDelayed(() -> {
            if (in.getVisibility() != View.VISIBLE) return;
            in.requestFocus();
            InputMethodManager keys = (InputMethodManager) act.getSystemService(Context.INPUT_METHOD_SERVICE);
            if (keys != null) keys.showSoftInput(in, InputMethodManager.SHOW_IMPLICIT);
        }, 250);
    }

    void close() {
        if (view != null) view.destroy();
        view = null;
        loaded = false;
    }

    private void create() {
        view = new WebView(act);
        WebSettings s = view.getSettings();
        s.setJavaScriptEnabled(true);
        s.setBlockNetworkLoads(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        view.setBackgroundColor(Color.TRANSPARENT); // the menu lies over the page
        view.addJavascriptInterface(new Channel(), "rmpanel");
        view.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest request) {
                return true; // it never goes anywhere
            }

            @Override
            public void onPageFinished(WebView v, String url) {
                loaded = true;
                for (String script : waiting) v.evaluateJavascript(script, null);
                waiting.clear();
            }
        });
        act.addContentView(view, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        view.loadDataWithBaseURL("https://rm-panel.invalid/", html, "text/html", "utf-8", null);
    }

    /** What the panel's page says to the program. */
    public final class Channel {
        @JavascriptInterface
        public void postMessage(final String message) {
            if (message == null || message.length() > 100_000) return;
            main.post(() -> {
                bridge.send(Bridge.msg("panel", "body", message));
                if (message.startsWith("{\"cmd\":\"editor\"")) keyboard(view);
            });
        }
    }
}
