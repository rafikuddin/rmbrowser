package app.rmbrowser.phone;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Message;
import android.view.View;
import android.webkit.ConsoleMessage;
import android.webkit.GeolocationPermissions;
import android.webkit.JsPromptResult;
import android.webkit.JsResult;
import android.webkit.PermissionRequest;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebView;
import android.widget.CheckBox;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * What websites may use (location, camera, microphone). The browser (Rust) decides; this class asks the person with a
 * box of Android's own, which a page cannot draw over, and gets Android's permission when the answer is yes.
 *
 * wry's own handler would let every page have the camera once the app has Android's permission, so it is wrapped: the
 * three requests are answered here and everything else is passed on to it.
 */
final class Sites {
    /** A request a page is waiting on. */
    private static final class Waiting {
        PermissionRequest web;
        String[] resources;
        GeolocationPermissions.Callback geo;
        String origin;
        final List<String> android = new ArrayList<>();
        AlertDialog box;
    }

    private final Activity act;
    private final Bridge.Host host;
    private final Bridge bridge;
    private final Map<Long, Waiting> waiting = new HashMap<>();
    private long nextId = 1;

    Sites(Activity act, Bridge.Host host, Bridge bridge) {
        this.act = act;
        this.host = host;
        this.bridge = bridge;
    }

    void attach(WebView view) {
        final WebChromeClient wry = view.getWebChromeClient();
        view.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onPermissionRequest(PermissionRequest request) {
                web(request);
            }

            @Override
            public void onPermissionRequestCanceled(PermissionRequest request) {
                canceled(request, null);
            }

            @Override
            public void onGeolocationPermissionsShowPrompt(String origin, GeolocationPermissions.Callback callback) {
                location(origin, callback);
            }

            @Override
            public void onGeolocationPermissionsHidePrompt() {
                canceled(null, "geo");
            }

            @Override
            public void onReceivedTitle(WebView v, String title) {
                if (wry != null) wry.onReceivedTitle(v, title);
            }

            @Override
            public void onReceivedIcon(WebView v, Bitmap icon) {
                if (wry != null) wry.onReceivedIcon(v, icon);
            }

            @Override
            public void onShowCustomView(View v, CustomViewCallback callback) {
                if (wry != null) wry.onShowCustomView(v, callback);
            }

            @Override
            public void onHideCustomView() {
                if (wry != null) wry.onHideCustomView();
            }

            @Override
            public boolean onCreateWindow(WebView v, boolean dialog, boolean gesture, Message result) {
                return wry != null && wry.onCreateWindow(v, dialog, gesture, result);
            }

            @Override
            public boolean onJsAlert(WebView v, String url, String message, JsResult result) {
                return wry != null && wry.onJsAlert(v, url, message, result);
            }

            @Override
            public boolean onJsConfirm(WebView v, String url, String message, JsResult result) {
                return wry != null && wry.onJsConfirm(v, url, message, result);
            }

            @Override
            public boolean onJsPrompt(WebView v, String url, String message, String value, JsPromptResult result) {
                return wry != null && wry.onJsPrompt(v, url, message, value, result);
            }

            @Override
            public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> files, FileChooserParams params) {
                return wry != null && wry.onShowFileChooser(v, files, params);
            }

            @Override
            public boolean onConsoleMessage(ConsoleMessage m) {
                return wry != null && wry.onConsoleMessage(m);
            }
        });
    }

    private void web(PermissionRequest request) {
        List<String> kinds = new ArrayList<>();
        List<String> resources = new ArrayList<>();
        Waiting w = new Waiting();
        for (String r : request.getResources()) {
            if (PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(r)) {
                kinds.add("camera");
                resources.add(r);
                w.android.add("android.permission.CAMERA");
            } else if (PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(r)) {
                kinds.add("microphone");
                resources.add(r);
                w.android.add("android.permission.RECORD_AUDIO");
                w.android.add("android.permission.MODIFY_AUDIO_SETTINGS");
            }
        }
        if (kinds.isEmpty()) { // protected media, MIDI: never
            request.deny();
            return;
        }
        w.web = request;
        w.resources = resources.toArray(new String[0]);
        send(w, String.valueOf(request.getOrigin()), kinds);
    }

    private void location(String origin, GeolocationPermissions.Callback callback) {
        Waiting w = new Waiting();
        w.geo = callback;
        w.origin = origin;
        w.android.add("android.permission.ACCESS_COARSE_LOCATION");
        w.android.add("android.permission.ACCESS_FINE_LOCATION");
        List<String> kinds = new ArrayList<>();
        kinds.add("location");
        send(w, origin, kinds);
    }

    private void send(Waiting w, String origin, List<String> kinds) {
        long id = nextId++;
        waiting.put(id, w);
        bridge.send(Bridge.msg("perm", "id", id, "origin", origin, "kinds", new org.json.JSONArray(kinds)));
    }

    /** The page took its request back, so the question about it is no longer needed. */
    private void canceled(PermissionRequest web, String geo) {
        for (Map.Entry<Long, Waiting> e : new ArrayList<>(waiting.entrySet())) {
            Waiting w = e.getValue();
            if ((web != null && w.web == web) || (geo != null && w.geo != null)) {
                waiting.remove(e.getKey());
                if (w.box != null) w.box.dismiss();
                bridge.send(Bridge.msg("permCancel", "id", e.getKey()));
            }
        }
    }

    void ask(long id, String text, boolean remember) {
        Waiting w = waiting.get(id);
        if (w == null || act.isFinishing()) {
            bridge.send(Bridge.msg("permAnswer", "id", id));
            return;
        }
        LinearLayout column = new LinearLayout(act);
        column.setOrientation(LinearLayout.VERTICAL);
        int pad = (int) (24 * act.getResources().getDisplayMetrics().density);
        column.setPadding(pad, pad / 3, pad, 0);
        TextView words = new TextView(act);
        words.setTextSize(16);
        words.setText(text);
        column.addView(words);
        CheckBox keep = new CheckBox(act);
        keep.setText("Remember my choice for this site");
        keep.setChecked(remember);
        keep.setVisibility(remember ? View.VISIBLE : View.GONE); // a private tab remembers nothing
        column.addView(keep);
        final boolean[] answered = {false};
        w.box = new AlertDialog.Builder(act)
                .setTitle("Allow this site?")
                .setView(column)
                .setPositiveButton("Allow", (d, which) -> {
                    answered[0] = true;
                    bridge.send(Bridge.msg("permAnswer", "id", id, "allow", true, "remember", keep.isChecked()));
                })
                .setNegativeButton("Block", (d, which) -> {
                    answered[0] = true;
                    bridge.send(Bridge.msg("permAnswer", "id", id, "allow", false, "remember", keep.isChecked()));
                })
                .setOnDismissListener(d -> {
                    // closed without choosing (but not when the page took the request back)
                    if (!answered[0] && waiting.containsKey(id)) bridge.send(Bridge.msg("permAnswer", "id", id));
                })
                .create();
        w.box.show();
    }

    void result(long id, boolean allow) {
        Waiting w = waiting.remove(id);
        if (w == null) return;
        if (!allow) {
            finish(w, false);
            return;
        }
        List<String> missing = new ArrayList<>();
        for (String p : w.android) {
            if (act.checkSelfPermission(p) != PackageManager.PERMISSION_GRANTED) missing.add(p);
        }
        if (missing.isEmpty()) {
            finish(w, true);
            return;
        }
        host.ask(missing.toArray(new String[0]), granted -> {
            boolean ok = granted;
            // "approximate location" alone is enough for a page
            if (!ok && w.geo != null) {
                ok = act.checkSelfPermission("android.permission.ACCESS_COARSE_LOCATION") == PackageManager.PERMISSION_GRANTED;
            }
            if (!ok) {
                Toast.makeText(act, "Allow this in your phone's settings: Apps, RM Browser, Permissions.",
                        Toast.LENGTH_LONG).show();
            }
            finish(w, ok);
        });
    }

    private void finish(Waiting w, boolean yes) {
        try {
            if (w.geo != null) {
                w.geo.invoke(w.origin, yes, false);
            } else if (yes) {
                w.web.grant(w.resources);
            } else {
                w.web.deny();
            }
        } catch (RuntimeException e) {
            // the page is gone
        }
    }

    void close() {
        for (Waiting w : waiting.values()) {
            if (w.box != null) w.box.dismiss();
        }
        waiting.clear();
    }
}
