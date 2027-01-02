package app.rmbrowser.phone;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Context;
import android.graphics.Color;
import android.os.Handler;
import android.os.Looper;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.InputMethodManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The top bar and the panel: a second web view of the app. Most of the time it is the top bar, a strip above the page
 * (the page's web view starts under it, so no site can be hidden behind the bar). For the address editor, the tab list
 * and the menu it grows over the whole screen. No web page is ever loaded into it (its page is a string from the Rust
 * program, it cannot go anywhere else and it has no network), so what is shown there (open tabs, history, bookmarks) is
 * out of every web page's reach.
 */
final class Panel {
    /** The height of the bar, as phone-bar.js draws it (HEIGHT). */
    private static final int BAR_DP = 52;

    private final Activity act;
    private final Bridge bridge;
    private final Handler main = new Handler(Looper.getMainLooper());
    /** Kept until the panel's page has loaded. */
    private final List<String> waiting = new ArrayList<>();
    private String html;
    private WebView view;
    /** The web view of the web pages (wry's). */
    private WebView web;
    private boolean loaded;
    /** The panel is over the page. */
    private boolean open;
    /** A slide up on the page has put the bar away. */
    private boolean slid;
    /** The page shows a bar of its own in that place (Find in page). */
    private boolean held;

    Panel(Activity act, Bridge bridge) {
        this.act = act;
        this.bridge = bridge;
    }

    void page(String html) {
        this.html = html;
        if (view == null && html != null && !html.isEmpty()) {
            create();
            place();
        }
    }

    void js(String script) {
        if (view != null && loaded) {
            view.evaluateJavascript(script, null);
        } else {
            if (waiting.size() >= 40) waiting.remove(0); // the newest says how things stand
            waiting.add(script);
        }
    }

    private int px(int dp) {
        return Math.round(dp * act.getResources().getDisplayMetrics().density);
    }

    /** Gives the bar its place above the page, or the whole screen while the panel is open. */
    private void place() {
        if (view == null) return;
        boolean bar = !slid && !held;
        ViewGroup.LayoutParams size = view.getLayoutParams();
        int height = open ? ViewGroup.LayoutParams.MATCH_PARENT : px(BAR_DP);
        if (size != null && size.height != height) {
            size.height = height;
            view.setLayoutParams(size);
        }
        view.setVisibility(open || bar ? View.VISIBLE : View.GONE);
        if (web != null && web.getLayoutParams() instanceof ViewGroup.MarginLayoutParams) {
            ViewGroup.MarginLayoutParams room = (ViewGroup.MarginLayoutParams) web.getLayoutParams();
            int top = bar ? px(BAR_DP) : 0;
            if (room.topMargin != top) {
                room.topMargin = top;
                web.setLayoutParams(room);
            }
        }
    }

    /** The bar leaves the top to the page (hide), or comes back. A page that is loading always has it. */
    void toolbar(boolean hide) {
        held = hide;
        slid = false;
        place();
    }

    /** Like Chrome: sliding up on the page puts the bar away, sliding down brings it back. */
    @SuppressLint("ClickableViewAccessibility")
    void watch(WebView page) {
        web = page;
        page.setOnTouchListener(new View.OnTouchListener() {
            private final int[] at = new int[2];
            private float x, y;
            private int top;
            private boolean one;

            @Override
            public boolean onTouch(View v, MotionEvent e) {
                v.getLocationOnScreen(at);
                int action = e.getActionMasked();
                if (action == MotionEvent.ACTION_DOWN) {
                    x = e.getRawX();
                    y = e.getRawY();
                    top = at[1];
                    one = true;
                } else if (action == MotionEvent.ACTION_POINTER_DOWN) {
                    one = false; // pinching is not sliding
                } else if (action == MotionEvent.ACTION_MOVE && one) {
                    float dx = e.getRawX() - x;
                    float dy = e.getRawY() - y;
                    if (Math.abs(dy) >= px(40) && Math.abs(dy) > 1.5f * Math.abs(dx)) {
                        x = e.getRawX();
                        y = e.getRawY();
                        if (!open && !held) {
                            slid = dy < 0;
                            place();
                        }
                    }
                }
                // when the bar leaves or returns the page moves under the finger: for the page, the finger has not
                e.offsetLocation(0, at[1] - top);
                return false;
            }
        });
    }

    void show() {
        if (html == null || html.isEmpty()) {
            closed();
            return;
        }
        if (view == null) create();
        open = true;
        slid = false;
        place();
        view.bringToFront();
        view.requestFocus();
        bridge.panelShown(true);
    }

    void hide(View back) {
        if (view == null || !open) return;
        open = false;
        // forget what was open, so that it is not there for a moment the next time
        js("window.__rmBar&&window.__rmBar({type:'reset'})");
        InputMethodManager keys = (InputMethodManager) act.getSystemService(Context.INPUT_METHOD_SERVICE);
        if (keys != null) keys.hideSoftInputFromWindow(view.getWindowToken(), 0);
        place();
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
        view.setVerticalScrollBarEnabled(false);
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
                bridge.send(Bridge.msg("panel", "body", "{\"cmd\":\"barInit\"}")); // how things stand
            }
        });
        act.addContentView(view, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, px(BAR_DP)));
        view.loadDataWithBaseURL("https://rm-panel.invalid/", html, "text/html", "utf-8", null);
    }

    /** What the panel's page says to the program. */
    public final class Channel {
        @JavascriptInterface
        public void postMessage(final String message) {
            if (message == null || message.length() > 100_000) return;
            main.post(() -> {
                bridge.send(Bridge.msg("panel", "body", withPage(message)));
                if (message.startsWith("{\"cmd\":\"editor\"")) keyboard(view);
            });
        }

        /** Adds what the bar cannot know of the page: whether there is a page to go back to, and how far it is read. */
        private String withPage(String message) {
            if (web == null || !(message.startsWith("{\"cmd\":\"openPanel\"") || message.startsWith("{\"cmd\":\"newTab\""))) {
                return message;
            }
            try {
                JSONObject o = new JSONObject(message);
                o.put("back", web.canGoBack());
                o.put("forward", web.canGoForward());
                o.put("y", Math.round(web.getScrollY() / act.getResources().getDisplayMetrics().density));
                return o.toString();
            } catch (JSONException e) {
                return message;
            }
        }
    }
}
